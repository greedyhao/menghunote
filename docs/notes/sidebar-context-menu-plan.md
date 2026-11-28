# 侧栏右键菜单：底部遮挡 + 文件夹删除（修改计划）

> 2026-11-27 计划稿 → **当日已实现并验收**（T1–T4 落地；Linux headless 全绿，用户确认侧栏测试正常）。
> 范围：**只改 `crates/app`**（`shell.rs` / `trash.rs`），外加测试与 `docs/notes/trash.md`。
> **`crates/storage` / schema / sync wire / CRDT 数据形态全部不动**（理由见 §3）。
> 实施记录与和计划的偏差见 §8。原行号是计划时的快照，以函数名为准。

## 0. 结论先行

1. **菜单被「设置」按钮遮挡**：绘制层级的顺序问题——`AppRoot` 的底部动作行
   （`app-root-bottom-actions`）画在 `AppShell` 之后，而侧栏右键菜单是 `AppShell` 根层的
   最后一个子元素。菜单的夹取只看整窗尺寸，没有把"宿主底部动作行"当成禁区。
   **修法（低风险，纯布局）**：给 `clamp_menu_position` 增加 `bottom_inset`，取
   `host_bottom_overlay_top`（生产 = 62px）；菜单下沿永远停在动作行上方。不动 AppRoot 布局、
   不动 AppShell/AppRoot 契约、不改 hit-test 规则。
2. **文件夹菜单没有删除**：不是"漏画一个按钮"，而是**删除语义还没定义**：
   现在 `perform_delete` 只处理单个节点；`delete_note` 写的是 grow-only 删除事件；
   `list_tree` 对"父节点被删"的子树按根级展示；回收站只查 `notes` 表（目录没有行）。
   直接照抄笔记的删除会产生"目录消失、内容散到根目录、目录不可恢复"的坏结果。
   **推荐语义**：右键「删除」= **递归软删除整棵子树**（目录 + 后代全部写删除事件），
   笔记进回收站；**恢复笔记时自动恢复被删的祖先目录链**，内容回到原目录。
   菜单 4 项（重命名 / 新建笔记 / 新建文件夹 / 删除），两步确认。

两件事都只是 UI/语义层的活：遮挡是纯布局修复；目录删除在"递归软删除"这个语义定下来后，
**不需要改 `crates/storage`**（理由见 §3）。唯一需要产品点头的是语义本身——
本计划按行业惯例（Obsidian/文件管理器）推荐递归，备选"只删目录、内容上提"在 §2.5 记录。

---

## 1. 问题 1：右键菜单被底部动作行遮挡

### 1.1 证据（代码路径）

- 菜单是 `AppShell` 根层的绝对定位浮层：
  `crates/app/src/shell.rs:7067` `render_menu`，`clamp_menu_position(...)` 只在窗口内夹取
  （`shell.rs:12538`），调用点三处：
  - `shell.rs:3579`（`open_row_menu`，只为打日志算 origin）；
  - `shell.rs:7074`（`render_menu`，真正决定面板位置）；
  - `shell.rs:7143`（遮罩点击的几何命中，必须与渲染同源）。
- `AppShell` 根视图里 `popup` 是**最后一个** child（`shell.rs:12255` 取出、`12332` 挂上），
  所以它能盖住 `content` / `status_bar`。
- 但生产 Main 里，`AppRoot` 在 `shell_body` **之后**又画了绝对定位的底部动作行：
  - 定义：`crates/app/src/onboarding/app_root.rs:5889`（`app-root-bottom-actions`）；
  - 挂载：`app_root.rs:5966` `main = main.child(bottom_actions);`（在 `shell_body` 之后）；
  - 位置：`left = 8 + RIBBON_WIDTH(44)`、`bottom = SETTINGS_ENTRY_BOTTOM(30)`、
    行高 `BOTTOM_ACTIONS_ROW_HEIGHT(32)` → **顶边距窗口底 62px**
    （常量见 `app_root.rs:6705`–`6711`）。
