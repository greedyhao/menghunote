# 本地未引用资产 GC（ADR 0019 §4 的本机 MVP）

> 2026-11-27。用户裁定：**先做本机未引用清理**，不启用跨设备/relay 的完整 lifecycle
> （加密删除意图/墓碑、设备 ACK、relay 对象回收仍后置）。
> 不改 relay / wire / schema；不新增表；只删本机 `assets` 行。

## 1. 范围与边界

- **只清本机字节**：`assets.data IS NOT NULL` 且**没有任何保护根**的资产。
- 保护根（任一命中即不是候选）：
  1. `asset_refs`（当前或历史 `body_seq` 都算）；
  2. `versions.asset_hashes`（历史版本恢复仍可能用到）；
  3. 同步 outbox（`object_id` 精确匹配，或关联 `loro_updates.payload` 里的
     `asset://<64 hex>`）；
  4. `baseline_apply_assets`（checkpoint/bootstrap journal）；
  5. `assets.data IS NULL`（远端占位/未下载）——永远不是候选。
- 保护根解析失败（版本 hash 长度不是 32 倍数、outbox 缺 payload/未知 state 等）
  **fail-closed**：整次清理一个字节都不写。
- **不碰 relay**：不在 relay 上删对象、不加墓碑、不要求设备 ACK。
  其它设备的数据与引用不受影响；如果本机删掉的字节之后又被远端引用，
  客户端会从 relay 重新下载（前提是它曾被上传；从未上传的资产不可能有远端引用）。
- **不改 schema**：复用既有 `assets.orphan_since`（Unix 秒）。

## 2. 宽限期与标记

- 默认宽限期 **7 天**（`menghutote_storage::ASSET_GC_DEFAULT_GRACE_SECS`）。
- `orphan_since = NULL` 的候选在第一次清理时**只标记**为 `now`，不删除；
  只有 `orphan_since <= now - grace` 才物理删除。
- 已重新被引用/保护的旧标记会清回 `NULL`（在同一个写事务里），避免"旧时间戳
  让下一次孤儿提前过期"。
- `orphan_since` 是懒维护的：只由本地 GC 扫描写入/清除，不挂在编辑热路径上。

## 3. 原子性

`Vault::purge_asset_gc(now, grace, limit)` 在 **worker 线程的单个
`BEGIN IMMEDIATE` 事务**里：

1. 重新执行 `scan_in_source`（与只读 `scan_asset_gc` 同一套保护根解析）；
2. fail-closed 直接返回，不写；
3. 清除受保护资产的旧标记；
4. 候选：首次标记 / 过宽限期 `DELETE FROM assets` / 仍在宽限期只计数；
5. commit。

扫描与删除在同一事务里，保护根不会在两者之间漂移；`asset_refs` 的外键也不会被
违反（候选按定义没有引用）。每轮最多处理 `ASSET_GC_MAX_CANDIDATES = 4096` 个候选
（`remaining_eligible` 报告剩余，下次继续）。

## 4. UI（设置 → 同步 →「未引用资产」）

- 固定 selector：`settings-asset-gc` / `settings-asset-gc-scan` /
  `settings-asset-gc-clean` / `settings-asset-gc-status` /
  `settings-asset-gc-confirm` / `settings-asset-gc-cancel` /
  `settings-asset-gc-mark-only`（只标记确认说明，仅 `mark_only` 时渲染）/
  `settings-attachment-list-open`；
- 「扫描」= 后台只读 `plan_asset_gc`，**只要存在候选就一定显示计划**：候选 N 个 /
  X；可立即清理 M 个 / Y；K 个仍在宽限期。首次扫描的孤儿 `orphan_since = NULL`，
  M = 0，但计划行仍会显示（不再误报「没有未引用资产」）；
- 候选为 0 时区分两种空态：本机没有资产 → 「没有未引用资产（或都还在保护根里）」；
  有资产但都被保护根挡住 → 列出总数与各保护根计数（正文引用/历史版本/同步队列/
  基线/仅占位），这正是「全部附件窗口里看得到、扫描却没有候选」的原因；
- 「清理…」= 二次确认（「确认清理 / 取消」），确认后后台 `purge_asset_gc`；
  只要存在候选就可点（**包括全部还在宽限期**）：此时二次确认会明确写「本次只会标记
  N 个候选，不删除任何字节」，清理结果是「已标记 N 个候选，7 天后可清理」；
- 没有候选或 fail-closed 时「清理…」置灰；
- 「查看所有附件…」= 只读覆盖层，列出全部 `assets`（含已引用/未引用/仅占位），
  见 [`attachment-list.md`](attachment-list.md)；
- 清理完成后顺手刷新「仓库大小」行；
- 文案走 `crates/i18n`（中英），数字/字节/错误原文不翻译。

## 5. 测试

| 层 | 用例 |
| --- | --- |
| `crates/storage/tests/asset_gc.rs` | 14 个（新增 6）：首次只标记 → 宽限期不删 → 过期才删；保护根/占位永不删；旧标记在重新引用后清掉；fail-closed 不改库；计划分类；`limit`/剩余计数 |
| `crates/app/src/dev_sync/asset_gc.rs` | 8 个：状态机（扫描/确认/取消/完成/失败/fail-closed 不启用清理）+ 宽限期首次扫描显示计划且可标记 + 无候选时解释保护根 + 空库空态 |
| `crates/app/tests/sync_ui_product.rs` | `local_vault_asset_gc_scan_then_clean`：真实本地库 + AppRoot 设置页，插入旧孤儿 → 点扫描 → 确认清理 → `assets` 行消失；`local_vault_asset_gc_first_scan_marks_candidates_instead_of_empty`：首次孤儿可扫描出候选并只标记（不删除）；`local_vault_attachment_list_shows_all_assets` / `local_vault_attachment_list_previews_images`：全部附件窗口与图片预览 |
| `crates/storage` | `asset_store::tests::list_asset_usage_includes_all_assets_and_reference_titles`：全部资产 + 引用次数/标题 + 正文链接名 |

## 6. 已知限制 / 明确未做

- **不是跨设备/relay GC**：不做加密删除意图、墓碑、设备 ACK、relay 对象回收、
  `key_epoch` 轮换对象回收（ADR 0019 §4 的完整 lifecycle 仍后置）；
- **不做连续/定时自动清理**：只在设置页手动触发；崩溃/强杀不会导致半删（单事务）；
- **SQLite 文件不一定立刻变小**：删除只释放页面供复用；不做 `VACUUM`（会长时间占写锁）；
- **不做资产字节校验**：不重新哈希 `assets.data`（写入路径已保证内容寻址）；
- **版本保护依赖 `versions.asset_hashes` 的布局**：布局未知/损坏一律 fail-closed；
  `versions` 的写入方（笔记历史）当前写的是 32B hash 拼接，与扫描口径一致。
