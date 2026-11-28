# 重命名输入：IME 光标 / 失焦即保存 / 同文件夹重名拒绝

> 2026-11-24。真机反馈（截图：`任务gen'z.base` + 候选窗）：
>
> 1. 带后缀的名字用输入法改，光标位置不对；
> 2. `.base` 文档改标题后点表格区域不保存，必须切换笔记；
> 3. 同文件夹下应拒绝相同名字的笔记。

## 1. IME caret / 候选窗必须跟着 preedit 走

**症状**：标题是 `任务.base`，光标点进「任务」之后（后缀之前）用拼音输入 `gen'z`：

- caret 画在整个名字末尾（`.base` 之后），而不是 preedit 之后；
- 候选窗贴在输入框最左边（`element_bounds` 原点），而不是组合位置。

**根因**（`crates/app/src/sidebar_rename.rs`）：

- `paint` 组合态固定 `caret_byte = display.len()`，默认"组合发生在末尾"；
- `EntityInputHandler::bounds_for_range` 直接返回整个 `element_bounds`，平台
  （Windows `ImmSetCandidateWindow` / `ImmSetCompositionWindow`）只能把候选窗放到输入框左上角；
- 平台给的组合串内部光标（`new_selected_range` / `GCS_CURSORPOS`）被丢弃。

**修复**：

- `MarkedText` 记录 `cursor_utf16`（相对 preedit 的 UTF-16 偏移）；
  `RenameState::caret_display_byte()` = 组合起点 + preedit 内部光标，绘制用**显示串坐标**；
- `bounds_for_range` 用与 `paint` 相同的 shaping 把 UTF-16 偏移换算成 caret 矩形
  （`RenameLayout` 增加 `top_pad` / `line_height`），不再返回整框；
- `replace_and_mark_text_in_range` / `replace_text_in_range` / `unmark_text` 调
  `window.invalidate_character_coordinates()`，组合更新时重设 IME 位置；
- 组合中（有 preedit）**不**发失焦提交：半截拼音不能当标题写库。

## 2. 点输入框外面 = 失焦即保存（`RenameEvent::Blur`）

**症状**：`.base` 文档改标题后点表格/侧栏空白/状态栏都不提交，只有切换笔记（行点击里
显式 `commit_title_edit`）才成功。

**根因**：标题提交只挂在少数"点外部"处理器上；`.base` 表格等区域点下去不会把焦点
移给任何控件，`on_focus_out` 永远不触发。

**修复**：`RenameElement::paint` 每帧注册一个**窗口级捕获阶段**的 `MouseDownEvent` 监听：

- 输入框持有焦点、且按下点**不在** `last_layout.bounds` 内 → 发 `RenameEvent::Blur`；
- 宿主（`AppShell`）把 `Blur` 当"确认提交"：标题走 `commit_title_edit`，侧栏行内
  重命名走 `commit_editing_from_outside`；
- `Esc` 仍然只走 `RenameEvent::Cancel`（不保存）；组合中不发出（见 §1）。

捕获阶段先于目标处理器，所以"点 base 表格 / 点另一行 / 点设置"都会先保存再执行点击动作。
其它宿主（属性输入、表格单元格、设置字段、base 筛选器）显式忽略 `Blur`：它们的
"失焦即保存"由各自既有路径负责，不能让候选下拉的点击抢跑提交。

## 3. 同一文件夹下笔记标题唯一

**口径**（`AppShell::same_folder_note_title` + `normalize_title`）：

- 只比**笔记**（`.base` / `.excalidraw` 也是笔记）；目录与笔记同名仍允许；
- 同一 `parent_id` 下比较；不同文件夹同名合法（wiki 解析本来就有歧义消解）；
- `trim` + Unicode 小写（Windows 文件系统与 wiki 链接解析都不区分大小写，
  同目录 `Note` / `note` 会让 `[[note]]` 直接歧义）；不做 NFC/NFD 归一（不引依赖）。

**入口**：

- 标题 / 侧栏重命名：重名 → `notice` 提示并**保持编辑态**（不写结构），用户改名字或 `Esc`；
- 拖放移动：目标文件夹已有同名笔记 → 拒绝并提示，节点留在原位、不写结构；
- 新建（`unique_title` / `unique_base_title` / `unique_root_title` / `unique_drawing_title`）
  的去重也统一到同一口径（大小写不敏感），避免创建侧再制造大小写变体。

历史数据 / 同步合并可能已经存在同文件夹重名：本规则只阻止**新增**，不回改旧数据。

## 4. 测试

- `crates/app/src/sidebar_rename.rs` 单测：
  `composition_in_the_middle_of_a_suffixed_name_keeps_caret_after_preedit`；
- `crates/app/src/shell.rs` 单测：`title_comparison_ignores_case_and_surrounding_whitespace`；
- `crates/app/tests/headless_note_title.rs`：
  - `ime_composition_in_the_middle_of_a_suffixed_title_follows_the_preedit`
    （caret x = preedit 之后；候选窗 x = 组合起点且不在输入框最左）；
  - `clicking_outside_the_title_commits_a_base_rename_until_switching_notes`
    （点 base 工具条即落库；`Esc` 不保存）；
  - `renaming_a_note_to_an_existing_sibling_title_is_rejected`；
- `crates/app/tests/headless_sidebar_interactions.rs`：
  - `renaming_sidebar_row_to_an_existing_sibling_title_is_rejected`；
  - `moving_note_into_a_folder_with_the_same_title_is_rejected`。

## 5. 已知限制

- 真实 IME 候选窗位置/DPI 仍需 Windows 真机验（headless 只能证明几何换算）；
- 窗口失活（Alt+Tab）不触发提交（GPUI 不改变元素焦点）；
- 不做 Unicode 归一（NFC/NFD 组合字符按不同名字处理）；
- 同步合并/旧数据可能已有重名，本规则只拦新增。
