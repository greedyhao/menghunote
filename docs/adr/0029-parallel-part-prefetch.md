# ADR 0029：同步读回的分片并发预取

- 状态：**已实现（2026-11-26）**；仅分片 GET 并发，验签/解密/落库/控制链保持串行。
- 关联：ADR 0006（同步 v1）、ADR 0028（控制链版本门）、用户 2026-11-25 的第 4 项
  「一次性同步数据很多时考虑并发预取」。

## 背景

一次大同步的时间主要花在**串行读回对象分片**：`fetch_object_inner` 逐片
`GET /parts/{n}`，等上一片 RTT + 传输结束后才开始下一片。资产/快照/清单一旦多片，
延迟线性叠加；用户现场「一次同步很多数据」时尤其明显。

约束：

- 不能改变任何持久化/冲突语义：验签、摘要、解密、inbox/outbox 写入、integrate 仍必须
  在**单一串行路径**上完成；
- relay 有入口限流（v2 数据面默认 3000 次/分钟），并发不能无界；
- 客户端当前只有一个可变的 `HttpRelayClient`（token/控制链缓存都是私有状态），
  不能把 `&mut client` 跨线程共享；
- 测试里有大量只实现 `RelayClient` 的 fake，不能为了并发强制它们 `Send`/`Clone`。

## 决定

1. **只并行 GET 分片**：新增 `crates/sync/src/prefetch.rs`，`fetch_parts` 一次取完
   `[0, part_count)`（或 `fetch_range` 取一段），返回顺序与分片号一致；
2. **并发度 ≤ 4**（`available_parallelism`、分片数、常量 4 三者取小）；分片数 ≤ 2
   时直接串行，避免小对象（绝大多数 update 只有 1 片）的线程开销；
3. **只有具体 `HttpRelayClient` 能并发**：`RelayClient::as_prefetch_client()` 默认
   `None`；具体实现覆盖为 `Some(self)`，`prefetch` 用它 downcast 到
   `HttpRelayClient<StdTcpTransport, SystemClock>`，再 `forks_for_prefetch(n)` 克隆出
   n 个**只读 fork**。fake/其它实现自动回退 `fetch_serial`，行为与旧路径逐字节一致；
4. **fork 只共享已刷新的 bearer token 与传输配置**：不共享控制链缓存、pin、
   committer、epoch root；fork 绝不写控制链/不提交 pin。token 先由主客户端刷新一次；
   fork 期间若 token 过期，各 fork 的 `send` 会各自重新认证（relay 认证无状态），
   失败则整个对象失败并由外层同步轮次重试；
5. **所有验证/写库仍在主线程串行**：`fetch_object_inner` 先取全部分片，再按原顺序
   逐片验 header/摘要/解密；`verify_update_event` 同样先取全片再验签；
6. wire/schema/错误码**零变化**；trace 增加 `prefetch` scope（分片号/字节/耗时/串行或
   并发），不新增秘密。

## 后果

- 多片资产/快照/清单的读回延迟从 `Σ RTT` 降到约 `⌈n/4⌉ × RTT`；单片小对象不变；
- 峰值内存最多 4 片（受对象类型单片上限约束），不会按整个对象放大；
- 并发只发生在读路径，`integrate`/ACK/control 仍串行，崩溃/重试语义不变；
- 页级预取已实现（见下节）；跨对象资产预取仍未做，需要共享 token 的多客户端生命周期；
- 认证 token 过期时的并发刷新可能产生最多 4 次认证请求；相对整轮同步可忽略，
  但应在 relay 入口限流下观察；
- 真实 TLS/Windows 未验；e2e 用 9 MiB 资产走 3 分片验证逐字节一致。

## 落地切片

- P0（本 ADR）：分片并发 + fake 回退 + 9 MiB 资产 e2e；
- ~~P1（可选）：页级预取（2 深度流水线）~~ **已完成**；
- ~~P2（可选）：跨对象资产预取~~ **已完成**（2026-11-26，见下节）。

## 页级预取（2026-11-26 完成）

`SyncEngine::pull_all` 在消费当前页事件期间，用只读 fork 后台拉取 `next_cursor`
指向的下一页；当前页处理完 join，下一页直接消费。约束：

- 只有具体 `HttpRelayClient` 能 fork；fake/其它实现自动回退串行；fork 前 token
  余量不足 5 分钟会提前续期，降低长预取/下载中的 401；
- 每页仍单独 durable 提交 cursor/inbox；当前页失败不推进游标；**成功页先提交
  cursor/高水位，再 join 预取线程**，下一页网络抖动不会拖慢当前页持久化；
- `pull_pages_inner` 在距 `MAX_PULL_PAGES` 最后一页时关闭预取，避免多发注定被丢弃的请求；
- 预取失败（token 过期/网络）只记录 trace，下一次回退根 client 串行拉取；
- 最多 8 页/轮；页未满/游标不前进即停；
- 跨对象资产预取仍未做。

## 跨对象资产预取（2026-11-26 完成）

`pull_inner` 在本页事件循环前扫描 `ASSET` 事件，用独立 fork 并发下载并完成
AEAD/上下文验证，最多 **2 个对象 / 64MiB 声明明文**；事件循环真正消费 ASSET 时
再 join/复用结果，失败或超界回退原有串行下载。已消费/已 received 的 ASSET 不预取。
预取线程不写 durable 记录，落库/跳过记录仍只由事件处理路径完成。

## Stage B 后续：跨对象 UPDATE 预取（2026-11-26）

现场一次 pull 有 **87 条单分片 UPDATE**，事件循环逐个 GET，单个 ~100–1000ms，
`pull elapsed_ms=18991`；页未满（<256）时页级预取不触发，分片级并发也因
`part_count=1` 失效。

- `pull_inner` 在事件循环前按页扫描 UPDATE，最多 **4 个对象 / 16 MiB 声明明文**
  并发预取原始分片；消费一个后从游标补位，形成滚动窗口；
- 4 个**长驻 worker**，每个持一条独立 keep-alive 连接并跨对象复用；不是每个对象
  新建 TLS（现场 99 条 UPDATE 曾产生 99 次约 110ms 握手）；滚动预取 99 条 UPDATE 已从 19.0s 降至 7.2s；4 个 worker 跨对象复用连接后，现场 84 条 UPDATE 实测 `pull elapsed_ms=2165`（请求延迟约 77ms、无新增 TLS 握手）。
- 预取线程只做只读 GET，不验签/解密；主线程仍按日志顺序做完整验证；
- 任一对象预取失败只回退该对象串行，不改变正确性；页失败置取消标记；
- `prefetch fork` 仍独立空池，不复用主路径共享连接。

## Stage B：全局预取并发闸（U16，2026-11-27）

单页最坏形状：4 个 UPDATE worker + 4 个分片线程 + 2 个 ASSET + 1 个页预取。
新增 `prefetch_gate` 给**在途 HTTP 请求**一个进程级上限（默认 12，最小 10、
最大 32，可用 `MENGHUNOTE_PREFETCH_MAX_IN_FLIGHT` 调整）；串行分片、并发分片、
页级 `log` 请求在真正发请求前 acquire，请求结束 drop 归还。

只限制在途请求，不限制 worker 数量；UPDATE worker 的多分片请求与主路径共用同一
闸，不会因错误路径 detach 的线程叠加把连接/内存推到不可控。默认 12 覆盖当前
最坏形状；低于 10 会被钳制，避免 4 worker 的多分片请求互相等待成死锁。
