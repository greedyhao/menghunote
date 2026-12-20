# 主界面设计参数参考（`crates/guide` SVG 用户手册生成器的取值依据）

> **性质**：只读调研产物，供后续实现者**照抄数值**，不描述"应该怎么设计"，只描述"代码现在画成什么样"。
> 所有数值来自仓库代码，每节标注 `文件:行号`。找不到就写「未找到」并说明搜了什么。
>
> 调研基线：`main` 分支（2026-12-06 附近），默认构建 = `sync-ui`（产品路径，`AppRoot` → `AppShell`）。
> 主界面 = `AppRoot` 的 `State::Main` 分支里的 `AppShell`。

---

## 0. 取色与单位约定（实现者必读）

### 0.1 颜色编码

`crates/app/src/theme.rs` 用 GPUI 的 `rgb()` / `rgba()`（定义在 `gpui-pre-0.3.15/src/color.rs:14-23`）：

| 构造 | 含义 | 换算 |
| --- | --- | --- |
| `rgb(0xRRGGBB)` | 不透明 | `Rgba { r: R/255, g: G/255, b: B/255, a: 1.0 }` |
| `rgba(0xRRGGBBAA)` | 带 alpha | `a = 0xAA / 255.0`（例：`0x1f` → 31/255 = **0.1216**） |

本文颜色统一写成 `#rrggbb` / `#rrggbbaa`（8 位时后两位就是 alpha 字节，和代码字面量同序）。

### 0.2 布局单位

- 全部是**逻辑像素**（`px()`），`scale=1` 时等于设备像素；scale 由窗口决定，本手册按 1 画。
- 代码里 `_1` / `_2` / `_3` 这类间距是 **rems**（`gpui-pre-macros-0.3.15/src/styles.rs:926-960`），窗口 `rem_size` 默认 **16px**（`gpui-pre-0.3.15/src/window.rs:2451`）：

| 写法 | 实际 px |
| --- | --- |
| `_0` | 0 |
| `_1` | 4 |
| `_1p5` | 6 |
| `_2` | 8 |
| `_2p5` | 10 |
| `_3` | 12 |
| `_4` | 16 |
| `gap_1` / `py_1` / `px_1` | 4 |
| `gap_2` / `px_2` / `py_2` / `p_2` | 8 |
| `px_3` / `p_3` | 12 |

- 圆角（`gpui-pre-macros-0.3.15/src/styles.rs:1230-1280`）：`rounded_sm` = **4**、`rounded_md` = **6**、`rounded_lg` = **8**、`rounded_xl` = 12、`rounded_full` = 9999。

### 0.3 默认文本行高（**容易被忽略但直接影响 SVG 行盒**）

GPUI 的 `TextStyle` 默认 `line_height = phi()`，即 `DefiniteLength::Fraction(1.618)`（`gpui-pre-0.3.15/src/style.rs:494`、`geometry.rs:3821`），渲染时 `round(font_size × 1.618)`（`style.rs:554`）。

**结论**：除**编辑器正文行**以外，界面里所有文本的行盒高度 = `1.618 × 字号`（GPUI 布局按未取整的 fraction 算，文本绘制时 `line_height_in_pixels` 才 round）。

| 字号 | 行盒高（1.618×） | round 后（绘制用） |
| --- | --- | --- |
| 10px | 16.18 | 16 |
| 11px | 17.80 | 18 |
| 12px | 19.42 | 19 |
| 13px | 21.03 | 21 |
| 14px | 22.65 | 23 |
| 15px | 24.27 | 24 |
| 20px | 32.36 | 32 |
| 28px | 45.30 | 45 |

编辑器正文/代码块行的行高来自自己的常量（22.0），标题行来自 `round(1.5 × 字号)`，见 §2.3。

### 0.4 参考画布

本文件按 **1280×800** 给绝对坐标（任务要求）。**注意代码默认窗口不是 1280×800**，见 §3.1；布局全部是"宽度驱动"的，换尺寸时按 §3.3 的公式重算即可。

---

## 1. 主题 token → 颜色

来源：`crates/app/src/theme.rs:513-617`（`light_theme()`）与 `:621-725`（`dark_theme()`）。
字段定义与语义注释：`crates/app/src/theme.rs:177-380`。默认模式是 `ThemeMode::System`（`theme.rs:74-76`），无窗口时解析为浅色。

### 1.1 主界面用到的 token（任务清单）

| token | light | dark | 用途（代码里的实际用途） |
| --- | --- | --- | --- |
| `window_bg` | `#ffffff` | `#0d1117` | 窗口根底色；编辑器表面、笔记头部背景、设置页 relay 输入框底 |
| `surface` | `#ffffff` | `#161b22` | 面板/**菜单**/输入框/表格/工具条表面（`theme::menu_bg()` 就是它） |
| `surface_muted` | `#f6f8fa` | `#0d1117` | 弱化表面；**主界面不用它**（只有 Bases 表格视图 `bases/view.rs` 用），侧栏/表头实际用的是 `sidebar_bg` |
| `text` | `#1f2328` | `#e6edf3` | 正文/普通文字（`theme::text_color()`） |
| `text_muted` | `#59636e` | `#8b949e` | 弱化文字（**主界面不用**，只在 `bases/view.rs` 用；主界面的"次要文字"一律用 `status_bar_text`） |
| `text_disabled` | `#8c959f` | `#6e7681` | 禁用按钮文字（`theme::disabled_text()`，如历史导航不可用） |
| `border` | `#d0d7de` | `#6e7681` | 通用分隔线（**主界面基本不用，用 `sidebar_border`**） |
| `accent` | `#0969da` | `#58a6ff` | 强调色（开关「打开」态底色等） |
| `on_accent` | `#ffffff` | `#0d1117` | 压强调色上的文字/勾形 |
| `selection_bg` | `#cfe4fd` | `#264f78` | 文本选区；侧栏「当前打开的笔记」行底色 |
| `caret` | `#0969da` | `#58a6ff` | 光标；**侧栏提示文字（notice/import error）也用它**（`shell.rs:7916`、`:7929`） |
| `hover_bg` | `#eaeef6` | `#21262d` | 悬停底色；**主界面不用**（只在 `bases/view.rs` 用） |
| `focus_ring` | `#0969da` | `#58a6ff` | 焦点环（与 accent 同值，语义独立） |
| `danger` | `#cf222e` | `#ff7b72` | 危险文字（删除菜单项、同步错误） |
| `warning` | `#b35900` | `#d29922` | 警告文字（搜索降级提示） |
| `editor_bg` | `#ffffff` | `#0d1117` | 编辑器底色（语义独立，实际与 window_bg 同值） |
| `editor_text` | `#1f2328` | `#e6edf3` | 编辑器正文文字（与 text 同值） |
| `code_bg` | `#eff1f3` | `#161b22` | 行内代码 / 围栏代码块底色 |
| `link` | `#0969da` | `#58a6ff` | 链接文字（`theme::link_color()`）；设置页选中分类 |
| `status_bar_bg` | `#f6f8fa` | `#0d1117` | 底栏底色 |
| `status_bar_text` | `#59636e` | `#8b949e` | 底栏文字；**同时是"次要文字"的实际通用色**（侧栏目录名、侧栏表头、ribbon 图标、排序图标、搜索分组统计、滚动条） |
| `sidebar_bg` | `#f6f8fa` | `#0d1117` | 侧栏 / ribbon / 反向链接面板底色；侧栏普通行底色 |
| `sidebar_border` | `#d0d7de` | `#6e7681` | 侧栏右边框、ribbon 右边框、笔记头下边框、状态栏上边框、菜单边框、设置面板边框 |
| `sidebar_selected_bg` | `#eaeef6` | `#21262d` | 侧栏「已选中但没打开」/ 多选行底色；**所有按钮 hover 底色**；拖拽悬停高亮 |
| `input_bg` | `#ffffff` | `#161b22` | 行内输入框（行内重命名、搜索框）底色 |
| `input_border` | `#57606a` | `#8b949e` | 行内输入框边框；底部动作行两个按钮边框；ribbon tooltip 边框 |
| `input_selection` | `#7aa7e8` | `#1a5fb4` | 行内输入框选区底色 |
| `input_caret` | `#1f2328` | `#e6edf3` | 行内输入框光标 |
| `search_highlight_bg` | `#fff1b8` | `#5c4b00` | 搜索命中片段底色 |
| `search_highlight_text` | `#24292f` | `#fff8c5` | 搜索命中片段文字 |
| `search_progress_track` | `#e6e9ed` | `#21262d` | 搜索进度条底槽 |
| `search_progress_fill` | `#7aa7e8` | `#1f6feb` | 搜索进度条填充 |
| `search_group_selected` | `#e8f0fb` | `#1c2b3a` | 搜索当前选中分组底色 |
| `task_box_bg` | `#ffffff` | `#161b22` | 任务复选框（未勾选）底 |
| `task_box_border` | `#8c959f` | `#6e7681` | 任务复选框（未勾选）描边 |
| `task_box_checked_bg` | `#0969da` | `#58a6ff` | 任务复选框（已勾选）底 |
| `task_box_checked_border` | `#0969da` | `#58a6ff` | 任务复选框（已勾选）描边 |
| `task_box_check` | `#ffffff` | `#0d1117` | 勾形颜色 |
| `object_placeholder_bg` | `#f3f4f6` | `#1c2128` | 图片/表格/Mermaid 占位框底 |
| `object_placeholder_border` | `#d0d7de` | `#6e7681` | 占位框边框 |
| `object_label_color` | `#59636e` | `#8b949e` | 占位文案色 |
| `object_selected_border` | `#0969da` | `#58a6ff` | 整块选中描边 |
| `object_toolbar_bg` | `#ffffff` | `#161b22` | 悬浮工具条底；**正文右键菜单底**（`editor/view.rs:10466`） |
| `object_toolbar_border` | `#d0d7de` | `#6e7681` | 悬浮工具条边框；右键菜单边框与分隔线 |
| `object_toolbar_text` | `#1f2328` | `#e6edf3` | 悬浮工具条/右键菜单文字 |
| `table_border` | `#d0d7de` | `#6e7681` | 表格外框与网格线 |
| `table_bg` | `#ffffff` | `#161b22` | 表格底 |
| `table_header_bg` | `#f6f8fa` | `#1c2128` | 表头底 |
| `quote_border` | `#c4c9d0` | `#6e7681` | 引用块左侧竖条 |
| `quote_text` | `#57606a` | `#8b949e` | 引用块正文 |
| `scrollbar_thumb` | **未找到** | **未找到** | `Theme` 里**没有**这个 token（`theme.rs:177-380` 全字段已核对）。编辑器滚动条滑块 = `status_bar_text` 加透明度，见 §5.7 |