- GPUI 里"后画的在上"，命中测试也优先命中上层元素。于是：
  - 菜单下沿只要越过 `H-62`，视觉上被按钮压住；
  - 同一区域的点击会落到切换器/设置按钮，菜单项的"删除"点不到（本截图里的"删除"正好在带内）。
- 侧栏内容本身**不会**落在动作行下面：`AppShell` 已经接收宿主 inset 并给侧栏留白
  （`shell.rs:6802`–`6820`，`host_bottom_overlay_top - STATUS_BAR_HEIGHT` → `pb(38px)`，
  `app_root.rs:1710` 设置 62）。**只有菜单没有消费这个 inset。**

### 1.2 修法 A（推荐）：底部安全区夹取

把"窗口底部不可用高度"作为参数传进纯函数：

```rust
fn clamp_menu_position(
    position: Point<Pixels>,
    viewport: Size<Pixels>,
    menu: Size<Pixels>,
    bottom_inset: f32,          // 新增：宿主底部动作行高度（无宿主 = 0）
) -> Point<Pixels> {
    const MARGIN: f32 = 4.0;
    let max_x = (viewport.width.as_f32() - menu.width.as_f32() - MARGIN).max(0.0);
    let max_y = (viewport.height.as_f32() - bottom_inset - menu.height.as_f32() - MARGIN).max(0.0);
    // y 夹取到 [0, max_y]；x 不变
}
```

- inset 来源：`self.host_bottom_overlay_top`（生产 = 62；直接构造 `AppShell` = 0）。
  当前字段/setter 被 `#[cfg(feature = "sync-ui")]` 门禁
  （`shell.rs:968`、`shell.rs:6270`），但这只是一个布局数值、与同步无关；
  建议**去掉该字段的 cfg**（AppRoot 仍只在 `sync-ui` 下编译），三个调用点就能统一取
  `self.host_bottom_overlay_top`，拼测也不用 `cfg` 包一层。`render_sidebar` 里的
  `#[cfg]` 分支（`shell.rs:6804`–`6808`）一并删掉。
  若不想动 cfg，替代做法是加一个 `fn host_bottom_inset(&self) -> f32` 内部辅助
  （`sync-ui` 取字段、其它构建返回 0），效果相同，改动面更小。
- 三个调用点全部传同一个 inset；`menu_hit` 不收 inset（它拿的是已经夹好的 origin），
  所以"渲染位置"与"命中位置"继续天然一致。
- 语义：点击点靠下时菜单**整体上移**（不翻转），下沿始终 ≤ `H - inset - 4`。
  菜单会盖住被点的那一行——这是贴边菜单的常规表现，可接受；若想要"翻到点击点上方"，
  可再加一条 `if y + menu.height > max_bottom { y = position.y - menu.height }` 的分支，
  属于可选打磨，不是修遮挡的必要条件。

**为什么不选其它方案**

| 方案 | 代价 / 问题 |
| --- | --- |
| 把菜单搬到 `AppRoot` 层、画在动作行之后 | 菜单状态/listener 都在 `AppShell`；宿主需要 `observe` 子实体才能重绘，跨层耦合，测试全部要改 |
| 把底部动作行搬进 `AppShell` 布局（宿主 footer 槽） | 方向正确（能一并解决其它浮层被压的问题），但要新建 entity/事件、改 AppRoot 布局与一批 selector 测试，**不适合和问题 2 一起做**；留作后续结构项 |
| 菜单打开时把动作行隐藏/置灰 | 需要宿主知道菜单状态（同样要新 API），且有闪烁；只是把遮挡换成"按钮消失" |
| 只改 `render_menu` 不改命中 | 视觉修好、点击仍打到按钮上（几何命中用的是旧 origin），必现 bug |

> 同一根因的其它浮层（图谱/回收站卡片下沿、`AppShell` 自己设置页的底边）在**很矮的窗口**
> 也可能压到动作行，但不在本次范围；真机遇到再评估"footer 进 shell"的结构方案。

