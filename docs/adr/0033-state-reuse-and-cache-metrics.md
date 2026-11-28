# ADR 0033：两阶段同步的 `/state` 复用与缓存/预取指标

- 日期：2026-11-27
- 状态：已实施（Stage B 收口）
- 相关：ADR 0029 / 0031 / 0032

## 背景

Stage B 现场日志里一轮同步有 4 次 `/state`：

1. Prepare 决策 checkpoint；
2. 同一 Prepare 的 pull 再次读取；
3. Finish 的 ACK；
4. ACK 后设备列表刷新。

其中 2 和 3 后的刷新与上一请求在**同一 client、同一轮**内，重复请求没有带来额外
freshness；但 4 是跨命令的 UI 刷新，不能简单去掉。

## 决策

### Prepare 内复用

`DevLocal::sync_prepare` 在决策 catchup 前读一次 `/state`，随后 `pull` 通过
`SyncEngine::pull_with_state(state)` 复用同一份 state，不再重复请求。state 只在本轮
同一 client 内使用；不跨阶段、不落盘。

### Finish 后复用

`SyncEngine::ack_with_state()` 返回 ACK 使用的 `/state`；`sync_finish_with_members`
用 `HttpRelayClient::members_with_state(state)` 刷新成员视图，走同一套
`accept_state` 校验（control_rev 回滚、auth_rev、epoch、token 失效），只是不再发
一次 `/state`。

`members_with_state` 若需要重新拉控制链，使用传入 state；控制链信任门禁在发任何
请求前执行。成员刷新失败只记 warning，不影响已经完成的 tail push/ACK。

App 侧两阶段 `SyncOnce` 的 Finish 直接下发 `DevicesListed`；宿主不再为它补发
`ListDevices`。无会话同步与发布/轮换任务仍走原有刷新路径。

### 指标

`PullReport` 增加只读计数：

- `page_prefetch_hits`
- `asset_prefetch_hits`
- `update_prefetch_hits`
- `control_cache_hits` / `token_cache_hits`（Prepare 期间增量）

同步摘要与 `[sync] prepare` 日志直接打印，用于确认真实命中，而不是只看代码路径。

## 明确不做的

- **不跨 client/轮次缓存 `/state`**：auth_rev/控制链可能被其它设备推进，缓存 state
  会牺牲成员视图/吊销的 freshness；只复用同一 client 刚读到的 state。
- 不为省请求跳过 `accept_state` 校验。

## 后果

- 正常两阶段轮次从 4 次 `/state` 降到 2 次（Prepare 一次 + Finish/ACK 一次）；
- 成员视图仍保持与 ACK 相同的 freshness；
- 指标可直接从日志/摘要核对缓存与预取是否生效。

## 评审修复（2026-11-27）

- `prefetch_more_updates` 的判重补齐：`prefetch_update_ids`
  真正 `insert`；`UpdatePrefetchPool::queue` 对重复 `object_id` 直接返回成功，不覆盖
  receiver、不增加 `in_flight`（回归：`duplicate_update_queue_does_not_leak_in_flight_slot`）。
- `/state` 指标不再在 `pull_inner` 内打印（那时缓存差值尚未回填），改到 `sync_prepare`
  的 `[sync] prepare` 汇总；`[sync] pull` 只保留页/资产/UPDATE 预取指标。
- `OpOutcome` / `OpResult` / `SyncOnceReport` 增加 `devices_refreshed`；Finish 成员刷新失败
  （`FinishReport.members = None`）时宿主自动回退 `ListDevices`，不再静默陈旧。
- 用户触发的 `members()`（设备列表刷新）不再走缓存命中：pending 邀请不推进
  `control_rev/auth_rev`，只比对 `/state` 会返回旧缓存；显式刷新走 `members_authoritative()`，一律重新读 `/state` + `/control`。跨轮缓存仍只服务同步路径的 `members_with_state`。
