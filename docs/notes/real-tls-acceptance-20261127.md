# 真实 TLS relay 验收（2026-11-27）

## 环境

- relay：`https://<relay-host>`（用户已有生产部署，反向代理终止 TLS；地址已脱敏，真实域名见运维私档）；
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

## 首次结果（2026-11-27）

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

- 2026-11-27 首次已验证：真实 TLS 创建/发布/邀请/加入/双向同步；系统根证书链/主机名校验；
  HTTP keep-alive 与 UPDATE worker 预取在真实 TLS 下可用（`update_prefetch=2`）；
- 当时未覆盖：Windows DPAPI + 系统根组合、25s 代理空闲断连、401/403 重认证、
  4 worker 握手计数、长时间 soak。除 Windows 专属项外，已于 2026-12-15 在 Linux 真实 TLS
  补齐（见下方「2026-12-15 Linux P0 同步矩阵」）；Windows 专属仍按 U5/U8 清单待验；
- 该票据只能使用一次；本次旧实例已随 `target/` 清理，见下节「当前测试实例」与历史说明。

## 当前测试实例（持久保留）

2026-12-15 真实 TLS 验收使用的 vault（放仓库内 `.acceptance/`，已 `.gitignore`，
避免清理 `target/` 时被连带删除）：

```text
vault  = 576939cb0e81bc4c170f4528eb914297
relay  = https://<relay-host>
root   = .acceptance/real-tls-576939cb0e81bc4c170f4528eb914297
A      = .acceptance/real-tls-576939cb0e81bc4c170f4528eb914297/a/vault.sqlite3
B      = .acceptance/real-tls-576939cb0e81bc4c170f4528eb914297/b/vault.sqlite3
```

本地 A/B 库、受保护身份、A 恢复码（`a/recovery-code.txt`，0600）都保留。
后续测试继续复用这两个实例：A 有管理私钥，可生成邀请/批准；B 是普通设备。
**不要**写入真实数据；这是仓库内 `.acceptance/` 下的持久验收实例（不入库）。
2026-12-15 本轮已在该实例上重跑 create/join/sync、改名缓存失效、UPDATE worker 池
三条用例，全部通过（见下文各节命令，环境变量指向上面的 `root` 与 `<root>/xdg`，
`MN_REAL_RELAY` 必须显式设置）。

历史：第二次票据的 vault `49e23f25c552fd657429b1172232b2fc` 远端仍在，但本地
A/B 放在 `target/tmp/real-tls-manual-49e23f25`，2026-12-15 发现已被清理，恢复码
未保留，不能再作为 A 使用；第一次票据的 vault
`6a6a7ffcfc21764b8d323c3a4aa28d34` 同样只有远端残留。两者仅作历史记录。

## 测试接口

测试文件 [`crates/app/tests/real_tls_acceptance.rs`](../../crates/app/tests/real_tls_acceptance.rs)
默认 `#[ignore]`，接口如下：

| 环境变量 | 必填 | 含义 |
| --- | --- | --- |
| `MN_REAL_CREATE_LINK` | 创建时是 | 一次性 `mn-pair://create?...` 链接；只在内存解析，不落盘/不打印 |
| `MN_REAL_TEST_ROOT` | 是 | 持久测试目录；创建时必须不存在，后续复用必须存在 |
| `MN_REAL_XDG` | 后续复用是 | 持久实例的用户主键目录；当前为 `<root>/xdg`，必须 0700 |
| `MN_REAL_RELAY` | 复用实例时是 | relay origin；真实地址不入库，必须显式设置（创建用例从票据链接取 relay） |

运行：

```bash
MN_REAL_CREATE_LINK='mn-pair://create?...' \
MN_REAL_TEST_ROOT="$PWD/.acceptance/real-tls-manual-$(date +%s)" \
  cargo test -p menghunote-app --features dev-sync \
  --test real_tls_acceptance real_tls_create_publish_invite_join_sync \
  -- --ignored --nocapture --test-threads=1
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
**不要**把 `recovery-code.txt` 或 ticket 写进仓库；测试目录在仓库根 `.acceptance/`，
已由 `.gitignore` 的 `/.acceptance/` 忽略。需要清理时手动删除整个 `<root>`。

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
MN_REAL_RELAY="https://<relay-host>" \
MN_REAL_XDG="$PWD/.acceptance/real-tls-576939cb0e81bc4c170f4528eb914297/xdg" \
MN_REAL_TEST_ROOT="$PWD/.acceptance/real-tls-576939cb0e81bc4c170f4528eb914297" \
  cargo test -p menghunote-app --features dev-sync \
  --test real_tls_acceptance real_tls_control_cache_invalidates_after_rename \
  --offline -- --ignored --nocapture --test-threads=1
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
MN_REAL_RELAY="https://<relay-host>" \
MN_REAL_XDG="$PWD/.acceptance/real-tls-576939cb0e81bc4c170f4528eb914297/xdg" \
MN_REAL_TEST_ROOT="$PWD/.acceptance/real-tls-576939cb0e81bc4c170f4528eb914297" \
  cargo test -p menghunote-app --features dev-sync \
  --test real_tls_acceptance real_tls_update_worker_pool_uses_bounded_handshakes \
  --offline -- --ignored --nocapture --test-threads=1
```

## 2026-12-15 Linux P0 同步矩阵（SYNC-02）

