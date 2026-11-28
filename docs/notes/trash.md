# 回收站（查看 / 恢复 / 彻底删除）

> 2026-11-20 首版（查看 + 恢复）；2026-11-23 增加**彻底删除 + 保留期限设置**；
> 2026-11-27 增加**删除文件夹（递归软删）+ 恢复自动补回祖先目录**。
> 普通删除仍走 grow-only tombstone（ADR 0001 §3.3）；只有用户在回收站二次确认的
> 「彻底删除」才会移除结构节点与本地投影。

## 入口与 selector

- 最左 ribbon：`ribbon-trash`（兼容别名 `sidebar-trash`，lucide `trash-2` 图标）；
- 覆盖层：`trash-overlay` / `trash-panel` / `trash-close` / `trash-list` /
  `trash-row-<i>` / `trash-restore-<i>` / `trash-purge-<i>` / `trash-empty` / `trash-error`。
- 设置页「回收站」分类：`settings-nav-trash` / `settings-section-trash` /
  `settings-trash` / `settings-trash-retention-7|15|30|never` / `settings-trash-current`。

## 行为

### 列表与恢复

- 列表来自 `menghunote_storage::trashed_notes`；行显示标题、更新时间、父级路径/根目录。
- 「恢复」→ `TrashEvent::RestoreRequested` → 宿主 `restore_trashed_note`：
  `StructureWriter::restore_note(node_id)`（只确认当前已观察到的删除事件）→ commit → 刷新树。
- 恢复后回到原父级；选中恢复节点，但**不自动打开正文**；提示「已恢复」。
- 失败保留列表与行，`trash-error` 显示原因；同步进行中走 `write_structure` 同一冻结门禁。
- Esc / 点遮罩 / 关闭按钮关闭，焦点还给编辑器。

### 删除文件夹（递归软删，二次确认）

- 侧栏文件夹右键菜单 4 项：重命名 / 新建笔记 / 新建文件夹 / **删除**（最后一项红色）。
  第一次点「删除」只变成「确认删除文件夹」，再点一次才执行。
- 删除范围 = **整棵子树**（目录 + 全部后代）：侧栏一次性消失，不会出现"目录没了、
  子笔记散到根级"；后代笔记各写一条 grow-only 删除事件（同一个 `write_structure`
  闭包内循环，一次 `commit`，失败不会留下半套事件）。
- 恢复：`TrashRow` 带 `ancestors`（从父级向上、**连续处于删除态**的祖先链）。
  宿主 `restore_trashed_note` 在同一个 `write_structure` 里先 `restore_note` 这些祖先，
  再恢复目标 → 目录链自动回来、笔记回到原目录；走到第一个未删除的祖先就停，
  不会唤醒更上面的历史删除节点。
- 活动正文在子树内时：先 flush 历史版本 + `drain_and_close`，排空超时则中止删除
  （与删笔记同一条路径，不丢现场）。

### 彻底删除（二次确认）

- 行内「彻底删除」第一次点击只把按钮变成「确认彻底删除」；再点一次才发
  `TrashEvent::PurgeRequested`（避免误删）。
- 宿主先 `StructureWriter::doc().purge_node(node_id)` + commit（真正从
  `LoroTree` 移除节点），再 `menghunote_storage::purge_note_rows` 原子清理本地 SQL：
  正/反向 links、bases 依赖边、chunks、asset_refs、versions、note_tags/派生标签、
  frontmatter、index/projection/sync outbox、tree、notes、正文 loro_updates/loro_docs。
- 成功后列表原地刷新（面板不关闭），可继续删下一行；提示「已彻底删除」。
- 失败：结构或 SQL 任一步失败都显示 inline 错误并保留列表；有子节点的笔记拒绝清理。

### 保留期限（默认 7 天）

- 设置页「回收站」可配置 **7 天 / 15 天 / 30 天 / 永不删除**；默认 7 天。
- 策略存本机 `trash.json`（`MENGHUNOTE_TRASH_SETTINGS_PATH` 可覆盖），不写正文、不同步。
- 打开回收站或应用启动时，`purged_expired_trash` 调同一套彻底删除路径，清理
  `updated_at` 超过期限的行；「永不删除」不自动清理。
- 修改策略后不会立刻扫描整库；下一次打开回收站/重启生效。

## 语义边界

- 这是**本地清理 + 结构节点删除**：结构删除会随同步传播，但其它设备/历史 snapshot
  是否保留旧正文取决于同步/GC 策略，不能承诺“安全擦除”；
- `assets` 数据不在这里物理删除；本机未引用资产清理走独立入口（2026-11-27 本机 MVP，见
  [`asset-gc-local.md`](asset-gc-local.md)），跨设备/relay 回收仍后置；
- 其它笔记指向被删笔记的 `links.to_note_id` / `bases_dependency_edge.to_note_id`
  置 NULL，不级联删别人的正文；
- 结构提交与 SQL 清理是两笔事务：结构成功后 SQL 失败会保留错误提示，节点已不可见，
  可通过再次彻底删除/对账修复，但不会静默假装成功。
- **目录不单独进回收站**：删除文件夹后只有后代笔记出现在列表里（目录本身没有
  `notes` 行、也没有目录级「彻底删除」）。空目录删除后不可恢复（已知限制）；
  非空目录可通过恢复任意一篇子笔记把目录链带回来。
- 恢复子笔记只补「连续的已删祖先」：如果祖先链中间有未删除节点就停在那里，
  不改变更上面的结构（避免恢复把笔记"搬"到别处）。

## 覆盖层右键

回收站、设置（AppRoot / AppShell）、模板/日记选择器、历史、搜索、图谱、图片放大、
外链确认等模态覆盖层都在根上加了 `occlude()` + **右键 stop_propagation**：
右键不会穿透到底层笔记；设置/回收站点遮罩的关闭仍只由左键触发。

## 测试

`crates/app/tests/headless_trash.rs` **10 条**：原 5 条（删除→恢复→正文一致、根级/文件夹、
空态、失败保留行、关闭与焦点）+ 二次确认彻底删除 + 覆盖层右键不穿透 + 超期自动清理 +
**删除文件夹（整棵子树消失、笔记进回收站、恢复补回祖先目录）** + 空目录删除不进回收站；
`trash_settings` 单测 2 条（默认/往返/过期计算）。