**顺带（可选，同一区域的小 bug）**：菜单打开时点底部动作行（设置/切换器）能正常打开宿主
覆盖层，但**侧栏右键菜单不会关**——设置页关闭后菜单又冒出来（它只在 Esc/点遮罩/窗口失活
时关）。建议给 `AppShell` 加一个不依赖 `&mut Window` 的
`pub fn dismiss_context_menu(&mut self, cx)`（清 `menu` + `menu_delete_armed` + `notify`），
在 `AppRoot::open_settings` / `toggle_vault_menu` / `open_vault_manager` 入口各调一次。
改动很小，可以并进 T1。

### 1.3 验收（问题 1）

- 单测：`clamp_menu_position(..., inset=62)` 在 `H=400`、菜单高 114/140 时，下沿 ≤ `H-62-4`；
  inset=0 时行为与现在逐值一致（保留既有 `menu_position_is_clamped_into_the_window` 断言，
  只加参数）。放在 `shell.rs` 的 `mod tests`。
- headless：`AppRoot` Main（`crates/app/tests/headless_vault_switch.rs` 已有本地库 Main 夹具）
  - 预置约 6 篇根笔记（避免依赖滚动）、`cx.simulate_resize(...)` 把窗口压矮，
    使"最后一行 + 菜单高度"按现有夹取逻辑必然越过动作行顶边（具体尺寸按当日布局算，
    不在计划里锁死数值）；
  - 右键**最后一行** → 断言 `context-menu` 下沿 ≤ `app-root-bottom-actions.origin.y`；
    未修时该断言必然失败（可作为修复前的红测）；
  - 再点 `menu-item-2` 两次（删除确认）→ 菜单项点击仍然生效（证明命中与渲染同源）。
- 真机（Windows，100% / 125% DPI）：窗口拉到最矮、右键最底部一行 / 文件夹行，
  四项都可见可点；点菜单外面/`Esc` 正常关闭。

---

## 2. 问题 2：文件夹右键菜单没有删除

### 2.1 现状与坑（必须先看）

- 菜单项是纯函数：`menu_items(is_folder)` 目录 = 重命名 / 新建笔记 / 新建文件夹
  （`shell.rs:12367`–`12379`）；渲染在 `shell.rs:7205`–`7218`（目录）与 `7219`–`7238`（笔记）。
  菜单高度 `menu_height = 24 + n*26 + 12`（`shell.rs:12408`），目录从 114 → **140**。
- 删除入口只有一个：`perform_delete`（`shell.rs:4432`），流程是
  关画布 → 若活动正文就是该节点则 flush + `drain_and_close`（超时中止）→
  `write_structure("删除笔记", writer.doc().delete_note(node_id, now))` → 刷树。
- 存储语义（ADR 0001 §3.3）：
  - `StructureDoc::delete_note`（`crates/storage/src/structure.rs:359`）只给**那个节点**
    的 meta 追加 grow-only 删除事件，**不动树、不动子节点**；
  - 目录节点没有 `notes` 行（`projector.rs` 只对 `note_id` 存在的节点写 `notes`）；
  - 侧栏读 `tree.deleted = 0` 的行；"父节点被删除或缺失时，其子树按根级处理"
    （`crates/storage/src/tree_view.rs:18`–`19`、`flatten_preorder` 的 `known` 判定）。
- 回收站只列 `trashed_notes`（`notes` 表，`projector.rs:194`），
  `trash::load_rows`（`crates/app/src/trash.rs:530`）没有目录行；
- `purge_note_rows`（`crates/storage/src/purge.rs:25`）对目录直接 `UnknownNode`，
  对"有子节点"的节点也拒绝（`purge.rs:65`–`70`）；
  `LoroTree::delete` 的语义是"被删节点的子节点不再出现在 state"（loro 1.17 文档），
  所以**目录行的"彻底删除"绝对不能直接套 `purge_node`**——会把整棵子树从结构里抹掉。

**如果只给目录加一个 `delete_note` 菜单项**，用户会看到：
目录消失 → 子笔记被当成根级散开 → 回收站里没有目录，也不会有"删除目录"的记录。
不满足"删除"的直觉，也几乎不可回退。

### 2.2 推荐语义：递归软删除 + 恢复时补祖先目录

