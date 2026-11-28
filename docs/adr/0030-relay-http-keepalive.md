# ADR 0030：relay 传输连接复用（HTTP keep-alive）

- 状态：**已实现（2026-11-26）**；修复现场 第 18 组 `81136a1` 大差异机器同步反复
  `TLS 握手失败（≈19.2s）：relay TLS 读写超时`。
- 关联：ADR 0006（同步 v1）、ADR 0013（生产 relay/TLS）、ADR 0029（分片并发预取）。

## 背景

现场日志（`zh-menghu-relay.odn.cc`，大差异同步）显示：每轮同步先做 3 次认证请求，
然后 `/state`、`/log`、`/control`、每个对象分片各发一次请求；**每个请求都新建
TCP+TLS 连接**（传输层固定 `Connection: close` + `read_to_end`）。一页 256 个事件、
每个事件至少 1 次分片 + 1 次 `/state` + 1 次 `/control` 时，一轮会产生数百次握手。

表现：前若干请求正常（TCP 30ms、TLS 80ms），随后某次握手在 19.2s 后失败
（`relay TLS 读写超时`），整轮 Prepare 失败；下一轮重新认证、从同一游标重放，
再次在随机请求上超时。判断为**入口/中间设备对高频新 TLS 握手的排队/限流**，
不是证书信任问题（`Tls` 与 `TlsHandshake` 已分开，见 ADR 0013 §4）。

## 决定

1. **所有方法复用连接**：`StdTcpTransport` 持有至多一条空闲 keep-alive 连接；
   所有方法都发 `Connection: keep-alive`，成功后把连接放回池。**写请求复用失败绝不
   重试**（避免传输层隐式重放，失败交给上层 `request_id` 去重/下一轮）；GET/HEAD
   复用失败才重建一次。
2. **按 HTTP/1.1 分帧读响应**：解析状态行/头，按 `Content-Length` 精确读体；
   支持 `Transfer-Encoding: chunked`（含 trailer）；两者都没有时读到 EOF 且
   **不复用**该连接。不再依赖"服务端关闭连接"来界定响应体。
3. **复用失败分流**：GET/HEAD 空闲连接被对端/中间设备关闭是正常竞态，丢弃后重建
   一次再发；POST/PUT 若在复用连接上失败，直接返回错误，不重建、不重放。
4. **连接/握手失败重试一次**：新建连接遇到 `Transport` / `TlsHandshake`（可重试）
   重试一次；`Tls`（本地证书校验失败）绝不重试。
5. **克隆体各自空池**：并发预取（ADR 0029）的每个 fork 独立一条连接，避免共享池
   把并发退化成串行；主客户端在轮次内复用同一条。
6. wire/schema/错误码/重试语义零变化；trace 增加"复用 keep-alive 连接"日志。

## 后果

- 握手次数从 **O(请求数)** 降到 **O(轮次/并发 fork 数)**；大同步不再因每请求握手
  排队而超时；
- 仍保留 30s 单次读写超时与可选总 deadline；空闲连接被服务端回收时自动重连；
- 明文 localhost 开发路径同样复用（DevRelay/测试服务器都是合法 HTTP/1.1 响应）；
- HTTP/1.0、无长度且不关闭的连接不复用（保守，避免挂起）；
- 服务端若对单连接请求数/空闲时间有更严格限制：GET/HEAD 会重连，写请求会返回
  可重试错误，下一轮由上层 request_id 去重后重发；不会静默重复提交。
- 真实 TLS/Windows 未验；单测覆盖复用、服务端关闭重连、chunked 三条路径，
  全量 sync 测试通过。

## 测试

- `get_requests_reuse_one_keep_alive_connection`：两次 GET 只 accept 一次；
- `post_requests_reuse_one_keep_alive_connection`：两次 POST 只 accept 一次；
- `write_reuse_failure_is_not_retried`：池连接失效后写请求报错，且不新建连接重放；
- `keep_alive_reconnects_when_server_closes_the_connection`：`Connection: close` 后重建；
- `chunked_response_is_decoded_and_connection_reused`：chunked 解码 + 复用；
- 既有 `request_deadline_cuts_off_a_silent_peer` 等超时/重定向测试保持通过。

## 评审加固（2026-11-26）

- **响应体硬上限 32 MiB**：`Content-Length` 超限、chunk 声明超限、chunked 累计超限、
  无长度 `read_to_end` 超限都在分配/读取前拒绝；chunked trailer 限 64 行 / 8 KiB。
- **拒绝歧义分帧**：非法 `Content-Length`、多个不同值、同时含 `Content-Length` 与
  `chunked`、不支持的 `Transfer-Encoding` 一律 `Transport` 错误并丢弃连接。
- **`1xx` 中间响应**：跳过并继续读最终响应头（最多 8 个）；`101` 明确拒绝；绝不把
  带残留响应的连接放回池中。
- **空闲过期**：池中连接空闲 ≥25s 直接丢弃，避免每次空闲后先打一次复用失败。

## Stage B：跨阶段共享池（2026-11-26）

- `SharedTransportPool` 按 canonical origin + `TransportPolicy` 绑定；app worker 在
  `DevLocalRunner` 持有，经 `RelayContext::with_transport_pool` 注入；
- `StdTcpTransport` 的 `clone()`（并发预取 fork）仍返回**独立空池**，避免并发退化；
- 空闲超时从 45s 下调到 **25s**，低于常见 30s 反向代理空闲阈值；
- 共享池不跨 origin/策略复用，切换 relay 不会串连接；额外信任根的 SHA-256 也纳入 key，
  同 origin 不同根集不能复用 TLS 连接。