### 1.2 主界面实际会碰到的补充 token（不在任务清单里但画图会用到）

| token | light | dark | 用途 |
| --- | --- | --- | --- |
| `table_cell_selected_bg` | `#dbeafe` | `#1f3a5f` | 选中单元格底 |
| `table_cell_selected_border` | `#0969da` | `#58a6ff` | 选中单元格描边 |
| `table_actions_bg` / `_border` / `_text` | `#ffffff` / `#d0d7de` / `#1f2328` | `#161b22` / `#6e7681` / `#e6edf3` | 表格右下角「+ 行/+ 列」浮层 |
| `table_actions_text_disabled` | `#8c959f` | `#6e7681` | 浮层禁用文字 |
| `overlay_scrim` | `#00000026` | `#00000066` | 搜索浮层 / 设置页遮罩（a=0.149 / 0.4） |
| `overlay_scrim_soft` | `#0000001a` | `#00000044` | 设置页浅遮罩（未在 Main 路径使用） |
| `image_overlay_bg` | `#000000cc` | `#000000cc` | 图片放大遮罩（a=0.8） |
| `link_confirm_overlay` | `#00000033` | `#00000066` | 外链确认框遮罩 |
| `link_confirm_primary_bg` / `_text` | `#0969da` / `#ffffff` | `#58a6ff` / `#0d1117` | 确认框主按钮 |
| `link_notice_bg` / `_text` | `#1f2328e6` / `#ffffff` | `#e6edf3e6` / `#0d1117` | 链接 toast |
| `graph_backdrop` | `#f6f8faf7` | `#0d1117f7` | 图谱覆盖层底（a=0.969） |
| `graph_toolbar_bg` | `#ffffff` | `#161b22` | 图谱工具条 |
| `mermaid_placeholder_bg` / `_text` / `mermaid_error` | `#f3f4f6` / `#59636e` / `#cf222e` | `#1c2128` / `#8b949e` / `#ff7b72` | Mermaid 占位/失败 |
| `success` / `info` | `#1a7f37` / `#0969da` | `#3fb950` / `#58a6ff` | 预留状态色 |
| `syntax_*`（10 个） | `keyword #cf222e`、`string #0a3069`、`comment #6e7781`、`number #0550ae`、`type #953800`、`function #8250df`、`variable #24292f`、`operator #24292f`、`punctuation #57606a`、`attribute #116329` | `#ff7b72` / `#a5d6ff` / `#8b949e` / `#79c0ff` / `#ffa657` / `#d2a8ff` / `#c9d1d9` / `#ff7b72` / `#8b949e` / `#7ee787` | 代码块语法高亮 |

### 1.3 `theme::xxx()` 访问器 → token 对照

绘制代码里看到的是 `theme::menu_bg()` 这类名字（`crates/app/src/editor/theme.rs:277-474` 的宏），映射关系容易看错：

| 访问器 | 真 token |
| --- | --- |
| `theme::menu_bg()` | `surface`（**不是**独立 menu token） |
| `theme::text_color()` | `text` |
| `theme::link_color()` | `link` |
| `theme::status_bar_text()` | `status_bar_text` |
| `theme::caret_color()` | `caret` |
| `theme::disabled_text()` | `text_disabled` |
| `theme::danger_text()` | `danger` |
| `theme::search_warn_text()` | `warning` |
| `theme::search_toggle_active()` | `accent` |
| `theme::input_selection()` | `input_selection` |
| `theme::input_caret()` | `input_caret` |
| `theme::quote_bar_color()` | `quote_border` |
| `theme::quote_text_color()` | `quote_text` |

> `surface_muted`、`text_muted`、`border`、`hover_bg`、`editor_bg`、`editor_text` 这些 token **主界面基本不用**（分别被 `sidebar_bg`/`status_bar_text`/`sidebar_border`/`sidebar_selected_bg`/`window_bg`/`text` 顶替）。画手册时请按实际取值画，别按语义"想当然"。

---

## 2. 排版

### 2.1 字体族

| 项 | 值 | 出处 |
| --- | --- | --- |
| 界面/正文字体族 | `Microsoft YaHei UI`（Windows）；Android 为 `Roboto` | `editor/theme.rs:32-37` |
| 等宽字体族（行内代码/代码块） | `Consolas`；Android 为 `Droid Sans Mono` | `editor/theme.rs:60-63` |
| CJK 回退 | **代码层未声明**：没有 `font_fallbacks` 调用（`grep -rn "font_fallbacks\|FontFallbacks" crates/app/src` 无命中），靠 GPUI 平台的字体数据库回退。唯一显式 CJK 回退是 **Mermaid SVG 字体栈**：`["Microsoft YaHei", "Noto Sans CJK SC"]`（`crates/app/src/mermaid.rs:100-101`） | 同左 |
| GPUI 默认族（未设 font_family 的节点） | 继承父节点；`AppRoot`/`AppShell`/`EditorView` 根都显式设了 `FONT_FAMILY`（`app_root.rs:6310`、`shell.rs:13482`、`editor/view.rs:10963`） | — |

### 2.2 各处字号（px）

> 行盒高列：`1.618×` = 普通 div 文本（GPUI 默认行高）；`自定义` = 代码显式常量。