**删除**

1. 侧栏树是"先序 DFS + `depth`"的平坦列表（`tree_view.rs` 的父子连续区间性质）。
   取子树 = 从目录行开始，连续收集 `depth > folder.depth` 的行，加上目录自身。
2. 若活动正文在该子树内（不只是目录本身）：先 `flush_active_history` + `drain_and_close`
   （沿用现有超时中止语义，没排空就不动数据）；随后 `push_active_document`。
3. 在一次 `write_structure("删除文件夹", ...)` 的闭包里，对子树每个节点调用
   `writer.doc().delete_note(node_id, now)`：闭包一旦返回 `Err`，`writer.commit` 就不会执行，
   不会留下半套事件；持久化边界只有 `StructureWriter::commit` 一处（理由见 §3）。
4. `refresh_tree`；清 `selected_node_id` / 子树内 `collapsed`；
   notice：`已删除文件夹「X」（N 篇笔记已移入回收站）`（N=0 时只报目录）。
5. 两步确认沿用 `menu_delete_armed`：第一次点把标签变「确认删除文件夹」，再点才执行。

**回收站**

- 笔记行不变：标题 / 时间 / 父级路径。父级路径已经能显示已删目录名
  （`load_tree_index` 查的是全量 `tree`，含 deleted 行，`trash.rs:542`）。
- 目录本身**暂不进回收站**（见 §2.4 限制与后续）。

**恢复**

- `TrashRow` 增加 `ancestors: Vec<String>`（沿 `parent_id` 上溯收集链上所有 `deleted`
  的祖先，根 → 父顺序）。
  `load_tree_index` 的 SQL 补 `deleted` 列；`row_from_note` 上溯时带深度上限/环保护
  （与 `flatten_preorder` 同口径）。
- `TrashEvent::RestoreRequested` 带上 `ancestors`；宿主的 `restore_trashed_note` 在
  **同一个** `write_structure` 闭包里先对每个"仍 deleted 的祖先"调用 `restore_note`，
  再恢复目标；一次 `writer.commit` → 目录链回来、笔记回到原目录。
- 语义边界：`restore_note` 对每个节点"确认当前已观察到的全部删除事件"（既有语义不变）。
  因此恢复某篇笔记可能连带恢复更早被单独删除的祖先目录（同名并列是允许的，
  标题本来就不唯一）。这条写进 `docs/notes/trash.md`。

### 2.3 菜单与文案

- 目录：`Rename / NewNote / NewFolder / Delete`（4 项，红色项在最后）；
  笔记维持 `Rename / History / Delete`（3 项）。
- 高度与命中随项数走：`menu_height(true) = 24 + 4*26 + 12 = 140`；
  `menu_hit` 第 4 槽 = `Delete`；单测同步改。
- 标签：目录未确认「删除」、确认态「确认删除文件夹」（7 个汉字 ≈ 84px，
  `MENU_WIDTH=148 - px_2*2 = 132` 放得下）；笔记仍是「确认删除」。
- `MenuAction::Delete` 分支需要区分 `entry.is_folder()`；`perform_delete` 拆成
  `perform_delete_note` / `perform_delete_folder`（共享"关画布 + 关活动正文 + 写结构"骨架），
  避免一个函数里两套分支互相污染。
- 顺便修掉 `shell.rs:3685` 附近的过期注释（"结构删除没有撤销，以后做回收站"
  ——回收站 2026-11-23 已落地，应改指回收站恢复路径）。

### 2.4 本版限制（写进文档，不假装没有）

1. **空目录删了不可恢复**（目录本身不进回收站）；只有"里面至少有一篇笔记"时，
   恢复那篇笔记会连带把目录链带回来。
2. 回收站不显示目录行 → 也没有目录级的「彻底删除」；
   软删的目录节点会作为墓碑留在结构里（不影响侧栏/同步，purge 策略后续再定）。
3. 目录删除**没有 undo**（正文 undo 管不到结构），依赖回收站；与笔记删除一致。
4. 同名目录并列、恢复把更早删除的祖先一起唤醒——记录为已知行为。

