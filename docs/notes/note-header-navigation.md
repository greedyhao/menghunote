# 笔记顶部标题 / 路径 / 前进后退

> 2026-11-19。参考 Obsidian：笔记主体顶部显示「路径面包屑 + 前进/后退 + 可编辑大标题」，
> 标题修改直接重命名文件（侧栏同步），鼠标侧键也能前进/后退。

## 1. 布局

```
┌──────────────────────────────────────────────┐
│ ← →  00_Inbox / 访问网站用根证书              │ 28px 路径行
│ 访问网站用根证书                              │ 48px 大标题
├──────────────────────────────────────────────┤
│ 正文（EditorView）                            │
└──────────────────────────────────────────────┘
```

- 顶部是**固定 header**（不随正文滚动）；正文仍由 `EditorView` 自己滚动。
- 路径由 `active_note_path()` 沿 `TreeEntry.parent_id` 向上走，根在前、` / ` 分隔；
  目录/笔记都显示标题。
- 大标题是 `RenameInput::new_note_title`（标题语义：全选、空标题拒绝、Enter 提交、
  Esc 取消）；点击标题进入编辑，提交后走与侧栏 F2 相同的 `commit_rename_node`。
- **点输入框外面 = 失焦即保存**（`RenameEvent::Blur`，窗口级捕获阶段发出）：
  `.base` 表格 / 侧栏空白 / 状态栏这些"不聚焦任何控件"的区域点下去也会立即提交；
  `Esc` 仍然只取消、不保存。组合串存在时不提交（半截拼音不能写库）。
- **同文件夹下笔记标题唯一**：重名拒绝并保持编辑态（提示「同一文件夹里已有笔记…」），
  拖放移动也走同一口径；大小写/首尾空白不敏感。详见
  [`rename-ime-and-duplicate-names.md`](rename-ime-and-duplicate-names.md)。
- IME 组合发生在名字中间（`任务|.base`）时，caret 与候选窗跟着 preedit 走，
  不再画到整个名字末尾/输入框最左边。
- 标题/路径都从 `self.tree` 读，重命名后 `refresh_tree()` 自动同步侧栏与 header。

## 2. 历史

- `AppShell.history: Vec<HistoryEntry>` 只存稳定的 `node_id`（不存 index，树重排后仍能定位）；
- 每次 `open_entry` 成功打开新笔记时 `record_history`：
  - 当前游标后的 forward 分支丢弃；
  - 同一篇不重复入栈；
  - 上限 100 条，超出丢最旧；
- `navigate_history(-1/+1)` 找到目标 node_id → 在树里定位 → `open_entry_with_history(record=false)`；
  打开失败不移动游标；
- 入口：
  - header 的 `←` / `→`（`note-nav-back` / `note-nav-forward`）；
  - 鼠标侧键 `MouseButton::Navigate(Back/Forward)`：根视图 `on_mouse_down` 接收，
    整个窗口（含侧栏）都生效；
- 历史只存在内存，不跨重启；没有 tab 概念。
- **按钮禁用态**：`can_back = history_index > 0`、`can_forward = history_index + 1 < history.len()`；
  禁用时文字用 `theme::disabled_text()`（`text_disabled` 灰色），**不挂 hover / 点击回调**，
  点击被完全拒绝（不会换笔记）；可用态才 `cursor_pointer` + hover 底色。
  刚启动只有当前一篇 → 前后都禁用；后退过之后前进才可用，回到最新一篇又变灰。

## 3. 固定 selector（headless 断言用）

| selector | 含义 |
| --- | --- |
| `note-header` | 顶部 header 根 |
| `note-path` | 路径面包屑 |
| `note-title` | 大标题（显示态） |
| `note-title-edit` | 大标题输入框（编辑态） |
| `note-nav-back` | 后退按钮 |
| `note-nav-forward` | 前进按钮 |

## 4. 代码位置

| 层 | 文件 |
| --- | --- |
| header / 历史 | `crates/app/src/shell.rs`（`render_note_header`、`record_history`、`navigate_history`） |
| 大标题输入 | `crates/app/src/sidebar_rename.rs`（`new_note_title` / `large_title`） |
| 重命名核心 | `crates/app/src/shell.rs`（`commit_rename_node`，侧栏与标题共用） |

## 5. 测试

- `headless_excalidraw`：
  - `note_header_shows_path_and_renames_the_file`：header/path 存在，点标题改文件名；
  - `note_history_buttons_and_mouse_side_buttons`：按钮与鼠标侧键前进/后退。
  - `note_history_buttons_are_disabled_without_history`（2026-11-24 增）：启动时
    前后都点不动；历史开头/末尾再点也不换笔记；可用态仍正常前进/后退。
- `headless_note_title`（2026-11-24 增）：
  - `ime_composition_in_the_middle_of_a_suffixed_title_follows_the_preedit`：
    `任务|.base` 组合时 caret/候选窗贴组合位置；
  - `clicking_outside_the_title_commits_a_base_rename_until_switching_notes`：
    点 base 工具条即落库，`Esc` 不保存；
  - `renaming_a_note_to_an_existing_sibling_title_is_rejected`。

## 6. 已知限制

- header 固定，不随正文滚动；
- 路径面包屑只读，点击目录不跳转/不展开；
- 历史只存内存，重启清空；没有多标签页；
- 标题编辑不自动聚焦到正文（提交后需再点正文）；
- 窗口失活（Alt+Tab）不会触发"失焦即保存"（GPUI 不改变元素焦点）；
- 同文件夹重名只拦新增（重命名/移动/创建）；同步合并与旧数据里的重名不回改。