| 位置 | 字号 | 行盒高 | 字重 | 出处 |
| --- | --- | --- | --- | --- |
| 侧栏表头「笔记」 | 12 | 19 | normal | `shell.rs:7719-7722` |
| 侧栏表头右侧计数 | 12 | 19 | normal | `shell.rs:7721`、`:7730` |
| 侧栏排序入口「排序」 | 12（icon 12） | 19 | normal | `shell.rs:7741-7751` |
| 侧栏行（笔记/目录标题） | **13** | 21 | normal | `shell.rs:7579` |
| 侧栏动作行按钮 | 12 | 19 | normal | `shell.rs:7781`、`:7799`、`:7818`、`:7835` |
| 侧栏提示/导入错误行 | 11 | 18 | normal | `shell.rs:7915`、`:7928`、`:7940` |
| ribbon 图标 | 图标边长 18（非字号） | — | — | `shell.rs:193` |
| ribbon 开关「☰」 | 18 | 29 | normal | `shell.rs:345` |
| ribbon tooltip | 11 | 18 | normal | `shell.rs:296` |
| 底部动作行（切换器/设置） | 12 | 19 | normal | `app_root.rs:6170`、`:6651` |
| 状态栏 | **11** | 18 | normal | `shell.rs:8843`、`:9004` |
| 笔记头部路径行 | 12 | 19 | normal | `shell.rs:9331` |
| 笔记头部历史按钮「←/→」 | 15 | 24 | normal | `shell.rs:9252` |
| **笔记标题（非编辑态）** | **28** | 45 | **BOLD** | `shell.rs:9289-9290` |
| 笔记标题（编辑态，RenameInput） | 28 / line-height 34 | 34 | BOLD | `sidebar_rename.rs:1452-1457` |
| 侧栏行内重命名输入框 | 14（= `FONT_SIZE-1`） | 22 | normal | `sidebar_rename.rs:1458-1463` |
| 表格 cell 编辑输入框 | 13 | `round(13×1.5)=20` | normal | `sidebar_rename.rs:1464-1473` |
| **编辑器正文** | **15** | **22**（固定） | normal | `editor/theme.rs:39-41` |
| 标题 H1 | 26 | 39 | normal（由 markdown 语义，不加粗） | `editor/theme.rs:73-81` |
| 标题 H2 | 22 | 33 | 同上 | 同上 |
| 标题 H3 | 19 | 29 | 同上 | 同上 |
| 标题 H4 | 17 | 26 | 同上 | 同上 |
| 标题 H5 / H6 | 16 | 24 | 同上 | 同上 |
| 代码块（围栏） | 15 | 22 | normal + 等宽字体 | `editor/view.rs:5388`、`:5395` |
| 表格 cell 文字 | 13 | — | normal | `editor/theme.rs:177` |
| 表格表头行高 / 数据行高 | 28 / 26 | — | — | `editor/theme.rs:169-171` |
| 图片/表格/Mermaid 占位文案 | 12 | 19 | normal | `editor/theme.rs:130` |
| 区块对象选中描边 | 2px | — | — | `editor/theme.rs:136` |
| 搜索结果分组标题 | 14 | 23 | normal | `search_overlay.rs:500` |
| 搜索命中行 | 12 | 19 | normal | `search_overlay.rs:577` |
| 搜索分组统计/折叠/提示 | 11 | 18 | normal | `search_overlay.rs:512`、`:518`、`:596` |
| 搜索输入框 | 15（`FONT_SIZE`） | 22（`LINE_HEIGHT`） | normal | `search_input.rs:410-411`；容器高 28（`:326`） |
| 搜索状态行/开关 | 12 | 19 | normal | `search_overlay.rs:610`、`:577`、`:674-677` |
| 搜索输入占位符 | 15 | 22 | normal | `search_input.rs:410` |
| 设置页标题「设置」 | 20 | 32 | normal | `app_root.rs:6405` |
| 设置页分类项 | 12 | 19 | normal | `app_root.rs:6491` |
| 设置页导航小标题 | 11 | 18 | normal | `app_root.rs:8448` |
| 设置页正文（说明块标题） | 13 | 21 | normal | `app_root.rs:6412` |
| 设置页正文/提示 | 12 / 11 | 19 / 18 | normal | `:8288`、`:6419` |
| 侧栏右键菜单表头 | 11 | 18 | normal | `shell.rs:8087` |
| 侧栏右键菜单项 | 12 | 19 | normal | `shell.rs:7990` |
| 排序菜单表头 | 10 | 16 | normal | `shell.rs:5480` |
| 排序菜单项 | 12 | 19 | normal | `shell.rs:5439` |
| 正文右键菜单项 | 13 | 21 | normal | `editor/view.rs:10353`（`item` 闭包 `.text_size(px(13.0))`） |
| 正文右键菜单分组标题 | 11 | 18 | normal | 同文件分组 header `.h(18)` + `text_size(11)` |
| 反向链接面板标题 | 12 | 19 | **SEMIBOLD** | `shell.rs:7349-7350` |
| 反向链接行标题 / 目标 | 12 / 10 | 19 / 16 | normal | `shell.rs:7316-7326` |
| wiki 补全浮层项 | 13 | 21 | **SEMIBOLD** | `editor/view.rs:9323-9324` |

### 2.3 行高与段间距公式

| 场景 | 公式 | 出处 |
| --- | --- | --- |
| 普通 UI 文本 | `line_box = round(1.618 × font_size)` | GPUI `TextStyle::default().line_height = phi()`；`style.rs:554` |
| 编辑器正文 / 引用 / 列表 / 围栏代码 | **固定 22.0**（常量 `DEFAULT_LINE_HEIGHT`，不按 1.5 系数算；`15×1.5=22.5→23` 的那个值不用于正文） | `editor/theme.rs:41`、`:69`；`layout.rs:82` |
| 标题行（H1–H6） | `round(font_size × 1.5)`，四舍五入到整像素 → 26→39、22→33、19→**29**、17→**26**、16→24 | `editor/theme.rs:66`、`:85-87` |
| 列表每层缩进 | `LIST_INDENT_PER_LEVEL = 24`（首行 `indent`，续行 `indent + marker 实际 shaping 宽`） | `editor/theme.rs:102`；`view.rs:5400-5420` |
| 引用每层缩进 | `QUOTE_INDENT_PER_LEVEL = 16` | `editor/theme.rs:98` |
| 段间距 | **没有段间距**：空行就是一行 22px 的行；行顶按行高累加（`accumulate_row_tops`） | `layout.rs:170-190` |
| 正文左右内边距 | `PAD_X = 14` | `editor/theme.rs:43` |
| 正文顶部内边距 | `PAD_Y = 8` | `editor/theme.rs:45` |
| 引用竖条 | 宽 3、与文字间隔 6 | `editor/theme.rs:115-117` |
| 代码块圆角 / 复制按钮 | 圆角 4；按钮 26×22，距首行行顶 4，图标 14 | `editor/theme.rs:152-160` |
| 表格对象 | 上下留白 6；表头 28；行 26；cell 左右 8；字号 13；边框 1；最小列宽 56 | `editor/theme.rs:167-179` |
| 图片/表格对象留白 | `OBJECT_PADDING = 6`（行高 = 内容高 + 2×6） | `editor/theme.rs:124` |

### 2.4 字重

| 字重 | 用处 |
| --- | --- |
| normal（默认） | 其余全部文字 |
| `FontWeight::BOLD` | 笔记大标题 28px（`shell.rs:9290`） |
| `FontWeight::SEMIBOLD` | 反向链接面板标题（`shell.rs:7350`）、wiki 补全项（`editor/view.rs:9324`）、Bases 表头（`bases/view.rs:4665`）、同步面板小节（`dev_sync/panel.rs:1250`）、属性面板（`note_properties.rs:948`） |
| `FontWeight::MEDIUM` | **主界面未使用**（全仓 `grep "FontWeight::MEDIUM"` 无命中） |

---

## 3. 窗口与根布局

### 3.1 窗口尺寸（**与任务描述的 1280×800 不一致，请注意**）

| 项 | 值 | 出处 |
| --- | --- | --- |
| 首选窗口尺寸 | `size(px(1024.0), px(768.0))` | `main.rs:352` |
| 夹取规则 | `min(preferred, visible_bounds × 0.82)`，然后居中 | `main.rs:351-362` |
| 窗口标题（产品 `sync-ui`） | `menghunote · 同步` | `main.rs:158` |
| 窗口标题（`--no-default-features` dev 路径） | `menghunote · 切片 7b dev vault` | `main.rs:113` |
| `WindowOptions` | `window_bounds: Some(WindowBounds::Windowed(bounds))`；`titlebar.title`；`icon` | `main.rs:312-323` |

> **结论**：代码里**没有** 1280×800。若手册统一按 1280×800 画（任务要求），请在文档/图注里注明「参考画布，不是默认窗口」；真正默认是 **1024×768**（小屏被 82% 夹小）。
> 本文件第 4 节同时给出 1280×800 的绝对坐标和可套任意 W/H 的公式。

### 3.2 根容器链（是否有 padding/border）

| 层 | 样式 | 出处 |
| --- | --- | --- |
| `AppRoot` 根 div | `relative size_full flex flex_col`，`bg = window_bg`，`font_family = FONT_FAMILY`，**无 padding / 无 border** | `app_root.rs:6303-6310` |
| `app-root-main`（`State::Main`） | `relative size_full`，**无 padding / 无 border** | `app_root.rs:6227-6230` |
| `shell_body` | `size_full` 包 `AppShell` | `app_root.rs:6222-6224` |
| `AppShell` 根 div | `relative size_full flex flex_col`，`bg = window_bg`，`font_family = FONT_FAMILY`，**无 padding / 无 border** | `shell.rs:13476-13482` |
| 内容行 | `flex flex_row flex_1 min_h(0)` → `[ribbon][sidebar][main]` | `shell.rs:13443-13454` |
| 底部 | 内容行之后跟 `status_bar`（`h 24 flex_shrink_0`） | `shell.rs:13575-13576` |