### 2.5 备选语义（若产品更想要"只删目录"）

只给目录写一个删除事件、不改子节点：内容会被 `list_tree` 提成根级。
实现最小（不给 storage 加 API），但"删除文件夹却把内容丢到根目录"反直觉，
且目录不可恢复。**不推荐**；除非明确想要"解散文件夹"这个动作，
那就应该把菜单文案改成「解散文件夹（内容移到上层）」而不是「删除」。

若要做"回收站显示目录行 / 目录级彻底删除"（完整版），需要：
`trashed_nodes` 查询（`tree` 表 `deleted=1 AND note_id IS NULL`）+ 目录行渲染 +
子树恢复（循环 `restore_note`）+ 子树彻底删除（**自底向上**逐个 `purge_node` +
`purge_note_rows`，并处理正/反向链接）——复杂度明显更高，建议单独立项。

---

## 3. 为什么**不需要**改 `crates/storage`

一开始考虑过加 `delete_nodes` / `restore_nodes` 批量 API（一次 Loro commit），
复核存储实现后确认**没必要**，本计划**不改 storage**：

- `StructureDoc::delete_note` / `restore_note` 只改内存里的 Loro meta，内部那句
  `self.doc.commit()` 是 Loro 的本地提交，**不写 SQLite、也不写 sync outbox**
  （`StructureDoc` 甚至不持有 `Vault`）；
- 真正的持久化边界是 `StructureWriter::commit`（`structure_store.rs:105`）：
  它用 `vv()` 判断有没有新 op，`pending_update(&base)` 合成**一个** update，
  在同一个 A 事务里落库并只做**一次**整树 SQL 投影；`write_structure` 保证它只在闭包
  成功返回后调用；
- 所以"在闭包里循环删 N 个节点"= N 次内存 Loro commit + **1 个** update + **1 次**投影，
  与"批量 API 里循环"完全等价；闭包中途返回 `Err` 时 `writer.commit` 不执行，
  内存 doc 丢弃，不会留下半套事件——**原子性已经成立**；
- 代价只有 N 次 `node_meta`/`next_seq`（都是 O(1) 内存查询），对几百个节点量级可忽略。
  真出现大目录性能问题（真机度量），再补批量 API 也不迟；那时是一次纯优化，
  不改任何语义。

同理，恢复祖先链也在**同一个** `write_structure` 里循环 `restore_note`。

**结论**：问题 2 的改动面只有 `crates/app`（`shell.rs` + `trash.rs`），
存储层、schema、sync wire 全部不动。这是本计划刻意压小的风险面。

## 4. 任务拆分（建议顺序；写作用域不相交）

| # | 任务 | 写作用域 | 依赖 |
| --- | --- | --- | --- |
| T1 | **遮挡修复**：`clamp_menu_position` 加 `bottom_inset`；去掉 `host_bottom_overlay_top` 的 `sync-ui` cfg；3 个调用点；可选 `dismiss_context_menu` + AppRoot 三入口调用；单测 + `headless_vault_switch` 集成测试 | `crates/app/src/shell.rs`、`crates/app/tests/headless_vault_switch.rs`、`crates/app/src/onboarding/app_root.rs`（仅可选关闭菜单那几句） | 无 |
| T2 | **目录删除 UI**：`menu_items` 4 项、渲染、`menu_height`、`MenuAction::Delete` 分派、`perform_delete_folder`、子树收集、notice、注释 | `crates/app/src/shell.rs` | 无（可与 T1 并行，但同一文件需协调） |
| T3 | **回收站祖先恢复**：`TrashRow.ancestors`、`load_tree_index` 补 `deleted`、`RestoreRequested` 携带、`restore_trashed_note` 循环恢复祖先 | `crates/app/src/trash.rs`、`crates/app/src/shell.rs` | T2（测试上需要先能删目录） |
| T4 | **测试与文档**：`headless_ui` 目录菜单 4 项、`headless_trash` 删目录→回收站→恢复回原目录、`docs/notes/trash.md` 语义边界、本计划状态改成"已实现" | `crates/app/tests/*`、`docs/notes/*` | T1/T2/T3 |

