# ADR 0032：跨轮设备 token 缓存

- 状态：已接受（2026-11-26）
- 关联：ADR 0010（auth_rev 失效）、ADR 0031（控制链缓存）

## 背景

`DevLocal::sync_once` 每轮新建 `HttpRelayClient`，即使控制链已由 ADR 0031 复用，
每轮仍要重新走 `POST /auth/challenges` + `POST /auth/tokens`（远程 TLS 下两次 RTT）。
token 是短期 bearer 凭证，在有效期内、同一 origin/vault/device/API 面可复用。

## 决定

新增 `RelayTokenCache`（进程内、不落盘、单槽位）：

- app worker 持有 `Arc<RelayTokenCache>`，经 `RelayContext::with_token_cache` 注入；
- 安装条件：origin / vault / device / API 面完全一致，且剩余有效期 > 60s；
- 安装后的 token 只用于请求；第一次 `/state` 仍校验 `auth_rev`：
  不匹配立即清 token + 控制链缓存并重新认证；
- relay 返回 401（token 过期/relay 重启）或 403 REVOKED 时清缓存并重试一次；
- 认证成功（challenge→token）后写回缓存；token 不实现 `Debug`，避免日志泄漏；
- 默认无缓存（CLI/测试/其它调用方行为不变）。

## 后果

- 频繁同步轮次省掉 challenge/token 两次 RTT；`/state` 仍是每轮一次。
- token 失效路径与现有 401/403 重认证完全一致；不改变授权事实。
- 进程重启后 token 不持久化，仍从 challenge 开始。
- 测试：`control_cache_is_reused_across_sync_rounds` 同时断言 token 缓存命中。

## Stage B 修订（2026-11-26）

- token 缓存不再把服务端绝对 `expires_at` 与本机墙钟直接比较；
  `authenticate` 解析 token 响应的 `server_time`，用 `ttl = expires_at - server_time`
  推本机单调过期点（`Instant`），缓存安装/续期都用同一单调点；
- 本机时钟快/慢不再影响缓存命中率；challenge 的短时过期校验仍保留现有绝对时间检查。
- 本地过期点用**发 token 请求前**的单调时刻计算，认证 RTT 只会收窄缓存，不会放宽。
- `CachedToken` 与 client 内的 `TokenState` 在 drop 时 `zeroize` token 字符串，避免堆快照/崩溃转储残留。