> **特例（`local_mode`）**：从「仅本地使用」进入时，`app-root-main` 顶部会多一条 **11px 提示条**：`w_full flex_shrink_0 px_2 py_1`、`border_b 1px sidebar_border`、`bg sidebar_bg`、文字 `local.mode_notice` =「本地模式：不同步」，把 `AppShell` 整体下推（`app_root.rs:6231-6252`；文字键 `catalog.rs:993`）。同步实例（`instance` 存在）**没有**这条。

### 3.3 通用几何公式（任意 W×H）

```
content_h   = H - 24                     // 状态栏固定 24
ribbon      = (0, 0, 44, content_h)
sidebar     = (44, 0, 220, content_h)
main        = (264, 0, W-264, content_h)
note_header = (264, 0, W-264, 93)        // 8 + 28 + 48 + 8 + 1
body        = (264, 93, W-264, content_h-93)
status_bar  = (0, H-24, W, 24)
bottom_actions = (52, H-30-31.4, min(max(W-60,140),196), 31.4)
sidebar_tree_visible_bottom = content_h - 38   // host_bottom_inset
```

`host_bottom_inset` 的推导：`AppRoot` 调 `set_host_bottom_overlay_top(30 + 32 = 62)`（`app_root.rs:1762`）→ 侧栏算 `(62 - 24).clamp(0,120) = 38` 作为 `padding-bottom`（`shell.rs:7688-7701`）。

---

## 4. 主界面布局树（1280×800，scale=1）

### 4.1 一级分区（绝对坐标）

| 区域 | x | y | w | h | 底色 | 边框 |
| --- | --- | --- | --- | --- | --- | --- |
| 窗口根 | 0 | 0 | 1280 | 800 | `window_bg` | 无 |
| ribbon | 0 | 0 | **44** | 776 | `sidebar_bg` | 右边框 **1px** `sidebar_border` |
| 侧栏 | 44 | 0 | **220** | 776 | `sidebar_bg` | 右边框 **1px** `sidebar_border` |
| 主区（编辑器面板） | 264 | 0 | 1016 | 776 | `window_bg` | 无 |
| ├ 笔记头部 | 264 | 0 | 1016 | **93** | `window_bg` | 下边框 1px `sidebar_border` |
| └ 正文区 | 264 | 93 | 1016 | 683 | `window_bg` | 无 |
| 状态栏 | 0 | **776** | 1280 | **24** | `status_bar_bg` | 上边框 1px `sidebar_border` |
| 底部动作行（AppRoot 绝对定位） | **52** | ≈738.6 | **196** | ≈31.4 | 无（子按钮自带底） | 子按钮 1px `input_border` |

出处：`shell.rs:7427-7444`、`:7691-7712`、`:8989-9008`、`:9300-9313`、`app_root.rs:6198-6221`。

### 4.2 ribbon（最左图标栏）

容器：`w 44 / h_full / flex_col / items_center / gap_1(4) / py_2(8)`，`bg sidebar_bg`，`border_r 1px sidebar_border`（`shell.rs:7431-7444`）。

| 项 | 尺寸 | 说明 | 出处 |
| --- | --- | --- | --- |
| 按钮点击区 | **30×30** | `rounded_sm`(4)、`items_center+justify_center` | `shell.rs:195`、`:378-385` |
| 图标 | **18×18** | `svg().size(18)`，色 = `status_bar_text` | `shell.rs:193`、`:274-280`、`:392` |
| 按钮间距 | **4** | `gap_1` | `shell.rs:7440` |
| 上下内边距 | **8** | `py_2` | `shell.rs:7441` |
| 按钮横向位置 | x = 7（(44-30)/2） | `items_center` | 布局推导 |
| 首项「☰」开关 | **36×36**，文字 18px，色 `text` | 只有宽屏展开/抽屉里 `show_toggle=true` 才画 | `shell.rs:333-356`、`:7445-7447` |
| 按钮 hover | 底色 `sidebar_selected_bg` | 无圆角变化 | `shell.rs:387` |
| 悬停提示（tooltip） | `px_2 py_1 rounded_sm(4)`，边框 1px `input_border`，底 `surface`，字 11px `text`，`shadow_lg` | 常驻在按钮右侧 | `shell.rs:287-301` |

**纵向顺序（默认 7 项，`show_toggle=true`）**：`☰`(36) → 今日日记 → 从模板 → 画布 → 图谱 → 回收站 → 搜索（各 30），间隔 4。

y 坐标：`☰` 8..44；第 1 个 30px 按钮 48..78；其后 82..112、116..146、150..180、184..214、218..248（总高 256，`py_2` 之后留白）。

> 顺序由 `render_ribbon` 决定（`shell.rs:7445-7502`）；模板/日记两个图标受本机偏好控制，默认 `enabled: true`（`templates.rs:122`、`daily_notes.rs:128`），关掉后对应图标消失（位置整体上移）。

### 4.3 侧栏（笔记树）

容器：`w 220 / h_full / flex_col`，`bg sidebar_bg`，`border_r 1px sidebar_border`，`pb 38`（宿主动作行留白）（`shell.rs:7691-7712`、`:7699-7701`）。

| 子块 | y 范围 | 高 | 内边距 | 内容 | 出处 |
| --- | --- | --- | --- | --- | --- |
| 表头 | 0..28 | **28** | `px_2`(8)、`justify_between`、`items_center` | 左「笔记」12px `status_bar_text`；右 = 计数（裸数字，12px）+ `gap 8` + 排序入口 | `shell.rs:7713-7760` |
| 动作行 | 28..59 | **31** = 4+22+4+1 | `px_2`(8) `py_1`(4) `gap_2`(8)，**下边框 1px** `sidebar_border` | 4 个等宽按钮：`＋ 笔记`（`text`） / `＋ 文件夹` / `＋ 数据库` / `导出`（后三个 `status_bar_text`），各 `h 22`、`text 12`、**无圆角/无边/hover 无反馈** | `shell.rs:7761-7848` |
| 笔记树 | 59..738 | 679 | `overflow_y_scroll` | 每行 `h 24`；行尾留一块 `min_h 24` 的空白区（拖放根级/点外部） | `shell.rs:7849-7905` |
| 提示区（可选） | 树之后 | 自适应 | `px_2 py_1`，11px | notice（色 `caret`）、import_error（色 `caret`）、import_notice（色 `status_bar_text`），**在「⚙ 设置」上方**、不挤压树（树是 flex_1，实际会把提示压在底部） | `shell.rs:7906-7944` |

侧栏行（`shell.rs:7564-7632`）：

| 属性 | 值 |
| --- | --- |
| 高 | **24**（触摸 36） |
| 左内边距 | **10 + 16 × depth**（`INDENT_PER_DEPTH = 16`） |
| 右内边距 | **8**（`pr_2`） |
| 字号 | **13** |
| 文字色 | 笔记 = `text`；目录 = `status_bar_text` |
| 背景 | 打开中 = `selection_bg`；已选中/多选 = `sidebar_selected_bg`；普通 = `sidebar_bg` |
| 圆角 | **无** |
| hover | **无**（没有 `.hover(...)`，行不随鼠标变） |
| 文本 | 笔记 = 标题；目录 = `"▾ "`/`"▸ "` + 标题（箭头是正文文本的一部分，不是图标） |
| 溢出 | `flex_1 min_w 0 overflow_hidden text_ellipsis` |

**演示库 3 行示例**（dev vault，见 §7）：行 0 =「menghunote · dev 演示笔记」(depth 0, pl 10)、行 1 =「▾ 示例目录」(depth 0, pl 10)、行 2 =「目录里的第二篇」(depth 1, pl 26)。

### 4.4 编辑器区（主区）