T1、T2 可以并行但要**协调 `shell.rs`**（不同函数区，冲突概率低）；T3 紧跟 T2。
建议 T1 单独一个提交（纯布局修复 + 测试），T2、T3 分别提交，避免"窗口问题"和
"删除语义"混在一个 diff（AGENTS §3：一次提交只做一件事）。

## 5. 验收清单（DoD）

- `cargo fmt --all` 干净。
- `cargo clippy --all-targets -- -D warnings` 通过。
- `cargo test -p menghunote-app --test headless_ui`；
  `cargo test -p menghunote-app --test headless_trash`；
  `cargo test -p menghunote-app --test headless_vault_switch`；
  `cargo test -p menghunote-app`（默认 sync-ui）与
  `cargo test -p menghunote-app --no-default-features`（无宿主 inset 路径）。
- 既有回归不被误伤：
  - `menu_items_depend_on_the_row_kind` / `menu_hit_maps_clicks_to_items` /
    `menu_position_is_clamped_into_the_window`（加参数后仍逐值成立）；
  - `headless_trash::root_and_folder_notes_are_listed_and_folder_parent_is_kept`
    （删笔记、不删目录的路径语义不变）；
  - `headless_ui::context_menu_new_note_item_creates_note`（目录菜单变 4 项，断言同步更新）。
- Windows 真机（UI 类改动必须真机验，AGENTS §3）：
  - 窗口拉矮，右键最底部一行 / 文件夹行：四项全部可见、可点，不被切换器/设置按钮压住；
  - 文件夹（含 1 篇笔记）右键 →「删除」→「确认删除文件夹」→ 侧栏目录与内容消失、
    回收站出现该笔记（父级路径显示原目录名）；
  - 回收站恢复该笔记 → 目录链自动回来、笔记回到原目录；
  - 同步在途时删目录 → 提示"同步进行中，稍后再改结构"，数据不变；
  - `600×400` 小窗口下菜单仍在动作行上方。
- 未通过真机前用 `wip:` 提交（AGENTS §3），验收通过后再补正式提交。

## 6. 回滚方式

- T1（遮挡）：独立提交，`git revert` 即回到"菜单可被按钮压住"的旧行为，不涉及数据。
- T2/T3（目录删除）：删除是 grow-only 事件 + 投影，**revert 代码不会丢数据**——
  已删节点仍在结构里（`deleted=1`），回滚后侧栏仍隐藏它们，可在回收站恢复笔记；
  回滚只是把"删除文件夹"入口去掉，不会自动把已删内容变回可见。
- 若上线后发现语义问题（例如用户把"删除"理解成"解散"）：先关入口（T2 的菜单项），
  数据不动；再按 §2.5 调整语义，不需要迁移。

## 7. 明确不做（本次）

- 不做结构删除的 undo（正文 undo 之外另立项）。
- 不做回收站的目录行 / 目录级彻底删除（§2.5 的完整版）。
- 不改 AppRoot 底部动作行的位置与 AppShell/AppRoot 的分层（§1.2 的长期方案）。
- 不改 `crates/storage`（`delete_note` / `restore_note` 的语义、事件格式都不动），
  不改 schema、sync wire。
- 不动正文编辑、搜索索引、同步协议。

## 8. 实施记录（2026-11-27）

**T1 遮挡修复（`shell.rs`）**

- `clamp_menu_position` 增加 `bottom_inset` 参数；`open_row_menu` / `render_menu` /
  遮罩几何命中三处传 `host_bottom_overlay_top`（生产 Main = 62px）。
- `host_bottom_overlay_top` 去掉 `sync-ui` cfg（纯布局数值），`render_sidebar` 的
  cfg 分支随之删除；直接构造 `AppShell` 仍是 0（旧行为逐值一致）。
- 新增 `AppShell::dismiss_context_menu(cx)`（不要求 `&mut Window`、不抢焦点）；
  `AppRoot::open_settings` / `open_vault_menu` / `open_vault_manager` 入口调用，
  修掉"设置关掉后侧栏菜单又冒出来"。
