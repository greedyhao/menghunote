# 真实 TLS relay 验收（2026-11-27）

## 环境

- relay：`https://zh-menghu-relay.odn.cc`（用户已有生产部署，反向代理终止 TLS）；
- 客户端：Linux，系统信任根；`RelayMode::RemoteTls`；v2 API 面；
- 票据：用户提供的一次性 `mn-pair://create` 链接；**链接/ticket 未写入仓库、
  未打印、测试后即丢弃**。

## 步骤

1. `CreateLink::parse` 解析 `mn-pair://create`，校验 `https` / vault id / ticket；
2. `create_vault_with_ticket` 走 `POST /v2/vaults`，真实 TLS + 系统根验签；
3. `publish_initial_pair_with_identity` 发布初始基线（checkpoint/资产）；
4. 建一篇笔记后 `DevLocal::sync_once` 推送；
5. `create_invite_link` 生成 v2 邀请，B `InviteJoin::redeem` → A 批准 →
   B `InviteJoin::finish` bootstrap；
6. B 同步并读到 A 的笔记，验证跨设备同步闭环。

## 结果

```text
[real-tls] create/publish/invite/join/sync OK
vault=49e23f25c552fd657429b1172232b2fc
device=2e568c194e6a15092a1d8b21a0b4434a
test result: ok. 1 passed; 0 failed; 0 ignored; finished in 13.06s
```

同步日志（公开计数，无路径/token）：

```text
pull events=2 stored=2 update_prefetch=2 elapsed_ms=432
pull events=2 stored=2 update_prefetch=2 elapsed_ms=473
```

## 覆盖与未覆盖

- 已验证：真实 TLS 创建/发布/邀请/加入/双向同步；系统根证书链/主机名校验；
  HTTP keep-alive 与 UPDATE worker 预取在真实 TLS 下可用（`update_prefetch=2`）；
- **未覆盖**：Windows DPAPI + 系统根组合、25s 代理空闲断连、401/403 重认证、
  4 worker 握手计数、长时间 soak；这些仍按 U5/U8 清单待验；
- 该票据只能使用一次；本次持久实例保留见下节。

## 当前测试实例（持久保留）

2026-11-27 第二次真实 TLS 验收使用的 vault：

```text
vault  = 49e23f25c552fd657429b1172232b2fc
relay  = https://zh-menghu-relay.odn.cc
root   = target/tmp/real-tls-manual-49e23f25
A      = target/tmp/real-tls-manual-49e23f25/a/vault.sqlite3
B      = target/tmp/real-tls-manual-49e23f25/b/vault.sqlite3
```

本地 A/B 库、受保护身份、A 恢复码（`a/recovery-code.txt`，0600）都保留。
后续测试继续复用这两个实例：A 有管理私钥，可生成邀请/批准；B 是普通设备。
**不要**写入真实数据；这是目标 `target/` 下的临时验收实例。

历史：第一次票据的 vault `6a6a7ffcfc21764b8d323c3a4aa28d34` 远端仍在，但本地
A/B 是当时的 `TempDir`、已删除且恢复码未保留，不能继续作为 A 使用；仅作已消费
票据的残留记录。

## 测试接口

测试文件 [`crates/app/tests/real_tls_acceptance.rs`](../../crates/app/tests/real_tls_acceptance.rs)
默认 `#[ignore]`，接口如下：

| 环境变量 | 必填 | 含义 |
| --- | --- | --- |
| `MN_REAL_CREATE_LINK` | 创建时是 | 一次性 `mn-pair://create?...` 链接；只在内存解析，不落盘/不打印 |
| `MN_REAL_TEST_ROOT` | 是 | 持久测试目录；创建时必须不存在，后续复用必须存在 |
| `MN_REAL_XDG` | 后续复用是 | 持久实例的用户主键目录；当前为 `<root>/xdg`，必须 0700 |
| `MN_REAL_RELAY` | 否 | relay origin，缺省 `https://zh-menghu-relay.odn.cc` |

运行：

```bash
MN_REAL_CREATE_LINK='mn-pair://create?...' \
MN_REAL_TEST_ROOT="$PWD/target/tmp/real-tls-manual-$(date +%s)" \
  cargo test -p menghunote-app --features dev-sync \
  --test real_tls_acceptance -- --ignored --nocapture
```

成功后保留：

```text
<root>/a/vault.sqlite3          # A 实例库
<root>/a/dev-identity.bin       # A 受保护身份
<root>/a/recovery-code.txt      # A 恢复码（0600；秘密，勿提交）
<root>/b/vault.sqlite3          # B 实例库
<root>/b/dev-identity.bin       # B 受保护身份
```

后续继续测试时复用这两个实例：A 有管理私钥，可生成邀请/批准；B 是普通设备。
**不要**把 `recovery-code.txt` 或 ticket 写进仓库；测试目录已在 `.gitignore`
的 `target/` 下。需要清理时手动删除整个 `<root>`。

## 缓存失效验收（U8，2026-11-27）

保留实例上已新增并跑通：

```text
test real_tls_control_cache_invalidates_after_rename ... ok
[real-tls] cache invalidation OK
A=5c317a0c39f82471c92c4c896ca47ac7
B=2e568c194e6a15092a1d8b21a0b4434a
finished in 5.25s
```

验证内容：

1. B 新 client 从 `RelayControlCache` 命中已验证控制链；
2. A 自签改名推进 `control_rev`；
3. B 同一 client 再读 `/state` 后，旧控制链快照不得再命中，成员视图必须出现 A 的新名字；
4. B 自签改名后 A 同步，A 成员视图必须出现 B 的新名字。

命令（复用当前实例）：

```bash
MN_REAL_XDG="$PWD/target/tmp/real-tls-manual-49e23f25/xdg" \
MN_REAL_TEST_ROOT="$PWD/target/tmp/real-tls-manual-49e23f25" \
  cargo test -p menghunote-app --features dev-sync \
  --test real_tls_acceptance real_tls_control_cache_invalidates_after_rename \
  -- --ignored --nocapture
```

该用例会改写 A/B 的显示名，但不删库、不吊销、不轮换。

## 真实 TLS worker 池（2026-11-27）

保留实例上新增并跑通：

```text
[real-tls] worker pool OK updates=24 handshakes=5
pull events=24 stored=24 update_prefetch=24 elapsed_ms=907
test real_tls_update_worker_pool_uses_bounded_handshakes ... ok
finished in 7.00s
```

验证内容：

- A 侧新增 12 篇笔记（12 条正文 UPDATE + 结构 UPDATE，共 24 条）；
- B 拉取时 `update_prefetch_hits=24`，确认跨对象 UPDATE 预取生效；
- 整轮真实 TLS 新增握手只有 **5 次**（主路径 + 4 个长驻 worker），不随 24 条
  UPDATE 线性增长；
- 测试使用新增的只读诊断接口 `http_transport::tls_handshake_count()`。

命令：

```bash
MN_REAL_XDG="$PWD/target/tmp/real-tls-manual-49e23f25/xdg" \
MN_REAL_TEST_ROOT="$PWD/target/tmp/real-tls-manual-49e23f25" \
  cargo test -p menghunote-app --features dev-sync \
  --test real_tls_acceptance real_tls_update_worker_pool_uses_bounded_handshakes \
  -- --ignored --nocapture
```
