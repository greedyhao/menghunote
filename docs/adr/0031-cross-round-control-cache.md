# ADR 0031：跨轮控制链缓存

- 状态：已接受（2026-11-26）
- 关联：ADR 0013（控制 pin / 验证）、ADR 0010（auth_rev 失效）、ADR 0029（预取）

## 背景

`DevLocal::sync_once` 每轮都新建 `HttpRelayClient`。大差异同步/频繁自动同步时，
每轮都要重新认证、从 `after_rev=0` 拉完整 `/control` 并逐条验签 replay；控制链有
几十条记录时，这部分固定开销会主导小改动同步。

控制链在 `(control_rev, auth_rev, epoch)` 不变时是**不可变**的公开事实；本地
`sync.control_pin` 已经 durable 保存了验签后的链尾。缺的只是进程内跨轮复用。

## 决定

新增 `RelayControlCache`（进程内、不落盘）：

- app worker（`DevLocalRunner`）持有一个 `Arc<RelayControlCache>`，经
  `RelayContext::with_control_cache` 注入每轮新建的 client；
- client 只有在以下全部吻合时安装快照：
  `vault_id / api_version / manager_pub / relay instance / control_rev / pin.record_hash`；
- 安装后**第一次消费前仍读 `/state`**：`control_rev` 回退 fail-stop；
  `control_rev/epoch` 前进、`auth_rev` 变化都会丢弃快照并重新 `/control`；
- 快照只在完整验签且 durable pin 提交成功之后写入；
- 不缓存 token、不跳过任何签名/成员校验，只跳过重复下载与 replay；
- 默认无缓存（CLI/测试/其它调用方行为不变）。

## 后果

- 频繁同步轮次省掉重复 `/control` 全链 replay；`/state` 仍然每轮一次（用于
  发现控制/鉴权/epoch 变化）。
- 快照是内存中的已验证公开事实；进程重启后仍从 durable pin + relay 重新验证。
- 控制链推进或吊销时自然失效；不会把旧 active 集合继续当事实。
- 测试：`dev_local::control_cache_is_reused_across_sync_rounds`（真实 HTTP 两轮，
  第二轮命中缓存）。

## 评审修复（2026-11-26）

- `hits()` 只在安装的全部兼容校验通过后自增；负例覆盖 manager 不匹配与
  builder 顺序（先 cache 后 pin）。
- `with_control_pin` / `with_identity_control_pin` / `with_bootstrap_control_pin`
  都会尝试安装缓存，不再依赖 builder 调用顺序。
- `control_from_cache` 未校验期间，`control_kinds()` / `control_head_pin()` 不暴露快照。
- 错误路径不再 join 慢预取：页级句柄直接 drop，未消费 ASSET 预取置取消标记后
  detach；跨对象 ASSET 预取只有瞬态/鉴权错误才回退串行，密码学/完整性错误直接返回。