- 测试：`shell::tests::menu_position_stays_above_the_host_bottom_overlay`（单测）；
  `headless_vault_switch::sidebar_context_menu_stays_above_bottom_actions`
  （`AppRoot` Main + 6 篇笔记 + 420×300，断言菜单/菜单项下沿 ≤ 动作行顶边，
  并连点两次「删除」证明命中没有被按钮抢走）。**已反证**：把 inset 改成 0 重跑，
  该测试按预期失败（menu 下沿 292 > 动作行 238.5）。

**T2 目录删除（`shell.rs`）**

- `menu_items(true)` → 重命名 / 新建笔记 / 新建文件夹 / 删除（4 项，`menu_height=140`）；
  确认态标签「确认删除文件夹」，笔记仍是「确认删除」。
- `perform_delete` 拆成 `prepare_active_for_delete`（关画布 + 子树内活动正文排空）+
  `perform_delete_note` + `perform_delete_folder`；`subtree_entries` 用前序 DFS 的
  `depth` 连续区间取整棵子树。
- 删除时在一个 `write_structure("删除文件夹", …)` 闭包里逐个 `delete_note`，
  一次 `commit`；notice 报"已删除文件夹「X」（N 篇笔记已移入回收站）"。
- 单元测试同步更新（4 项/高度/命中第 4 槽）。

**T3 恢复祖先（`trash.rs` + `shell.rs`）**

- `TrashRow.ancestors` + `TreePathRow.deleted`；`load_tree_index` 的 SQL 补 `deleted`；
  `deleted_ancestors` 沿 `parent_id` 上溯，**只收连续删除的祖先**（遇到未删除祖先即停）。
- `TrashEvent::RestoreRequested` 携带 `ancestors`；`restore_trashed_note` 在同一个
  `write_structure` 里先恢复祖先链、再恢复目标（失败不 `commit`，不会半套）。
- 单元测试 `deleted_ancestors_are_collected_root_to_parent`（含"中间有活节点就停"）。

**T4 测试与文档**

- `headless_trash` 新增 2 条：`deleting_a_folder_moves_its_notes_to_trash_and_restoring_reattaches_them`
  （整棵子树消失 → 回收站只有笔记且父级路径正确 → 恢复后目录链回来、笔记回到原目录）
  与 `deleting_an_empty_folder_is_not_listed_in_trash`（锁住"空目录不可恢复"的已知限制）。
- `headless_ui` 目录菜单断言从 3 项改成 4 项；`docs/notes/trash.md` 补语义与限制。
- 验证：`cargo fmt --all` 干净；`cargo clippy -p menghunote-app --all-targets -- -D warnings`
  通过；`cargo test -p menghunote-app`（默认）与 `--no-default-features` 均退出 0；
  `headless_trash` 10/10、`headless_ui` 9/9。

**与原计划的偏差**

1. 没有新增 storage 批量 API（§3 已论证不需要）：循环 `delete_note` / `restore_note`
   在同一个 `write_structure` 闭包里，持久化仍只有一次 `writer.commit`。
2. `deleted_ancestors` 比"收集链上所有已删祖先"更保守：遇到第一个未删除祖先就停，
   避免恢复把笔记连到别的（历史隐藏）分支下。
3. 仍**未做**：目录行进回收站 / 目录级彻底删除（§7）、结构删除 undo、Windows 真机验收。

## 9. 验收记录（2026-11-27）

- 用户确认侧栏测试正常；按用户要求，本轮不以 Windows 真机作为该侧栏切片的门禁。
- `headless_sidebar_interactions` **13/13**、`headless_sidebar_multiselect` **10/10**、
  `headless_trash` / `headless_ui` 相关用例全绿；fmt/clippy 干净。
- 该 `wip:` 改动已在 2026-11-28 历史整理中并入 第 23 组 `88a74ea`；原始提交完整保留在 `backup/main-20261128`，本记录作为验收事实。
- 明确仍在的范围外：目录行进回收站 / 目录级彻底删除、结构删除 undo、Windows 像素/DPI 观感。