| 子块 | 尺寸 / 内边距 | 内容 | 出处 |
| --- | --- | --- | --- |
| 笔记头部 | 高 **93** = `pt_2`(8) + 路径行 28 + 标题行 48 + `pb_2`(8) + 下边框 1 | `px_3`(12)，`bg window_bg`，下边框 `sidebar_border` | `shell.rs:9300-9337` |
| ├ 路径行 | 高 **28**，`gap_1`(4) | `←`(24×24, 15px) `→`(24×24, 15px) + 路径文本 `flex_1` 12px `status_bar_text` | `shell.rs:9314-9335`、`:9243-9258` |
| └ 标题行 | 高 **48** | 标题 `note-title`：28px **BOLD** `text`，垂直居中，`text_ellipsis`，`cursor_text`；点击进入行内编辑（编辑态 = 28px BOLD，line-height 34，无底色/无边框） | `shell.rs:9272-9299`；`sidebar_rename.rs:1444-1487` |
| 正文区 | 宽 **1016**，高 **683**；`PAD_X 14 / PAD_Y 8` | 文本列 x 从 **278** 到 **1266**（宽 **988**）；首行文本顶 y = 93+8 = **101** | `editor/theme.rs:43-45`；`view.rs:1863-1865` |
| 内容最大宽度 | **未找到（不存在）**：`content_width = viewport - 2×PAD_X`，无上限、不居中（`grep "max_w(" crates/app/src/editor` 只有表格拖拽 ghost 的 220） | — | — |
| 空态（没有打开笔记） | 居中，13px，`status_bar_text`，文案 `editor.empty.no_note` =「没有打开的笔记（从左侧选一篇）」 | `shell.rs:9401-9414` | `catalog.rs:698` |
| 右侧滚动条 | 见 §5.7 | — | — |
| 反向链接面板（可选，`backlinks_open`） | 宽 **240**，`border_l 1px`，`bg sidebar_bg`，直角；表头 `px_2 py_1` + 下边框 1；行 `px_2 py_1 rounded 4` | `shell.rs:7294-7385` | — |

> 编辑器根还有一层 `.line_height(px(22.0)) .text_size(px(15.0))`（`view.rs:10963-10967`），所以"正文行"实际是 22，不是 GPUI 默认的 24。

### 4.5 状态栏

容器：`h 24 / w_full / flex_shrink_0 / flex_row / items_center / justify_between / gap_2(8) / px_2(8)`，`border_t 1px sidebar_border`，`bg status_bar_bg`，`text 11px status_bar_text`（`shell.rs:8989-9005`）。

| 段 | 内容 | 字号/色 | 出处 |
| --- | --- | --- | --- |
| 左 | `vault_label`（`<父目录>/vault.sqlite3`，如 `inst-a/vault.sqlite3`；本地库是完整路径）`min_w 0 truncate` | 11 / `status_bar_text` | `shell.rs:8840-8845`；`main.rs:327-337`；`onboarding/layout.rs:826-837` |
| 右（按顺序） | ① 画布笔记时：标题（≤220，截断，色 `text`）+「手写/退出」+「保存」+「关闭」4 个 `px_1(4) h_full rounded_sm` 文本按钮；② 有活动笔记时：`反向链接 N`（`px_1`，展开态色 `text`，否则 `status_bar_text`）；③ `同步：{状态}`（`px_1`，`gap_1`，错误时色 `danger`） | 11 | `shell.rs:8846-8988` |
| 分隔符 | **无竖线分隔**：右侧各段靠 `gap_2`(8) 拉开，每段自带 `px_1`(4) | — | 同上 |
| 「字数统计」 | **未找到**：`grep -rn "字数\|word_count\|字符数" crates/app/src crates/i18n/src` 只命中 Bases 视图名长度校验等无关代码；状态栏没有字数段 | — | — |

同步状态文案（动态拼进 `status.sync` =「同步：{status}」）：`自动同步中` / `同步中` / `已同步 HH:MM`（本地时间）/ `已暂停：{reason}` / 错误态改用 `status.sync_attention` =「同步：需处理」（`dev_sync/autosync.rs:420-422`、`scheduler.rs:292-294`、`catalog.rs:869-870`）。

### 4.6 左下角动作行（vault 切换器 + ⚙ 设置）

**绝对定位在窗口上**（不属于侧栏 flex 流），由 `AppRoot` 画在 `AppShell` 之上（`app_root.rs:6198-6221`）：

| 属性 | 值 | 出处 |
| --- | --- | --- |
| 定位 | `absolute`，`left = 8 + 44 = 52`，`bottom = 30` | `app_root.rs:6212-6213` |
| 宽 | `clamp(W - 52 - 8, 140, 196)` → 1280 宽时 **196** | `app_root.rs:7056-7061`、`:6215` |
| 高 | ≈ **31.4**（= 5+5+19.4+2） | 见 §0.3 推导；常量注释 `:7034` 写 32 |
| 布局 | `flex_row items_center gap 6` | `app_root.rs:6216-6219` |
| 左：vault 切换器 | `flex_1`、`px 10 py 5`、`rounded_sm`(4)、`border 1px input_border`、`bg surface`、12px `text`、`gap_1`；文本 = 库显示名（自定义名 → 目录名 → 短 id；本地库 = 目录名或「本地库」）+ `▾` | `app_root.rs:6154-6187`；`current_vault_name` `:2817-2831` |
| 右：「⚙ 设置」 | 定宽 **64**、`flex_shrink_0`、`px 6 py 5`、`rounded_sm`(4)、`border 1px input_border`、`bg surface`、12px `text`、单行省略 | `app_root.rs:6191-6197`、`:6672-6694`、`:6642-6654`；宽度常量 `:7032` |
| 隐藏条件 | 侧栏不可见时整行隐藏（窄屏抽屉收起 / 宽屏手动折叠侧栏） | `app_root.rs:6140-6147`、`:6284-6286` |

> 侧栏底部只有这一行；**没有**第二个齿轮，也**没有**独立「⚙ 设置」行（历史上已合并，见 AGENTS.md 状态节）。

### 4.7 侧栏排序菜单（点表头「排序」）

| 属性 | 值 | 出处 |
| --- | --- | --- |
| 面板 | `absolute left 90`（=44+46）`top 30`，宽 **176**，`p_1`(4)、`gap_1`(4)、`rounded_md`(6)、`border 1px sidebar_border`、`bg surface`、`shadow_lg` | `shell.rs:5454-5475` |
| 表头 | `px_2 py_1`，**10px**，`status_bar_text`，文案「排序」 | `shell.rs:5476-5483`；`catalog.rs:533` |
| 菜单项 | `h 24`、`px_2`、`gap_1`、`rounded_sm`(4)、12px；选中项色 `link` 且前缀 `✓ `，其余 `text`；hover `sidebar_selected_bg` | `shell.rs:5426-5452` |
| 6 项顺序 | 文件名 A-Z / 文件名 Z-A / 修改时间 新→旧 / 修改时间 旧→新 / 创建时间 新→旧 / 创建时间 旧→新 | `TreeSort::ALL`，`catalog.rs:529-535` |

---

## 5. 组件形状

### 5.1 侧栏行三态

| 状态 | 背景 | 圆角 | 左右 padding | 文字色 |
| --- | --- | --- | --- | --- |
| 普通 | `sidebar_bg` `#f6f8fa` / `#0d1117` | 无（0） | 左 `10+16×depth`，右 8 | 笔记 `text`；目录 `status_bar_text` |
| hover | **无 hover 态**（行上没有任何 `.hover()`） | — | — | — |
| 已选中但未打开 / 多选 | `sidebar_selected_bg` `#eaeef6` / `#21262d` | 无 | 同上 | 同上 |
| 当前打开 | `selection_bg` `#cfe4fd` / `#264f78` | 无 | 同上 | 同上 |
| 拖拽悬停（可落点行） | `sidebar_selected_bg` | 无 | 同上 | 同上 |

出处：`shell.rs:7564-7668`。形状一律是**通栏矩形**（`w_full`、无左右外边距、无圆角）。

### 5.2 按钮

| 按钮 | 尺寸 | 圆角 | 边框/底色 | hover | 文字 |
| --- | --- | --- | --- | --- | --- |
| ribbon 图标按钮 | 30×30 | 4 | 无边框；透明（`sidebar_bg` 透出） | `sidebar_selected_bg` | 图标 18，色 `status_bar_text` |
| ribbon 开关「☰」 | 36×36 | 4 | 无 | `sidebar_selected_bg` | 18px `text` |
| 侧栏动作行按钮（4 个） | `flex_1` × **22** | **无** | 无 | **无** | 12px，`＋ 笔记` 用 `text`，其余 `status_bar_text` |
| 底部切换器 | 196 - 64 - 6 ≈ 126 × ≈31.4 | 4 | 1px `input_border`；`surface` | 无（未写 hover） | 12px `text` |
| 「⚙ 设置」 | 64 × ≈31.4 | 4 | 1px `input_border`；`surface` | 无（未写 hover） | 12px `text` |
| 笔记头历史按钮 | 24×24 | 4 | 无 | `sidebar_selected_bg`（仅启用态） | 15px；禁用 `text_disabled` 且无 hover/无点击 |
| 状态栏文字按钮 | `h_full` × `px_1` | 4 | 无 | `sidebar_selected_bg` | 11px，`text` / `status_bar_text` |
| 设置页分类项 | `w_full` × 26，`px_2` | 4 | 选中：底 `sidebar_selected_bg` + 字 `link`；未选：底 `surface` + 字 `text` | `sidebar_selected_bg` | 12px |
| 搜索开关 `Aa` / `整词` | 高 22，12px | 4 | 1px；开启 `accent` 边框、关 `input_border` | — | 12px |

