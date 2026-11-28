# ADR 0028：设备名随 V1 控制链同步（relay 可见）

- 状态：**已决（用户 2026-11-25 选 A；2026-11-26 修订 B：设备可自签改自己）**；S0–S5 已完成（proto / relay schema v17+端点 / 客户端发布 / 改名 UI / 双设备 e2e + 迁移测试 / `/state` `control_format` 版本门）；**relay 需先升级部署**（旧客户端会 fail-stop，见「兼容与版本门」）；Windows 真机 UI 未验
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

**relay schema v15**（后被修订 B 的 **v17** 取代）：`devices.display_name TEXT`、`devices.profile_updated_at INTEGER`；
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

## 评审修复（2026-11-26）

- **规范字节**：relay 解码 `DeviceProfileV1` 后强制 `profile.encode() == profile_bytes`，
  验签、`control_commits.signed_body`、`dedup.request_hash` 使用同一份规范字节；
  `Ed25519Hook` 也独立重算并逐字节对齐 `check.message`，不再依赖"解码器严格"的跨
  crate 隐含假设。
- **客户端 `updated_at`**：改名前读目标设备链上 `profile_updated_at`，取
  `max(now_ms, current + 1)`，消除多设备墙钟偏差/同毫秒连续改名的 409；relay 的严格
  单调校验仍是权威防线。
- **名字字符集**：`DeviceProfileV1::validate` 额外拒绝零宽/格式符（`U+200B..=U+200F`、
  `U+2060..=U+2064`、`U+FEFF`、`U+00AD`）、BiDi 控制（`U+202A..=U+202E`、
  `U+2066..=U+2069`）与行/段分隔符（`U+2028`/`U+2029`）。
- **生产验签回归**：`crates/relay/tests/device_profile.rs` 用真实 `Ed25519Hook` 覆盖
  非管理签名、非 active 目标、重放不追加、同 id 不同 body、`updated_at` 不前进、
  跨 vault profile 六条路径。

## 修订 B（2026-11-26）：设备自签自己的名字，不需要审批

现场反馈：Join 设备没有管理密钥，原设计下连**自己**的名字都不能改；用户明确要求
"改个名不需要批准"。

### 结论

- 保留管理签名 `device.profile` 作为**管理设备改自己**时的签名方式；不能改其它设备；
- 新增 **设备自签** `device.profile.self`：任何 active 设备都可以改**自己**的名字，
  不需要管理设备参与、不需要审批；relay 用该设备在控制链上的已签证书
  （`DeviceCertV1.sign_ed25519_pub`）验签，且强制 `profile.device_id == 本机`。
- 两个 kind 共用 `DeviceProfileV1` body，签名域互不复用：
  - 管理：`MN/v1/device-profile\0 || instance || vault || CDE(profile)`
  - 自签：`MN/v1/device-profile-self\0 || instance || vault || CDE(profile)`
- 端点请求外层新增可选字段 4 `signer`（0=管理，1=设备；缺省 0 兼容旧客户端）；
  `signer=1` 时 actor 必须是目标设备，签名用目标设备 `devices.sign_pk` 验证。
- 单调性仍是权威：`updated_at` 严格递增；管理设备可用 `max(now, current+1)` 覆盖
  设备写入的未来值（只能影响自己/被管理设备的名字，不参与授权）。
- **schema v16**：`vaults.control_format`（1/2/3，单调）与 `devices.profile_signer`
  （0/1/NULL）；管理写入推进到 2，自签写入推进到 3。`/state` 字段 16 返回该列；
  新客户端支持 3，旧客户端看到 3 会明确拒绝升级而不是 fail-stop 到未知 kind。
- UI：**只有本机行**渲染「改名…」；其它设备行不出现改名入口（任何设备，包括管理设备，
  都不能改别人的名字）。没有审批/二次确认。

### 测试

- relay `device_profile.rs`：管理签名 6 条 + 自签成功/改别人/管理签名冒充自签 3 条；
- sync `dev_local.rs`：Join 设备自签改名，A 端 replay 看到名字，`control_format == 3`；
- migration `v14→v17`：五列/索引到位、旧设备行保留、重复 apply 幂等；
- UI `dev_sync_devices`：本机行有改名入口；其它设备行没有入口；Join 设备也可改自己。

### 部署/回滚

- 仍要求 **relay 先升级到 schema v17**，再升级所有设备；旧客户端（支持格式 2）
  在自签记录出现后会明确拒绝（`control_format=3`），不会静默接受。
- 回滚：自签记录写入前可回滚 relay 二进制（schema v16 向后兼容 v15 代码？**不行**：
  v15 代码不认识 v16 列但可打开；实际回滚只允许恢复完整快照）。自签记录写入后，
  旧客户端必须升级；不要回退 relay 到 v15 二进制。

## 修订 B 补充：relay 同步日志按设备归属（schema v17）

设备名只解决"设备是谁"；为了让 relay 上的同步日志也能按设备区分，补了认证归属：

- `log` 表新增 `device_id BLOB`（nullable，`CHECK(length=16)`），由 `log::append` 从
  已鉴权 actor 写入；旧行/控制事件无法回溯，保持 NULL；
- 新索引 `log_device(vault_id, device_id, relay_seq)`；
- 管理页 vault 详情新增「同步日志（最近 50 条）」：`relay_seq / 设备（名字 + 短 id）/
  kind / 时间`；设备名来自 `devices.display_name`，旧记录显示 `—（旧记录/控制事件）`；
- `SCHEMA_VERSION = 17`，v16→v17 纯新增列 + 索引；v15 回填条件放宽为
  `profile_updated_at IS NOT NULL OR display_name IS NOT NULL`；`infer_schema_version`
  要求 v15/v16 标记完整才允许判定 v17，半迁移 fail-closed；`/log` wire 响应不变
  （不向客户端暴露设备归属，避免扩大 relay 可见面）。请求日志 `[req] ... device=<短 id>` 也带
  已鉴权设备（无设备路由显示 `-`），便于外部日志按设备 grep。改名端点支持
  `RELAY_ALLOW_DEVICE_PROFILE=0/false` kill switch（403），无需回滚 schema/客户端。
- 回滚：v17 只加列/索引；旧 v16 代码可打开 v17 库（忽略新列），但管理页不会显示
  设备归属；如需回退旧 binary，仍建议恢复完整快照。

