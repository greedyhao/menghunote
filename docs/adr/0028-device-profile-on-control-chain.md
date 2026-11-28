# ADR 0028：设备名随 V1 控制链同步（relay 可见）

- 状态：**已决（用户 2026-11-25 选 A）**；S0–S4 已完成（proto / relay schema v15+端点 / 客户端发布 / 改名 UI / 双设备 e2e + 迁移测试 / `/state` `control_format` 版本门）；**relay 需先升级部署**（旧客户端会 fail-stop，见「兼容与版本门」）；Windows 真机 UI 未验
- 日期：2026-11-25
- 相关：ADR 0006（同步 v1 / 控制链冻结）、ADR 0013（生产 relay 钉扎）、ADR 0026（relay 部署）

## 背景

用户要求：设备名要**随控制链同步**，这样在 relay 上能区分不同设备的同步。现状：

- 设备列表只显示 `short_device_id`；本地只有实例/目录的 `display_name`，不随同步走；
- relay `devices` 表（schema 14）没有 name 列，管理页只显示设备数；
- V1 控制链 kind 是严格枚举（`rotation.*` + `epoch.activated`），未知 kind 会让
  **旧客户端在 replay 时 fail-stop**；`DeviceCertV1` 是冻结的 7 字段记录，不能加 name；
- V2 管理链（`ControlKindV2`）默认隐藏、未在真实 vault 启用，不能作为个人路径。

## 选项

- **A（采用）**：V1 控制链新增 `device.profile` 记录（管理密钥签名），relay 存名字并
  在管理面展示；旧客户端需要在升级后一起升级（coordinated upgrade）。
- B：独立 `PUT/GET /device-profiles` 端点（不进控制链）——旧端无感，但语义不是链上
  CAS，用户明确要"随控制链"。
- C：设备证书 v2 加 name——改名需要重签证书/serial，且旧客户端对未知证书版本同样
  fail-stop；不采用。

## 结论（A 的 wire 设计）

### 记录

```
DeviceProfileV1（CDE，整数键 0..4，version=1）
- 0 version:    u16 = 1
- 1 vault_id:   bytes16
- 2 device_id:  bytes16（被命名的设备）
- 3 name:       text（trim 后 1..=64 个 Unicode 字符；禁止控制字符/换行/NUL；
                      允许空格与中英文；不允许纯空白）
- 4 updated_at: u64（Unix 毫秒；同一设备必须严格递增，relay 拒绝 <= 已存值）
```

签名（管理密钥，`manager_rev` 指出用哪把管理 key）：

```
input = "MN/v1/device-profile\0" || instance_id(16) || vault_id(16) || CDE(DeviceProfileV1)
signature = Ed25519(manager_key[manager_rev], input)
```

控制链记录：`SignedControlRecord { kind: "device.profile", request_id: 发起改名的管理
设备 id, manager_rev, expected_control_rev, signed_body: CDE(DeviceProfileV1),
signature, event: None }`。`request_id` 只作审计；签名输入自带 device_id/name/updated_at。

### relay 端点

`POST /{api_version}/vaults/{vault}/device-profiles`，CBOR 外层：

```
{ 0: bytes(CDE(DeviceProfileV1)), 1: bytes(signature),
  2: bytes16(request_id), 3: uint(expected_control_rev) }
```

校验顺序（同一写事务）：

1. 需要已鉴权设备（现有 face 校验）且 `expected_control_rev == vaults.control_rev`；
2. 解码 profile、校验 vault/name/长度；`device_id` 必须是该 vault 的 `active` 设备；
3. 用当前管理公钥（`manager_keys` 最大 rev）验签；`manager_rev` 只作审计/展示；
4. `updated_at` 必须严格大于 `devices.profile_updated_at`（NULL 视为 0）；
5. 追加控制记录（`vault::append_control`），同事务更新
   `devices.display_name` / `devices.profile_updated_at`；
6. 幂等：`request_id` + body digest 走现有 `dedup` 表（同 `management::run` 语义）。

**relay schema v15**：`devices.display_name TEXT`、`devices.profile_updated_at INTEGER`；
迁移为纯 `ALTER TABLE ADD COLUMN`（旧行 NULL），`SCHEMA_VERSION = 15`，迁移前
`VACUUM INTO .schema14.bak`（与既有迁移风格一致）。管理页 vault 详情增加设备表
（名字/短 id/状态/最近更新时间）。

### 客户端

- `refresh_control` 增 `device.profile` 分支：用控制链已验证的 `manager_keys[rev]`
  验签（`instance_id`/`vault_id` 来自 `/state`），校验 name/updated_at 后更新内存
  `device_names: BTreeMap<DeviceId, (name, updated_at)>`；旧值更新时只接受更大
  `updated_at`（同值/更旧忽略）。
- 设备列表（`DeviceView`）新增 `display_name: Option<String>`；渲染 `name`，缺失回退
  `short_device_id`，并保留短 id 便于核对。
- 改名入口只在**持有 `manager_seed` 的设备**（管理设备）出现；命令发布上述端点，
  成功后刷新控制链/设备列表。非管理设备只读展示。
- 名字只进控制链（公开元数据），**不进数据面/密文**；不写日志正文、不影响 pin/信任。

### 兼容与版本门

- 旧客户端 replay 到 `device.profile` 会 fail-stop；本 ADR 接受一次性
  **relay 先升级、所有设备随后升级**的协调升级（用户当前 2 台设备）。
- `/state` 增加可选 `control_format`（CBOR 键 16，当前 1）：首次写入 profile 后 relay
  置 2；新客户端在 replay 前检查，`> 2` 明确报"客户端过旧，请升级"，不再出现
  replay 到一半失败。旧客户端忽略该字段（仍会在旧 kind 上失败——已在发布说明标注）。

## 后果

- relay schema 不可逆（只能快照回退）：部署前必须备份；发布说明需明确 relay 先行。
- 控制链永久保留 profile 记录（只增不改）；名字历史可通过链回放。
- 名字是公开元数据：不承诺保密；禁止把 token/恢复码/密钥填进名字（UI 提示）。
- `DeviceCertV1`/`MNE1` 信封/数据面**零改动**；本轮不碰 V2 管理链。

## 实施分片

1. **S0** `sync-proto`：`DeviceProfileV1`、`ControlKind::DeviceProfile`、签名输入/域、单测；
2. **S1** relay：schema v15 + 端点 + 管理页设备表 + 迁移/端点测试；
3. **S2** 客户端：replay 应用/缓存、`DeviceView.display_name`、发布方法；
4. **S3** App UI：设备列表显示名、管理设备改名入口、i18n、headless 断言；
5. **S4** 双设备 + relay 回归（改名 → 另一端可见 → relay 管理页可见），文档/AGENTS 更新。