出处：`shell.rs:363-405`、`:333-356`、`:7771-7847`、`app_root.rs:6642-6694`、`shell.rs:9243-9268`、`app_root.rs:6481-6500`、`search_overlay.rs:670-690`。

### 5.3 侧栏右键菜单（`context-menu`）

| 属性 | 值 | 出处 |
| --- | --- | --- |
| 面板宽 | **148** | `shell.rs:155`、`:8063` |
| 面板高 | **`24 + 项数×26 + 12`**：目录 4 项 = **140**；笔记 3 项 = **114** | `shell.rs:13660-13664` |
| 外层内边距 | `py_1`(4) | `shell.rs:8066` |
| 圆角 | **无**（面板上没有任何 `rounded_*`） | `shell.rs:8055-8093` |
| 底色 | `surface`（`theme::menu_bg()`） | `shell.rs:8076` |
| 边框 | **1px** `sidebar_border` | `shell.rs:8077-8078` |
| 阴影 | `shadow_md` | `shell.rs:8079` |
| 表头 | `px_2`、`pb_1`(4)、**11px**、`status_bar_text`、单行省略；几何估算高度 **24** | `shell.rs:8080-8093`、`:159` |
| 菜单项 | `h 26`、`px_2`(8)、**12px**、`w_full`；删除项色 `danger`，其余 `text`；**无圆角、无 hover 反馈**（点击由遮罩几何命中统一处理） | `shell.rs:7977-7999` |
| 项间距 | 无 gap（紧排） | 同上 |
| 位置 | 右键点按 `clamp(0, viewport - panel - 4)` 夹取；下边界还要减去宿主动作行高 `host_bottom_overlay_top` | `shell.rs:13786-13800` |
| 目录菜单 4 项 | 重命名 / 新建笔记 / 新建文件夹 / 删除（两步确认：第二态「确认删除文件夹」） | `shell.rs:8094-8125` |
| 笔记菜单 3 项 | 重命名 / 历史记录 / 删除（第二态「确认删除」） | `shell.rs:8134-8145` |
| 遮罩 | 全窗透明层，左键按下即关闭/执行（`< 100ms` 的点击忽略） | `shell.rs:8006-8054` |

### 5.4 输入框（行内重命名 / 搜索框）

| 项 | 行内重命名（侧栏行） | 搜索输入框 | 出处 |
| --- | --- | --- | --- |
| 高 | 视觉上占满行高 **24**（RenameElement 自身 `request_layout` 高度是 `relative(0)`，白底/边框矩形由父级行高决定，见 §9#5；大标题态 48） | 容器 **28** | `shell.rs:7575`；`sidebar_rename.rs:1408-1412`；`search_input.rs:326` |
| 字号 / 行高 | 14 / 22 | 15 / 22 | `sidebar_rename.rs:1458-1463`；`search_input.rs:410-411` |
| 底色 | `input_bg`（内缩 1px 画，压住行选中底色） | 外层容器 `input_bg` | `sidebar_rename.rs:1480-1486`；`search_overlay.rs:818-826` |
| 边框 | **1px** `input_border`（`paint_border`，直角） | 1px `input_border` + `rounded_sm`(4) | 同左 |
| 内边距 | 左 **14**（`PAD_X`），上 0 | 左 `px_2`(8)（容器） | `sidebar_rename.rs:1459-1462`；`search_overlay.rs:824` |
| 选区 / 光标 | `input_selection` / `input_caret`，光标宽 2（见 §5.7） | 同上 | `theme.rs`；`search_input.rs:306` |
| 占位符 | 无 | `search.placeholder` =「搜索笔记…」，色同正文、右移 4px 避光标 | `catalog.rs:1074`；`search_input.rs:433-441` |

### 5.5 任务复选框（编辑器任务列表）

| 属性 | 值 | 出处 |
| --- | --- | --- |
| 边长 | `clamp(min(行高-8, 占位宽-2), 9, 15)` → 22px 行高下实际 **14**（`min(14, …)`） | `element.rs:602-605`；`editor/theme.rs:108-110` |
| 圆角 | **3** | `editor/theme.rs:112` |
| 描边 | **1px**（未勾选 `task_box_border`；已勾选 `task_box_checked_border`） | `element.rs:614-643` |
| 未勾选底 | `task_box_bg` | 同上 |
| 已勾选底 | `task_box_checked_bg` | 同上 |
| 勾形 | 折线宽 **1.5**，三点相对边长比例 `(0.24,0.52) → (0.42,0.72) → (0.78,0.30)`，色 `task_box_check` | `element.rs:627-632` |
| 对齐 | 在占位矩形内水平+垂直居中 | `element.rs:606-612` |

### 5.6 表格（Object Block）

| 属性 | 值 | 出处 |
| --- | --- | --- |
| 外留白 | 上下各 6（`TABLE_PADDING`） | `editor/theme.rs:167` |
| 表头高 / 数据行高 | **28 / 26** | `editor/theme.rs:169-171` |
| 单元格左右内边距 | **8** | `editor/theme.rs:175` |
| 文字 | 13px | `editor/theme.rs:177` |
| 网格线 | **1px** `table_border` | `editor/theme.rs:179` |
| 底色 / 表头底 | `table_bg` / `table_header_bg` | `theme.rs` |
| 最小列宽 | 56 | `editor/theme.rs:173` |
| 选中单元格 | 底 `table_cell_selected_bg`，描边 **2px** `table_cell_selected_border` | `editor/theme.rs:268` |
| 边缘浮层 | 高 22、按钮最小宽 34（插入）/46（删除）、圆角 6、距表下边 2、贴右缘 4 | `editor/theme.rs:187-200` |
| 行列把手 | 列把手 18×6、行把手 6×14（高上限）、命中外扩 3、插入线 2 | `editor/theme.rs:207-217` |

### 5.7 滚动条 / 光标

| 项 | 值 | 出处 |
| --- | --- | --- |
| 可见滚动条 | **只有编辑器有**；侧栏/设置/搜索用 `overflow_y_scroll` 但**不画滚动条**（`gpui-pre` 没有 Scrollbar 元素，仓库也未自定义） | `grep -rn "Scrollbar" crates/app/src/shell.rs` 无命中 |
| 轨道宽 | **8**（命中宽 20，最小滑块 28） | `view.rs:854-857` |
| 轨道位置 | `right 2`、`top 4`、高 = 视口 - 8；`rounded 4` | `view.rs:8998-9015`、`:856-858` |
| 轨道色 | `status_bar_text` 的 **5% 不透明度** | `view.rs:9015` |
| 滑块色 | `status_bar_text` 的 **30%**（拖动 60%、hover 55%）；`rounded 4` | `view.rs:9001`、`:9026-9028` |
| 光标（正文） | 宽 **2.0**；空行选区带 6.0 | `editor/element.rs:37-39` |
| 光标（输入框） | 宽 2，高 = 行高 22 | `search_input.rs:306` |

### 5.8 浮层（搜索 / 设置）

| 浮层 | 尺寸 | 圆角 / 边框 / 阴影 | 内边距 / 间距 | 出处 |
| --- | --- | --- | --- | --- |
| 搜索浮层遮罩 | 全窗，`bg overlay_scrim`，内容顶部对齐、水平居中，**上边距 96** | — | — | `search_overlay.rs:745-752` |
| 搜索面板 | 宽 **560** | `rounded_md`(6)、1px `sidebar_border`、`shadow_lg`、底 `surface` | `p_3`(12)、`gap_2`(8)；结果区固定高 **320** | `search_overlay.rs:800-854` |
| 搜索输入容器 | 通栏 × 28+ | `rounded_sm`(4)、1px `input_border`、底 `input_bg` | `px_2` | `:818-826` |
| 设置遮罩 | 全窗，`bg overlay_scrim`，顶部对齐居中，**上边距 56** | — | — | `app_root.rs:8763-8770` |
| 设置面板 | 宽 **760**，高 `clamp(H-112, 240, 900)`（800 高 → 688） | `rounded_md`(6)、1px `sidebar_border`、`shadow_lg`、底 `surface` | `p 14`、`gap_1`(4)；标题 20px | `app_root.rs:8799-8830` |
| 设置左侧导航 | 宽 **152**，`h_full`，`overflow_y_scroll`，`gap_1`、`px_2 py_2`，右边框 1px | — | 导航小标题 11px；分类项 26 高 | `app_root.rs:8430-8443`、`:6481-6500` |
| 设置右侧内容 | `flex_1 min_w 0 h_full overflow_y_scroll` | — | `px_3 py_1`(12/4) | `app_root.rs:8858-8870` |
| 设置底栏 | `flex_shrink_0`，`pt 4` + 上边框 1px | — | 提示 11px | `app_root.rs:8873-8885` |