新票据创建的实例 vault `576939cb0e81bc4c170f4528eb914297` 放在仓库内
`.acceptance/real-tls-576939cb0e81bc4c170f4528eb914297`（已 `.gitignore`，不再放
`target/` 下）。下面全部用例都在本机 Linux 上对真实 TLS relay（系统信任根）执行，
`MN_REAL_XDG=<root>/xdg`、`MN_REAL_TEST_ROOT=<root>`；新增用例在
[`crates/app/tests/real_tls_acceptance.rs`](../../crates/app/tests/real_tls_acceptance.rs)。

| 场景 | 用例 | 结果 |
| --- | --- | --- |
| create → publish → invite → join → 双向同步 | `real_tls_create_publish_invite_join_sync` | 通过（12.37s） |
| 改名后控制链缓存失效（U8） | `real_tls_control_cache_invalidates_after_rename` | 通过（5.39s） |
| UPDATE worker 池握手数 | `real_tls_update_worker_pool_uses_bounded_handshakes` | 通过（24 UPDATE / 5 握手，7.32s） |
| 吊销 → 403 REVOKED → 清缓存重认证 | `real_tls_revocation_forces_reauth_and_blocks_revoked_device` | 通过（14.41s，`auth_rev` 前进） |
| 密钥轮换 → B apply 新 epoch → 继续同步 | `real_tls_rotation_switches_epoch_and_keeps_sync_alive` | 通过（epoch 1→2，grant=2，revoked=1，28.89s） |
| 25s keep-alive 空闲淘汰 | `real_tls_idle_connection_is_evicted_after_25s` | 通过（复用 0 握手；空闲 26s 后 1 次新握手；27.83s） |
| 连续同步 soak（覆盖 token TTL） | `real_tls_soak_round_trip`（`MN_REAL_SOAK_SECS=650`） | 通过（176 轮，650.77s，0 failed） |
| relay 重启后重连（本地 TLS harness） | `crates/sync/tests/relay_restart.rs::client_recovers_after_tls_relay_restart` | 通过（2.47s） |

要点：

- **吊销/重认证**：临时设备 C 被 A 吊销后，C 的同步返回 `REVOKED` 且
  `is_retryable() == false`（显式失败、不静默卡死）；`auth_rev` 前进使 B 缓存里的旧
  token 被 relay 以 `403 REVOKED` 拒绝，客户端清 token/控制链缓存、重认证一次后恢复，
  A 继续正常同步，权威成员视图把 C 标为 `Revoked`。
- **轮换/重新拉取**：A 发起轮换（把之前 status-only 吊销的 C 写进 `revoke[]`）并激活
  epoch 2；B `apply_latest_epoch` 后双方把新身份写回受保护身份文件，在新 epoch 下
  继续写读同步（A 写新笔记 → B 可见）。
- **25s 空闲**：同一 `SharedTransportPool` 连续两轮复用 0 次握手；空闲 26s 后下一轮
  丢弃旧连接、新建连接（1 次握手）并同步成功，token 缓存仍跨轮命中。
- **soak**：A/B 交替写同一篇正文并互相同步，650 秒 176 轮全部成功、每轮读端都看到
  新行（约 352 次同步，日志无 WARN/ERROR），覆盖了 600s token TTL 的自然过期窗口。
- **401 与 403 的分工**：`401` 清缓存重认证由
  `crates/sync/src/http_relay.rs` 单元测试 `cached_token_401_clears_cache_and_retries_once`
  覆盖（mock transport 返回 401）；真实 relay 上通过 `auth_rev` 前进触发的是
  `403 REVOKED`，客户端走同一条清缓存 → 重认证 → 重试一次路径。
- **relay 重启**：真实部署的 relay 是共享实例，不能为测试重启；本地
  `menghunote-dev-relay` 新增 `DevRelay::restart()`（同 DB / instance / 端口 / TLS 证书
  重启监听），`client_recovers_after_tls_relay_restart` 验证断连后两侧仍能推送/拉取。
  该 harness 的验签 hook 放行，只证明连接/重连语义；真实鉴权由上面的真实 relay 用例
  覆盖。

复跑（复用实例；不要带创建用例，它要求 root 尚不存在且需要新票据；
`MN_REAL_RELAY` 必须显式设置为真实 relay origin，`<relay-host>` 见运维私档）：

```bash
export MN_REAL_RELAY="https://<relay-host>"   # 真实域名见运维私档
export MN_REAL_XDG="$PWD/.acceptance/real-tls-576939cb0e81bc4c170f4528eb914297/xdg"
export MN_REAL_TEST_ROOT="$PWD/.acceptance/real-tls-576939cb0e81bc4c170f4528eb914297"
cargo test -p menghunote-app --features dev-sync \
  --test real_tls_acceptance --offline -- \
  --ignored --nocapture --test-threads=1 \
  --skip real_tls_create_publish_invite_join_sync

# 仅本地连接/重连 harness：
cargo test -p menghunote-sync --test relay_restart --offline
```

注意：`real_tls_rotation_switches_epoch_and_keeps_sync_alive` 每次运行都会再推进一个
epoch；`real_tls_revocation_forces_reauth_and_blocks_revoked_device` 会新建一台临时
设备并吊销它（A/B 不受影响）。当前 vault 已到 epoch 2、有一台已吊销的临时设备。

仍留给 Windows 真机：DPAPI 身份封存、Windows 系统证书存储、Windows UI smoke；
同步协议/relay/加密其余路径已在 Linux 真实 TLS 上验证。