### 5.9 正文右键菜单（编辑器，非侧栏）

| 属性 | 值 | 出处 |
| --- | --- | --- |
| 面板宽 | **148** | `editor/theme.rs:254` |
| 外层 | `p 4`、`gap 2`、底 `object_toolbar_bg`、1px `object_toolbar_border`、`rounded 8`、`overflow_hidden` | `view.rs:10463-10470` |
| 内层 | `p 4`、`gap 2` | `view.rs:10342-10345` |
| 菜单项 | 高 **24**、`px 8`、`rounded 4`、13px、hover `sidebar_selected_bg` | `view.rs:10344-10354`（各行同构，见 `:10319`、`:10335`、`:10418`） |
| 分组标题（「插入」） | 高 **18**、`px 8`、11px | `view.rs:10394-10400` |
| 分隔线 | 高 1、`mx 4`、色 `object_toolbar_border` | `view.rs:10360-10363` |
| 总高公式 | `2×4 + 2×4 + rows×24 + headers×18 + seps×1 + gaps×2` | `view.rs:10259-10267` |

---

## 6. 可见文案（i18n key → 中文）

来源：`crates/i18n/src/catalog.rs`（`ZH_CN` 静态表）；消息 id 常量在 `crates/i18n/src/msg.rs`；业务代码通过 `crates/app/src/ui_text.rs` 调 `t(key)`。默认语言 `Locale::ZhCn`（`locale.rs:16-17`）。

### 6.1 `sidebar.*`

| key | 中文 |
| --- | --- |
| `sidebar.notes` | 笔记 |
| `sidebar.new_note` | ＋ 笔记 |
| `sidebar.new_folder` | ＋ 文件夹 |
| `sidebar.new_base` | ＋ 数据库 |
| `sidebar.export` | 导出 |
| `sidebar.exporting` | 导出中… |
| `sidebar.graph` | 图谱 |
| `sidebar.settings` | ⚙ 设置 |
| `sidebar.new_drawing` | 画布 |
| `sidebar.sort.title` | 排序 |
| `sidebar.sort.name_asc` | 文件名 A-Z |
| `sidebar.sort.name_desc` | 文件名 Z-A |
| `sidebar.sort.updated_newest` | 修改时间 新→旧 |
| `sidebar.sort.updated_oldest` | 修改时间 旧→新 |
| `sidebar.sort.created_newest` | 创建时间 新→旧 |
| `sidebar.sort.created_oldest` | 创建时间 旧→新 |
| `sidebar.ribbon.daily` | 今日日记 |
| `sidebar.ribbon.template` | 从模板新建 |
| `sidebar.ribbon.graph` | 图谱 |
| `sidebar.ribbon.search` | 搜索（Ctrl+K） |
| `sidebar.menu.rename` | 重命名 |
| `sidebar.menu.new_note` | 新建笔记 |
| `sidebar.menu.new_folder` | 新建文件夹 |
| `sidebar.menu.delete` | 删除 |
| `sidebar.menu.confirm_delete` | 确认删除 |
| `sidebar.menu.confirm_delete_folder` | 确认删除文件夹 |
| `sidebar.backlinks.one/other` | 反向链接 {count} |
| `sidebar.backlinks_empty` | 没有反向链接 |

出处：`catalog.rs:511-568`。

### 6.2 `status.*` 与空态

| key | 中文 |
| --- | --- |
| `status.backlinks.one/other` | 反向链接 {count} |
| `status.sync` | 同步：{status} |
| `status.sync_attention` | 同步：需处理 |
| `editor.empty.no_note` | 没有打开的笔记（从左侧选一篇） |
| `local.mode_notice` | 本地模式：不同步 |
| `settings.nav.title` | 设置 |
| `trash.panel_title` | 回收站 |

出处：`catalog.rs:867-870`、`:698`、`:993`、`:42`、`:856`。

### 6.3 编辑器内固定文案（画正文时需要）

| key | 中文 |
| --- | --- |
| `editor.image.loading` | 图片加载中… |
| `editor.image.missing` | 图片缺失或待同步 |
| `editor.image.failed` | 图片无法预览 |
| `editor.mermaid.waiting` | 等待光标移出后渲染… |
| `editor.mermaid.loading` | Mermaid 渲染中… |
| `editor.mermaid.failed` | Mermaid 渲染失败 |
| `editor.canvas.loading` | 画布预览加载中… |
| `editor.canvas.missing` | 画布笔记不存在 |
| `editor.canvas.failed` | 画布预览失败 |
| `editor.table.insert_row` / `insert_column` | + 行 / + 列 |
| `editor.table.add_row` / `add_column` | 加行 / 加列 |
| `editor.table.delete_row` / `delete_column` | 删除行 / 删除列 |
| `editor.menu.insert` | 插入 |
| `editor.menu.table` | 表格 |
| `editor.menu.cut` / `copy` / `paste` / `select_all` | 剪切 / 复制 / 粘贴 / 全选 |
| `editor.menu.open_link` / `copy_link` / `copy_markdown` | 打开链接 / 复制链接 / 复制 Markdown |
| `editor.wiki_suggestions.heading/block/alias` | # 可以链接到标题 / ^ 链接文本块 / \| 指定显示的文本 |
| `search.placeholder` | 搜索笔记… |
| `search.count.one/other` | {count} 条结果 |
| `search.count.empty` | 没有匹配的笔记 |
| `search.fold.expand` / `collapse` | 展开 / 收起 |
| `search.hits.one/other` | {count} 处命中 |
| `search.toggle.whole_word` | 整词 |

出处：`catalog.rs:615-700`、`:1063-1083`。

### 6.4 新建默认名（非 i18n，硬编码常量）

| 用途 | 字符串 | 出处 |
| --- | --- | --- |
| 新建笔记 | `未命名笔记`（重名时 `未命名笔记 2`…） | `shell.rs:94`、`:13812-13826` |
| 新建文件夹 | `未命名文件夹` | `shell.rs:101` |
| 新建画布 | `未命名画布` | `shell.rs:103` |
| 新建 `.base` | 主干 `未命名` + `.base` | `shell.rs:96`、`:98-99` |

---

## 7. 演示库播种数据（`crates/app/src/dev_vault.rs`）

| 常量 | 确切字符串 | 出处 |
| --- | --- | --- |
| `DEMO_TITLE` | `menghunote · dev 演示笔记` | `dev_vault.rs:45` |
| `DEMO_FOLDER_TITLE` | `示例目录` | `dev_vault.rs:47` |
| `DEMO_SECOND_TITLE` | `目录里的第二篇` | `dev_vault.rs:49` |
| `NFD_FIXTURE` | `中😀e\u{301}` | `dev_vault.rs:56` |
| `LONG_LINE_CHARS` | 5000 | `dev_vault.rs:58` |
| 超长行单元 | `menghunote软折行 ` 重复到 5000 scalar | `dev_vault.rs:214-226` |

结构：根级笔记 1 篇 + 根级目录 1 个 + 目录内笔记 1 篇（`dev_vault.rs:8-20`、`:246-283`）。

**演示正文前 10 行**（`demo_markdown()`，`dev_vault.rs:155-187`，逐字节；空行也占一行）：

````text
# menghunote · dev 演示笔记
（空行）
## 二级标题
（空行）
### 三级标题
（空行）
```
fn main() {
    println!("code block");
}
````

（行号：1 标题、2 空、3 H2、4 空、5 H3、6 空、7 三个反引号开围栏、8 `fn main() {`、9 `    println!("code block");`、10 `}`；第 11 行是三个反引号的闭围栏，第 12 行空行。）

即拼接顺序为：`"# menghunote · dev 演示笔记\n\n"`、`"## 二级标题\n\n"`、`"### 三级标题\n\n"`、``"```\nfn main() {\n    println!(\"code block\");\n}\n```\n\n"``；第 12 行起是 `普通一行，没有标记。`、`` **粗体** 与 `代码` 与 # 井号。 ``、`*斜体* 与 ~~删除~~ 与 [链接](https://example.com)。` 等（`dev_vault.rs:162-186`）。

> 第二篇正文（`second_note_markdown()`，`dev_vault.rs:189-197`）：`# 目录里的第二篇\n\n这篇在「示例目录」下面，侧栏里应该缩进一层。\n\n点侧栏第一篇再点回来，应能看到两次 \`关闭排空\` 日志。\n`

> **注意**：产品默认构建（`sync-ui`）启动的是 `AppRoot` 向导，不是 dev vault；dev vault 只在 `--no-default-features`（或 `--dev-sync` 未启用时的旧路径）里播种。手册若要画「有内容的侧栏」，直接用上面 3 个标题即可。

---

## 8. 快捷键

来源：`crates/app/src/shortcuts.rs`（唯一来源，本机 `shortcuts.json` 可改绑）。命令顺序 = 运行时匹配优先级（先命中先处理）。

| 命令（stable key） | 默认组合 | i18n 名称（key → 中文） | 出处 |
| --- | --- | --- | --- |
| `search` | `Ctrl+K`、`Ctrl+F`（双默认别名） | `settings.shortcuts.command.search` → 搜索 | `shortcuts.rs:140`；`catalog.rs:84` |
| `rename_note` | `F2` | `settings.shortcuts.command.rename_note` → 重命名笔记 | `shortcuts.rs:141`；`catalog.rs:83` |
| `format_bold` | `Ctrl+B` | `settings.shortcuts.command.format_bold` → 加粗 | `shortcuts.rs:142`；`catalog.rs:79` |
| `format_italic` | `Ctrl+I` | `settings.shortcuts.command.format_italic` → 斜体 | `shortcuts.rs:143`；`catalog.rs:80` |
| `new_note` | `Ctrl+N` | `settings.shortcuts.command.new_note` → 新建笔记 | `shortcuts.rs:144`；`catalog.rs:81` |
| `toggle_graph` | `Ctrl+G` | `settings.shortcuts.command.toggle_graph` → 打开图谱 | `shortcuts.rs:145`；`catalog.rs:85` |
| `open_settings` | `Ctrl+,` | `settings.shortcuts.command.open_settings` → 打开设置 | `shortcuts.rs:146`；`catalog.rs:82` |

补充事实：

- **保存快捷键：未找到**（`grep -rn "Ctrl+S\|ctrl-s" crates/app/src` 无命中）；应用是自动保存/自动落库模型，快捷键表里没有"保存"命令。
- 其它编辑器内按键（`Esc`、`Enter`、`Tab`、方向键、`Ctrl+Z/Y` 撤销重做等）**不在 shortcuts 表里**，是编辑器硬编码语义，不进设置页，也无法改绑。
- 冲突只红标提醒，不禁止保存；运行时按 `CommandId::ALL` 顺序匹配（注释里写的顺序与 `ALL` 定义一致：搜索→重命名→粗体→斜体→新建笔记→图谱→打开设置；文档头表格与 `ALL` 顺序有个别出入，以 `ALL` 为准，`shortcuts.rs:107-115`）。
- 录制规则：必须 `Ctrl/Cmd/Alt + 键` 或 `F1–F24`（`shortcuts.rs` 模块头注释）。

---

## 9. 不确定 / 需要真机才能确认的点

| # | 事项 | 现状 / 已知 | 需要什么才能定 |
| --- | --- | --- | --- |
| 1 | **窗口尺寸 1280×800** | 代码默认 **1024×768**，且 `min(0.82 × 屏幕可见区)` 夹取（`main.rs:351-362`）；仓库里没有任何 1280×800 | 若手册统一用 1280×800，请在文档里声明"参考画布"；或真机 `SetWindowPos` 到 1280×800 截图核对 |
| 2 | 字体度量（字宽/基线） | 只有字号和行盒公式；`Microsoft YaHei UI` 的真实 advance/ ascent 在 headless 环境拿不到 | Windows 真机 + 同一字体实测；SVG 里建议用 `<text>` + `dominant-baseline="central"` 近似居中 |
| 3 | 行盒内文本的垂直位置 | 普通 div 文本是 `items_center` 或默认 flex-start + 行盒 1.618×；代码没有专门 baseline 调整 | 真机像素截图（尤其 28px 标题在 48px 行里的上下留白） |
| 4 | CJK 回退行为 | 代码未设 `font_fallbacks`，靠 GPUI 平台字体库；`Consolas` 无 CJK 字形 | Linux/Windows 真机：代码块里出现中文时的回退字体与宽度 |
| 5 | 侧栏行内重命名输入框的确切高度 | RenameInput 的 `request_layout` 高度按 `relative(0.0)`（非大标题）→ bounds 由父级 flex 决定；实际视觉高度取决于所在行的 24px | 真机截图（是否正好 24，或内缩 1px 后 22） |
| 6 | 右键菜单**圆角** | 侧栏右键菜单**没有** `rounded_*`（代码如此），但排序菜单/搜索面板/设置面板都有 4/6 | 真机确认"看起来是直角"是否符合预期（可能是遗漏而非设计） |
| 7 | 菜单表头实际高度 | 几何估算用常量 24（`MENU_HEADER_HEIGHT`），但渲染是 `px_2 + pb_1 + 11px 行盒(18)` ≈ 22 | 真机量一下 22 vs 24 的偏差（影响菜单总高 140/114） |
| 8 | 底部动作行高度 | 常量注释写 32，实际 = 5+5+19.4+2 ≈ 31.4；行内两个按钮高度由文本行盒决定 | 真机量 |
| 9 | 状态栏右侧是否有分隔 | 代码里没有竖线，只靠 `gap_2`；视觉上是否可分辨要看真机 | 真机截图 |
| 10 | 「字数统计」段 | **代码里不存在**（状态栏只有 vault 标签 / 反向链接 / 同步状态 / 画布按钮） | 若手册需要，属于新增功能，需产品确认 |
| 11 | 侧栏 hover | 行**没有** hover 反馈（不是遗漏在绘制层，而是行元素上就没写 hover） | 产品确认是否要画成"有 hover"的示意图 |
| 12 | 紧凑布局（宽 < 720） | `COMPACT_BREAKPOINT = 720`（`shell.rs:169`）：ribbon+侧栏收进 296 宽抽屉，顶部多 36 高开关条 | 手册若不含窄屏可忽略；含则需真机 |
| 13 | 触摸平台（Android）尺寸 | `touch_dimension()` 在 Android 上把行高 24→36、菜单项 26→36、ribbon 按钮 30→40、抽屉 296→360、顶栏 36→44（`shell.rs:203-217`） | 只在 Android 构建生效，桌面手册不用 |
| 14 | 主题为「跟随系统」时的实际色 | 默认 `System`，无窗口时解析浅色；真机若系统深色则启动即深色 | 决定手册画浅色还是双色版：建议浅色为主（首版逐色与迁移前一致） |
| 15 | 笔记头部的 `←/→` 历史按钮 | 只在 `history.len() > 1` 时可用（禁用态 `text_disabled`、无 hover） | 手册里画启用还是禁用态需自定 |
| 16 | 属性（frontmatter）面板 | 有 frontmatter 时 `EditorView` 正文上方会挂属性面板（`view.rs:10997`），高度由 `properties_inset()` 按属性条数算（`view.rs:6312-6324`），会把正文起点下推 | 若要画，必须真机测；建议手册用"无 frontmatter"的笔记 |

---

## 10. 一页速查（贴给实现者）

```
窗口: 1280×800 参考 (代码默认 1024×768, 82% 夹取)
状态栏 24 | ribbon 44 | 侧栏 220 | 主区 = 剩余
侧栏: 表头 28 (px8, 12px) → 动作行 31 (px8/py4/gap8, 4×h22 12px, 下边框1) → 行 24 (pl 10+16d, pr8, 13px)
笔记头 93 = 8 + 28(路径 12px) + 48(标题 28px BOLD) + 8 + 1
正文: PAD_X 14 / PAD_Y 8 → 15px / 行高 22 / 无最大宽度
状态栏 11px px8 gap8, 上边框1
动作行: left 52 / bottom 30 / w 196 / h≈31.4, 切换器 flex_1 + 设置 64
右键菜单 148 宽, 项 h26 px8 12px, 表头 11px, 高 = 24+26n+12, 直角, 1px 边框, shadow_md
菜单/面板底 = surface, 边框 = sidebar_border(1px), 选中 = sidebar_selected_bg, 当前笔记 = selection_bg
圆角: 4 (sm) / 6 (md) / 8 (lg)；侧栏行与右键菜单 0
排版: 行盒 = 1.618×字号（编辑器正文/代码固定 22，标题 round(1.5×字号)）
字体: Microsoft YaHei UI / 等宽 Consolas
```
