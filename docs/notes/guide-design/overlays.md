# 覆盖层 / 二级界面：设计参数参考（SVG 用户手册用）

> 调研任务：为 `crates/guide`（纯 Rust SVG 手册生成器）提供"按真实 UI 复刻"的设计参数。
> 代码基线：`main`（2026-12-06，`version = "0.3.0"`）。**只读调研**：未改任何代码、未跑 cargo；
> 所有数值直接来自源码，推导值会标「计算值」。
>
> 本文只覆盖**覆盖层/二级界面**；侧栏、ribbon、编辑器、底栏只在「入口」处引用骨架尺寸。

---

## 0. 通用约定

### 0.1 单位

- 全部数值是 GPUI **逻辑像素**（窗口缩放在窗口层处理，这里不涉及 DPI）。
- 代码里的 `p_3` / `gap_2` / `rounded_sm` 是 tailwind 风格工具类，经 `rems()` 按 **16px/rem** 换算；下表是本文用到的全部换算（来源：`gpui-pre-macros-0.3.15/src/styles.rs` 的 `box_style_suffixes()` / `corner_suffixes()`）。

| 工具类 | px | 工具类 | px |
| --- | --- | --- | --- |
| `p_1` / `py_1` / `px_1` / `gap_1` / `mt_1` / `my_1` | 4 | `p_2` / `py_2` / `px_2` / `gap_2` | 8 |
| `p_3` / `px_3` / `gap_3` | 12 | `p_4` | 16 |
| `rounded_sm` | 4 | `rounded_md` | 6 |
| `rounded_lg` | 8 | `rounded_full` | 9999 |
| `shadow_lg` | 双层：`(0,10) blur 15 spread -3 α.10` + `(0,4) blur 6 spread -4 α.10` | — | — |

- 代码里也直接写 `px(...)`；两种写法都在下面的布局树里换算成 px。
- `relative(0.92)` 一类是**相对父容器**的比例，不能当固定 px 用。

### 0.2 文本行高（容器高度估算用）

UI 文本只设 `text_size`，没有设行高 → 用 GPUI 默认 `TextStyle::line_height = phi()`，
即 **行盒高 = round(字号 × 1.618)**（`gpui-pre/src/style.rs:485`、`geometry.rs:3821`）。

| 字号 | 行盒高（计算值） | 出现处 |
| --- | --- | --- |
| 9px | 15 | 日记预设的「推荐」小字 |
| 10px | 16 | 设备行短 id、模板路径、选择器 hint |
| 11px | 18 | 绝大多数次要行/状态行 |
| 12px | 19 | 搜索命中行、设置正文、按钮 |
| 13px | 21 | 图谱标题、历史标题、分区标题 |
| 14px | 23 | 搜索分组标题 |
| 20px | 32 | 设置页标题、附件窗口标题 |
| 15px | 24 | 搜索输入框（另用固定行高 22，见 §1） |

### 0.3 颜色 token 对照（只写 token 名，不写 hex）

绘制代码通过 `editor/theme.rs` 的包装函数读 `Theme` 字段（`crate::theme::current_theme()`）。
下表是**本文出现的全部 token**：

| 绘制函数 | `Theme` 字段 | 语义 / 本文用途 |
| --- | --- | --- |
| `overlay_scrim()` | `overlay_scrim` | 常规覆盖层遮罩（搜索/图谱/设置/回收站/模板/历史/附件/管理仓库） |
| `overlay_scrim_soft()` | `overlay_scrim_soft` | **AppShell 旧设置卡片**的浅遮罩 |
| `image_overlay_bg()` | `image_overlay_bg` | 附件图片预览遮罩 |
| `menu_bg()` | `surface` | 浮层面板/弹层/输入框表面色（设置卡片、搜索面板、模板选择器） |
| `sidebar_bg()` | `sidebar_bg` | AppShell 旧设置卡片底色、ribbon/侧栏底色 |
| `sidebar_border()` | `sidebar_border` | 浮层边框、分隔线、表头线 |
| `window_bg()` | `window_bg` | 附件行底色、历史预览框底色、窗口底色 |
| `status_bar_bg()` | `status_bar_bg` | 同步面板底色、底栏底色 |
| `text_color()` | `text` | 主文字 |
| `status_bar_text()` | `status_bar_text` | 次要文字/占位/hint/未选中标题 |
| `disabled_text()` | `text_disabled` | 禁用文字（历史前进/后退等，覆盖层内少用） |
| `danger_text()` | `danger` | 移除设备、彻底删除（二次确认态）、加载失败、DEV 标 |
| `link_color()` | `link` | 设置导航选中项、录制提示、日记「当前」标记 |
| `caret_color()` | `caret` | 提示行（导入提示/DEV 提示/同步提示）、图片预览 |
| `search_warn_text()` | `warning` | 搜索失败/降级、未引用附件状态 |
| `search_highlight_bg()` / `search_highlight_text()` | `search_highlight_bg` / `search_highlight_text` | 搜索命中片段 |
| `search_progress_track()` / `search_progress_fill()` | `search_progress_track` / `search_progress_fill` | 搜索进度条 |
| `search_group_selected()` | `search_group_selected` | 搜索当前选中分组底色 |
| `search_toggle_active()` / `search_toggle_active_text()` | `accent` / `on_accent` | 搜索开关开态、主题/语言/保留策略的选中按钮、插件开关轨道 |
| `input_bg()` / `input_border()` | `input_bg` / `input_border` | 输入框、未选中胶囊按钮、开关关态轨道 |
| `input_selection()` / `input_caret()` | `input_selection` / `input_caret` | 搜索框选区/光标 |
| `sidebar_selected_bg()` | `sidebar_selected_bg` | 行 hover / 选中、导航选中底色 |
| `graph_backdrop()` | `graph_backdrop` | 图谱全屏底 |
| `graph_toolbar_bg()` | `graph_toolbar_bg` | 图谱 header/filter 底、未选中 chip 底 |
| `graph_node_bg` / `graph_node_border` | `graph_node_bg` / `graph_node_border` | 节点圆点 |
| `graph_node_active_bg` / `graph_node_active_text` | 同名字段 | 悬停/搜索选中节点、chip 选中态、图谱主按钮 |
| `graph_node_dim_bg` / `graph_node_dim_border` | 同名字段 | 悬停时无关节点、未解析占位 |
| `graph_label_text()` | `graph_label_text` | 节点标签 |
| `graph_edge()` / `graph_edge_active()` / `graph_edge_dim()` | 同名字段 | 普通边 / 高亮边+箭头 / 压暗边+虚线占位 |

> token 的浅色/深色具体值在 `crates/app/src/theme.rs`（`LIGHT` / `DARK`）；本文按任务要求不复述 hex。

### 0.4 覆盖层堆叠顺序（同开时的绘制次序）

`AppShell::render` 根节点子元素顺序（`shell.rs:13600` 附近）：

```
content < status_bar < drawer < sort_menu < 右键菜单 < search < settings(AppShell) <
daily_template_picker < template_picker < graph < history < trash
```

`AppRoot::render` 在 `AppShell` 之上再叠加（`app_root.rs:6360` 附近）：

```
body(=AppShell...) < vault_manager < settings(AppRoot) < daily_template_picker <
sync_log < attachment_list（attachment_preview 在 attachment_list 内部再叠一层）
```

实践约束：搜索/图谱/设置/模板/历史/回收站**互斥**（打开时 `shortcuts_blocked` 会挡掉其它快捷键），
所以手册里通常一次只画一层；需要叠画时按上面顺序。

### 0.5 入口骨架尺寸（只用于把覆盖层摆到正确位置）

| 常量 | 值 | 位置 |
| --- | --- | --- |
| `RIBBON_WIDTH` | 44 | `shell.rs:191` |
| `SIDEBAR_WIDTH` | 220 | `shell.rs:165` |
| `STATUS_BAR_HEIGHT` | 24 | `shell.rs:186` |
| ribbon 图标键盘 `RIBBON_BUTTON_SIZE` / 图标 `RIBBON_ICON_SIZE` | 30 / 18 | `shell.rs:193-195` |
| 侧栏标题行高 / 侧栏动作按钮高 | 28 / 22 | `render_sidebar` |
| 设置紧凑入口宽（`app-root-settings`） | 64（高约 31.5，含 1px 边框） | `app_root.rs:7032` |
| 底部动作行底边距 / 行高 / 间隙 | 30 / 32 / 6 | `app_root.rs:7028-7034` |

> 建议（非代码事实）：手册画布取 **1280×800** 逻辑 px，则侧栏 220、ribbon 44、底栏 24，
> 覆盖层按"全窗口 inset 0"计算最简单。

---

## 1. 全局搜索覆盖层（`search_overlay.rs` / `search_input.rs` / `search_service.rs`）

### 1.1 入口

| 方式 | 说明 | selector |
| --- | --- | --- |
| `Ctrl+K` / `Ctrl+F` | `CommandId::Search` 的两个默认别名（`shortcuts.rs:12,139`），设置页可改绑 | — |
| ribbon 搜索按钮 | 只有图标（tooltip「搜索（Ctrl+K）」），位于 ribbon 最底 | `ribbon-search` |
| 打开后 | 创建即抢焦点到输入框；输入框再抛 `Esc` 关闭、`↑/↓` 移动、`Enter` 打开 | `search-overlay` / `search-input` / `search-results` |

开发开关（非产品路径）：`MENGHUNOTE_SEARCH_ON_START` 启动自动打开；`MENGHUNOTE_SEARCH_QUERY=…` 预填查询。

### 1.2 尺寸总表

| 元素 | 尺寸 / 位置 | 来源 |
| --- | --- | --- |
| 遮罩（根） | `absolute inset 0`，`bg overlay_scrim`，`pt 96`，水平居中，顶对齐 | `search_overlay.rs:741-751` |
| 面板 | 宽 **560**；高自适应（无固定高）；`p 12`，`gap 8`，`rounded_md`=6，`border 1`，`shadow_lg`，`bg surface` | `:800-810` |
| 输入框外框 | 全宽，`px 8`，`border 1`（`input_border`），`bg input_bg`，`rounded_sm`=4；无上下 padding | `:818-826` |
| 输入框本体 | 高 **28**；正文 15px / 行高 22；占位文字也 15px；光标宽 2；文字/光标起点 = 输入框 bounds.x + 14（`PAD_X`；外框另有 8px padding，故距外框左边 22） | `search_input.rs:324-342, 410-441` |
| 选择开关行 | 行高 22 → 高 **22**（按钮 `px 8`，`rounded_sm`，12px 文字，1px 边框） | `search_overlay.rs:656-711` |
| 状态行 | 12px（行盒 19）；进度条高 **4**，`rounded_full`，全宽 | `:605-653` |
| 错误行 | 12px，`search_warn_text` | `:830-837` |
| 结果区 | 高 **320**，`overflow_y_scroll`，`gap 8` | `:846-854` |
| 结果分组卡片 | `px 12` / `py 8`，`rounded_sm`，`gap 4`；选中时整卡 `bg search_group_selected` | `:541-551` |
| 分组标题行 | 标题 14px（行盒 23）；右侧「N 处命中」11px + 展开/收起 11px，`gap 8` | `:489-522` |
| 命中行 | 无固定行高；12px 单行省略（行盒 19），高亮片段 `search_highlight_bg` / `search_highlight_text` | `:571-590` |
| 折叠提示 | 11px，`status_bar_text` | `:593-600` |
| 默认结果上限 | `DEFAULT_LIMIT = 20` 个分组；debounce 180ms；UI 轮询 50ms | `search_service.rs:27-36` |
| 折叠行数 | `COLLAPSED_LINES = 3` | `search_overlay.rs:174` |

面板总高（无错误时，计算值）：`24(p) + 30(输入外框 28+2) + 8 + 22 + 8 + 19 + 8 + 320 + 2(边框) ≈ 441px`。
搜索框文字相对**输入框 bounds** 左缩进 14（`editor::theme::PAD_X`；连同外框 8px padding，距外框左边 22）；候选窗按输入框下方定位。

### 1.3 布局树

```
search-overlay (inset 0, bg=overlay_scrim, pt=96, flex-col? 否：items_start + justify_center)
└─ panel (w=560, p=12, gap=8, r=6, border=1 sidebar_border, bg=surface, shadow_lg)
   ├─ input-frame (px=8, border=1 input_border, bg=input_bg, r=4)
   │  └─ search-input (h=28; 15px 文字；空文本时显示占位 15px；caret 2×22)
   ├─ toggles (row, gap=8)
   │  ├─ Aa   (h=22, px=8, r=4, 12px)  开=accent/on_accent，关=input_bg/input_border
   │  └─ 整词 (h=22, px=8, r=4, 12px)  同上
   ├─ status-line (12px；就绪=「N 条结果」/「没有匹配的笔记」)
   │  或 progress (label 12px + 轨道 h=4, 填充按百分比/不确定态 35%)
   ├─ [error] (12px, warning)
   └─ results (h=320, gap=8, overflow-y)
      └─ group-card (px=12, py=8, gap=4, r=4, [bg=search_group_selected])
         ├─ header (row, justify-between, gap=8)
         │  ├─ title 14px（**未显式设色**，见 §1.6）
         │  └─ right (gap=8): 「N 处命中」11px(muted) + 「展开/收起」11px(accent)
         ├─ body (gap=4) × 1..3 行（展开=全部）
         │  └─ snippet (12px, nowrap, overflow hidden；命中段加底色)
         └─ [hint] 11px(muted)「还有 N 行，点标题展开」
```

### 1.4 文案（i18n key → 中文）

| key | 中文（zh-CN） | 用在哪 |
| --- | --- | --- |
| `search.placeholder` | 搜索笔记… | 输入框占位 |
| `search.count.empty` | 没有匹配的笔记 | 就绪且 0 条 |
| `search.count.one` / `search.count.other` | {count} 条结果 | 就绪且 ≥1 |
| `search.hits.one` / `search.hits.other` | {count} 处命中 | 分组标题右侧 |
| `search.fold.expand` / `search.fold.collapse` | 展开 / 收起 | 分组标题右侧 |
| `search.collapsed_hint.one` / `.other` | 还有 {count} 行，点标题展开 | 折叠且有隐藏行 |
| `search.toggle.whole_word` | 整词 | 第二个开关；第一个开关字面量 `Aa` |
| `search.phase.materialize` | 补齐正文 | 进度阶段 |
| `search.phase.index` | 建立索引 | 进度阶段 |
| `search.status.preparing` | 索引准备中… | 启动对账 |
| `search.status.progress` | {phase} {done}/{total} | 确定进度 |
| `search.status.progress_percent` | {label}（{percent}%） | 确定进度（覆盖上一条的前缀） |
| `search.status.progress_unknown` | {phase}… | 总量未知（不显示 0%） |
| `search.status.degraded` | 索引降级：{reason} | 降级 |
| 无 key（`SearchStatus::Failed(message)` 原文直出） | 后台失败字符串 | 失败行 |

状态行优先级：失败 > 降级 > 构建中 > 结果总数（`status_line_for`）。

### 1.5 颜色

`overlay_scrim` / `surface`(menu_bg) / `sidebar_border` / `input_bg` / `input_border` /
`search_toggle_active`(accent) / `search_toggle_active_text`(on_accent) /
`search_highlight_bg` / `search_highlight_text` / `search_progress_track` / `search_progress_fill` /
`search_group_selected` / `warning` / `status_bar_text` / `input_selection` / `input_caret`。

### 1.6 未找到 / 注意

- **未找到**：浮层内没有任何快捷键提示文案（`Esc` / `↑↓` / `Enter` 无文字提示；只有 ribbon tooltip 的「搜索（Ctrl+K）」）。
  搜索范围内没有 `search.*hint` 键。
- **未找到**：浮层没有关闭按钮（只能 `Esc` / 点遮罩 / 打开结果后自动关）。
- **空态文案是空串**：`search-overlay` 在 0 结果时插入的 `search-empty` 节点文本为 `""`（`search_overlay.rs:855-863`）；
  用户真正看到的「没有匹配的笔记」来自**状态行**。手册空态应画状态行，而不是另造一句空态。
- 分组标题 14px **未设 `text_color`**（无 token），会落 GPUI 默认文字色；画手册时建议用 `text` 并在实现里注明。
- 命中行/分组卡没有固定行高，只有内边距；两者高度随分组行数变化（1–3 行折叠 / 全部展开）。

---

## 2. 关系图谱（`graph.rs` + `shell.rs::render_graph`）

### 2.1 入口

| 方式 | 说明 | selector |
| --- | --- | --- |
| `Ctrl+G` | `CommandId::ToggleGraph` | — |
| ribbon 图谱按钮 | tooltip「图谱」 | `ribbon-graph`（外层兼容 `sidebar-graph`） |
| 关闭 | `Esc`（输入法组合中不关）、header 右侧「关闭」按钮；**点节点 / 搜索 Enter** 会先关图谱再打开该笔记（被动关闭路径） | `graph-overlay` |

### 2.2 尺寸总表

| 元素 | 尺寸 / 位置 | 来源 |
| --- | --- | --- |
| 覆盖层 | `absolute inset 0`，全屏，`occlude`；无遮罩色（背景由 stage 提供） | `shell.rs:8796` |
| 画布 stage | `absolute inset 0`，`bg graph_backdrop` | `:8365-8372` |
| header | 高 **40**，`px 12`，`gap 8`，`bg graph_toolbar_bg`，下边框 1px `sidebar_border` | `:8461-8476`；常量 `shell.rs:235` |
| 标题 | 13px，`text` | `:8496-8501` |
| 统计行 | 11px，`status_bar_text`，单行省略 | `:8502-8513` |
| 范围 chip（局部/全库） | 高 **20**，`px 8`，`rounded_sm`，11px，`gap 4` | `graph_chip` `:13732` |
| 深度 chip（1/2/3，仅局部） | 同上 20 高 | `:8570-8585` |
| 搜索框容器 | **168 × 28**（无内边距；内部自绘输入的文字起点距容器左 14，`PAD_X`） | 常量 `:241`；`:8586-8602` |
| 复位/关闭按钮 | 高 **24**，`px 12`，`rounded_sm`，12px；关闭=主按钮（accent 底/白字），复位=表面色+1px 边框 | `graph_button` `:13690-13720` |
| filter bar | 高 **32**，位置 `top 40`，`px 12`，`gap 8`，`bg graph_toolbar_bg`，下边框 1px | `:8621-8643`；常量 `:239` |
| filter 标签 | 11px，`status_bar_text`；竖分隔 `1 × 16` | `:8645-8700` |
| folder chip 上限 / tag chip 上限 | 8 / 6；超出显示 `+N` | 常量 `:243-245` |
| 空态 | 全屏 `inset 0` 居中，13px，`status_bar_text` | `:8768-8782` |
| 节点圆点 | 直径 = `2 × radius`；`radius = clamp(9 × zoom, 3, 26)`；默认 zoom=1 → **18** | `graph.rs:74,1134-1137` |
| 节点标签盒 | 宽 **116**（固定），`mt 2`，11px，居中单行省略 | `shell.rs:233` |
| 节点盒定位 | `left = cx − 58`，`top = cy − radius` | `:8317-8322` |
| 未解析占位（ghost） | 直径 = `2 × radius × 0.7`（默认 12.6），1px 虚线圆 | `graph.rs:78`；`shell.rs:8246-8253` |
| 边宽 | 普通 1.0（zoom<0.3 时 0.5）；高亮 **1.8**；占位虚线 1.0 + dash 4/3 | `graph.rs:421-425`；`shell.rs:8412-8425` |
| 方向箭头 | 线宽 1.2，翼长 7，翼夹角 25°，离圆心 `radius+2` | `graph.rs:110-112`；`shell.rs:8215` |
| 缩放范围 | 0.2–3.0；滚轮灵敏度 0.0015，单次因子 0.5–2.0；拖拽阈值 4；自适应边距 72 | `graph.rs:82-90` |
| 节点/边上限 / 局部深度 | 800 / 3000；1–3（默认 2） | `graph.rs:60-68` |

### 2.3 LOD（低缩放降级）

| 阈值 | 行为 |
| --- | --- |
| `LABEL_ZOOM_THRESHOLD = 0.55` | `zoom ≥ 0.55` 才画节点标签 |
| `ARROW_ZOOM_THRESHOLD = 0.45` | `zoom ≥ 0.45` 且用户开「方向」才画箭头 |
| `THIN_EDGE_ZOOM_THRESHOLD = 0.3` | `zoom < 0.3` 边宽 0.5，否则 1.0 |

### 2.4 布局树

```
graph-overlay (inset 0; 无背景)
├─ canvas stage (inset 0, bg=graph_backdrop)
│  ├─ edges (paint_path; 1.0/0.5; active 1.8 accent)
│  ├─ ghost edges (dash 4/3, graph_edge_dim)
│  ├─ arrows (1.2, graph_edge_active)
│  ├─ ghost layer (inset 0, overflow hidden)
│  │  └─ ghost (w=116 居中; 圆 d≈12.6 虚线 + 可选 11px 标签)
│  └─ node layer (inset 0, overflow hidden)
│     └─ node (left=cx-58, top=cy-radius, w=116, flex-col center)
│        ├─ dot (d=2r, r=9·zoom∈[3,26], border 1)
│        └─ [label] (w=116, mt=2, 11px, 居中, 省略)
├─ graph-header (top 0, h=40, px=12, row justify-between, gap=8)
│  ├─ left (gap=8): 标题 13px + 统计 11px(省略)
│  ├─ 范围 chips (h=20, gap=4): 局部 | 全库
│  ├─ [深度 chips] (h=20, gap=4): 1 | 2 | 3   （仅局部图）
│  ├─ graph-search (w=168,h=28)
│  └─ right (gap=8): 复位(h=24) | 关闭(h=24 主色)
├─ graph-filters (top=40, h=32, px=12, row, gap=8)
│  ├─ 「文件夹」11px + 「全部」chip + folder chips(≤8) + [+N]
│  ├─ divider 1×16
│  ├─ 「标签」11px + 「全部」chip + tag chips(≤6)；无标签时「无标签」(dim)
│  ├─ divider 1×16
│  └─ 「未解析」chip + 「方向」chip
└─ [empty] (inset 0 居中, 13px)  → 文案见 §2.5
```

### 2.5 文案

| key | 中文 |
| --- | --- |
| `graph.title` | 图谱 |
| `graph.scope.local` / `graph.scope.full` | 局部 / 全库 |
| `graph.filter.folder` / `graph.filter.tags` / `graph.filter.all` | 文件夹 / 标签 / 全部 |
| `graph.filter.no_tags` | 无标签 |
| `graph.filter.unresolved` / `graph.filter.arrows` | 未解析 / 方向 |
| `graph.reset` / `graph.close` | 复位 / 关闭 |
| `graph.hint.empty` | 图谱是空的：先写一篇笔记，再用 [[双链]] 连起来 |
| `graph.hint.empty_filtered` | 当前过滤下没有可显示的节点（整库 {count} 篇） |
| `graph.hint.scope_local` | 局部 {depth} 跳 · 节点 {nodes} · 边 {edges} · 未解析 {unresolved} |
| `graph.hint.scope_full` | 全库 · 节点 {nodes} · 边 {edges} · 未解析 {unresolved} |
| `graph.hint.self_links` | · 自环 {count}（不画） |
| `graph.hint.dangling` | · 悬空 {count}（不画） |
| `graph.hint.truncated_local` / `_full` | · 超过显示上限，只画前 {shown_nodes} 个节点 / {shown_edges} 条边（范围内/整库 {total}） |
| `graph.hint.hidden_nodes` | · 已隐藏 {count} 个节点 |
| `graph.hint.ghosts` | · 未解析占位 {count} |
| `graph.error.build_failed` | 图谱构建失败：{reason} |
| `graph.notice.no_active_note` | 没有打开的笔记，已显示全库图（侧栏提示，不在覆盖层内） |
| `graph.notice.note_missing` | 笔记已不存在（侧栏提示） |
| `graph.notice.unresolved_link` | 未解析链接：{target}（不会自动建笔记）（侧栏提示） |

### 2.6 颜色（节点/边状态矩阵）

| 状态 | 圆点填充 | 圆点边框 | 标签文字 |
| --- | --- | --- | --- |
| 默认 | `graph_node_bg` | `graph_node_border` | `graph_label_text` |
| 悬停/搜索选中 | `graph_node_active_bg` | `graph_node_active_bg` | `graph_node_active_text` |
| 搜索命中（非选中） | `graph_node_bg` | `graph_edge_active` | `graph_label_text` |
| 与悬停节点相邻 | `graph_node_bg` | `graph_edge_active` | `graph_label_text` |
| 悬停时无关节点 | `graph_node_dim_bg` | `graph_node_dim_border` | `status_bar_text` |
| 未解析占位 | `graph_node_dim_bg` | `graph_node_dim_border`（虚线） | `status_bar_text` |

边：`graph_edge`（默认）/ `graph_edge_dim`（悬停时无关边与占位虚线）/ `graph_edge_active`（相连边 1.8、箭头）。
工具条：`graph_toolbar_bg` + `sidebar_border`；chip/按钮选中 `graph_edge_active` + `graph_node_active_text`。
背景：`graph_backdrop`。

### 2.7 未找到 / 注意

- **未找到「图例」**：`graph.rs`、`shell.rs::render_graph`、`i18n/catalog.rs` 全文都没有 legend/图例元素或文案。
  图上只有 header 统计行与 filter chip；不要凭空画图例。
- 未找到节点/边的悬停 tooltip、右键菜单、拖拽节点（只有平移/缩放/点开）。
- header 与 filter 都是**绝对定位覆盖在 stage 上**；空态是 `inset 0` 的**整窗**居中（不是 header 下方的内容区居中），文字落在窗口垂直中心。
- 图谱内的搜索框输入法组合态 `Esc` 不关覆盖层（`shell.rs:8810` 附近）。

---

## 3. 设置页（`app_root.rs` 设置覆盖层 + `theme_settings.rs` / `language_settings.rs` / `shortcuts.rs` / `trash_settings.rs`）

产品路径 = **AppRoot 设置页**（左侧分类导航）。`AppShell` 里另有一张旧的同步设置卡片，仅 `settings_host_managed == false`
（headless 自定义宿主/旧入口）使用，见 §3.8。

### 3.1 入口

| 方式 | 说明 | selector |
| --- | --- | --- |
| `Ctrl+,` | `CommandId::OpenSettings`；Welcome 或 Main 且无其它覆盖层时打开 | — |
| 左下角「⚙ 设置」 | 宽 64、与 vault 切换器同一行；底部动作行距窗口底 30px | `app-root-settings` |
| 底栏同步状态按钮 | 仅 `sync-ui`：点它 = 宿主打开设置「同步」分类（`OpenSyncSettings`），不打开旧卡片 | `sync-status` |
| 面板根 / 导航 / 内容 | 打开时存在；左导航项固定 `settings-nav-<key>`；右侧只渲染当前分类 | `dev-sync-settings` / `settings-nav` / `settings-content` / `settings-section-<key>` |

### 3.2 尺寸总表

| 元素 | 尺寸 / 位置 | 来源 |
| --- | --- | --- |
| 遮罩 | `absolute inset 0`，`bg overlay_scrim`，`pt 56`，顶对齐水平居中；拦截滚轮 | `app_root.rs:8750-8790` |
| 面板 | 宽 **760**；高 `clamp(窗口高 − 112, 240, 900)`；`p 14`，`gap 4`，`rounded_md`=6，`border 1`，`shadow_lg`，`bg surface`；外层不滚动 | `:8848-8868` |
| 页面标题 | 20px（行盒 32）「设置」 | `title_text` `:6403` |
| 左侧导航 | 宽 **152**，`flex_shrink 0`，`h_full`，独立滚动；`px 8` / `py 8`，`gap 4`，右边框 1px | `:8430-8444` |
| 导航小标题 | 11px，`px 4`，`pb 4`「设置」 | `:8445-8454` |
| 导航项 | 高 **26**，`px 8`，`rounded_sm`，12px；选中 `bg sidebar_selected_bg` + `link` 文字 | `settings_nav_item` `:6468-6497` |
| 固定/插件分界 | 高 1，`my 4`，`sidebar_border` | `:8455-8462` |
| 右侧内容容器 | `flex_1`，`px 12` / `py 4`，`gap 8`，`overflow_y_scroll` | `:8860-8874` |
| 底栏（footer） | `pt 4`，上边框 1px，`gap 4`；按钮在**左下**（row 起始对齐，无 justify_end；relay 分类多一个「保存」） | `:8876-8945` |
| 分区标题 `section_text` | **13px**（行盒 21），`status_bar_text` | `:6407-6412` |
| 说明文字 `hint_text` | 11px，`status_bar_text` | `:6414-6419` |
| 「关于」版本行 | 12px，`text`：`menghunote 0.3.0（GPUI Kit 0.12.0；SQLite 单库为持久化真源）` | `:8715-8735` |
| 「关于」构建行 / 提示 | 11px；构建行 `status_bar_text`，提示 11px | 同上 |
| 胶囊按钮（外观/语言/保留策略） | `px 12` / `py 4`，`rounded_sm`，12px，1px 边框；选中 accent 底 + on_accent 字 | `theme_settings.rs:100-119` |
| 动作按钮 `action_button` | `px 10` / `py 5`，`rounded_sm`，12px，1px 边框，`bg surface`；`dimmed` = 0.55 透明 | `:6553-6595` |
| 插件开关 | 轨道 **36 × 20**，`p 2`，`rounded 10`；滑块 **16 × 16** 圆；开=accent 轨道 / 关=`input_border` | `:6601-6637` |
| 插件行 | `py 10`，`gap 12`，下边框 1px；标题 13px + 描述 11px + 开关 | `:6540-6557` |
| 快捷键行 | `py 6`，`gap 8`，下边框 1px；命令名列宽 **104**、12px；值 12px；「修改/恢复默认」`px 8`/`py 3`、11px；冲突徽标 10px | `:9000-9075` |
| 安全指纹区 | `pt 4` + 上边框；标题 13px；headline 11px；明细行 10px；类别 11px（暂停时 `danger`） | `:9211-9270` |
| 模板/日记设置区 | 标题 12px，`gap 4`；字段标签 11px；输入框高 **26**（`px 8`，`input_bg`，1px 边框，`rounded_sm`）；模板/预设按钮高 **26** | `templates.rs:1402-1445`；`daily_notes.rs:1183-1310` |
| 回收站分区 | 标题 **14px**（与其他分区不同）、说明 12px、按钮行 `py 4`、当前值/提示 11px | `trash_settings.rs:243-278` |

### 3.3 分类导航（顺序 = 渲染顺序）

固定分类（永远显示，分界线之前）：外观 → 语言 → 快捷键 → 同步 → Relay → 安全 → 插件 → 回收站 → 关于。
插件分类（启用才显示，分界线之后）：模板 → 日记。

| key | 导航文案 | 右侧内容标题 | 内容要点 |
| --- | --- | --- | --- |
| `appearance` | 外观 | `settings.appearance.title` 外观（12px） | 三按钮 浅色/深色/跟随系统 + 当前行 11px |
| `language` | 语言 | `settings.language.title` 语言（12px） | 三按钮 中文/English/跟随系统 + 当前行 11px |
| `shortcuts` | 快捷键 | `settings.shortcuts.title` 快捷键（13px） | 说明 11px + 冲突汇总 11px + 7 行命令 |
| `sync` | 同步 | 13px「同步」 | 同步日志按钮 + 仓库大小行 11px + 未引用资产行 + `DevSyncPanel` + 公开信息区 |
| `relay` | Relay | `settings.relay.title` Relay（13px） | 只读模式说明 11px + 输入框（`px 8`/`py 4`，窗口底色，1px 边框）+ 两条 hint |
| `security` | 安全 | 指纹区标题（13px） | 指纹 headline/明细 + 安全暂停类别 + [重试按钮] |
| `plugins` | 插件 | `settings.plugins.title` 核心插件（13px） | 说明 11px + 两行插件开关（模板/日记） |
| `trash` | 回收站 | 14px「回收站」 | 「保留时间」12px + 4 个胶囊 + 当前/说明 11px |
| `about` | 关于 | `settings.about.title` 关于（13px） | 版本 12px + 构建 11px + hint 11px |
| `templates` | 模板 | `templates.title` 模板（12px） | 3 个字段（26 高）+ 示例 11px + 提示 |
| `daily_notes` | 日记 | `daily_notes.title` 日记（12px） | 文件夹/日期/预设/模板字段 + 示例 + 提示 |

### 3.4 布局树

```
dev-sync-settings-backdrop (inset 0, bg=overlay_scrim, pt=56, 居中, 拦截滚轮)
└─ dev-sync-settings (w=760, h=clamp(H-112,240,900), p=14, gap=4, r=6, border=1, shadow_lg)
   ├─ title (20px「设置」)
   ├─ [dev banner] (仅 dev-sync 构建，11px, danger)
   ├─ body (row, flex-1, min-h 0)
   │  ├─ settings-nav (w=152, px=8, py=8, gap=4, 右滚动, border-r)
   │  │  ├─ nav-title (11px, px=4, pb=4「设置」)
   │  │  ├─ item ×9 (h=26, px=8, r=4, 12px; 选中 sidebar_selected_bg + link)
   │  │  ├─ divider (h=1, my=4)
   │  │  └─ item ×0..2 (插件分类)
   │  └─ settings-content (flex-1, px=12, py=4, gap=8, overflow-y)
   │     └─ settings-section-<key> (w_full, flex-col, gap=8)
   └─ footer (pt=4, border-t, gap=4, 左下按钮)
      └─ settings-close（或 relay: 保存 + 关闭不保存）
```

### 3.5 文案（本页固定文案，节选全部可见项）

| key | 中文 |
| --- | --- |
| `settings.nav.title` | 设置（页面标题 + 导航小标题共用） |
| `settings.about.version` | menghunote {version}（GPUI Kit 0.12.0；SQLite 单库为持久化真源） |
| `settings.about.build` | 构建：{build} |
| `settings.about.hint` | 版本号来自 Cargo 清单；构建特性只读展示，不改任何运行行为 |
| `settings.appearance.*` | 外观 / 当前：{mode}（解析为 {theme}）/ 本机偏好；不同步、不写正文；切换立即生效 |
| `settings.language.*` | 语言 / 当前：{language} / 本机偏好；不同步、不写正文；切换立即生效 |
| `settings.shortcuts.hint` | 本机偏好；不同步、不写正文；修改后立即生效。冲突只提醒，仍然可以保存。 |
| `settings.shortcuts.conflicts` / `no_conflicts` | 冲突 {count} 组 / 无冲突 |
| `settings.shortcuts.capture` | 请按下新的快捷键…（Esc 取消；需要 Ctrl/Cmd 或 Alt，或 F1–F24） |
| `settings.shortcuts.capture_invalid` | 这个组合不能用作快捷键：需要 Ctrl/Cmd 或 Alt，或 F1–F24（Esc 取消录制） |
| `settings.plugins.title` / `hint` | 核心插件 / 关闭后立即隐藏对应设置分类与侧栏入口；开关保存在本机偏好，不同步、不写正文 |
| `settings.plugins.templates.description` | 在普通文件夹里管理可复用正文，支持插入模板与从模板新建下一条笔记。 |
| `settings.plugins.daily_notes.description` | 按日期格式创建/打开今日日记，可用模板渲染正文。 |
| `settings.trash.title` / `retention` / `hint` | 回收站 / 保留时间 / 超过保留时间的笔记会在打开回收站或下次启动时被彻底删除。 |
| `settings.trash.7d/15d/30d/never` | 7 天 / 15 天 / 30 天 / 永不删除 |
| `settings.trash.current` | 当前：{name} |
| `settings.relay.title` + relay 自动识别 hint | Relay / 按地址自动识别（只读） |
| `settings.attachment_list.open` | 查看所有附件… |
| `settings.sync_log.open` | 同步日志… |
| `settings.close` | 关闭 |
| `settings.save` / `settings.close_without_save` | 保存 / 关闭（不保存 relay 修改） |
| `settings.copy` | 复制 |
| `settings.public.title` | 公开信息（可复制；不要分享 setup secret、恢复码或主密钥） |

版本号：`Cargo.toml [workspace.package] version = "0.3.0"`（About 用 `env!("CARGO_PKG_VERSION")`）。

### 3.6 颜色

`overlay_scrim` / `surface`(menu_bg) / `sidebar_border` / `sidebar_selected_bg` / `link` /
`text` / `status_bar_text` / `accent`+`on_accent` / `input_bg` / `input_border` /
`danger` / `caret` / `window_bg`（relay 输入框）/ `search_warn_text`（资产清理警告）。

### 3.7 未找到 / 注意

- **未找到「下拉控件」**：`crates/app/src` 内没有 select/combobox/dropdown（grep 无 UI 命中）。
  设置页的下拉语义全部用**胶囊按钮组**（外观/语言/保留策略）或**行内输入框**表达。
- 导航项与内容之间没有分割竖线以外的装饰；导航宽度固定 152，不随窗口缩放。
- 插件分类在关闭对应插件后**整项从导航消失**，不是置灰。
- 设置页底部 footer 的按钮只属于当前分类：非 Relay 分类只有「关闭」；Relay 分类是「保存 + 关闭（不保存）」。
- `settings-ui.json` 记忆上次分类；插件分类被关闭时回退到「插件」。

### 3.8 兼容路径：AppShell 旧同步设置卡片（`settings-overlay`）

| 元素 | 尺寸 |
| --- | --- |
| 遮罩 | `inset 0`，`bg overlay_scrim_soft`，`pt 24`，水平居中 |
| 卡片 | 宽 **540**，`max_h 760`，整体滚动，`rounded_md`，`border 1`，`bg sidebar_bg`，`shadow_lg` |
| 标题栏 | `px 12 / py 8`，下边框 1px，标题 14px；右侧「关闭」`px 8`（未设字号，默认 16px） |
| 内容 | 同步面板：`p 8` |
| 之后分区 | 回收站 `px 12 / py 8` + 上边框；外观/语言并排 `px 12 / py 8` + 上边框（每列 `min_w 240`，`gap 12`） |
| 底部 | 模板/日记设置区块（各自 `px 12 / py 8` + 上边框） |

用途：`settings_host_managed == false` 时（旧入口/测试宿主）才打开；产品主轴不要用它做手册主图。

---

## 4. 回收站面板（`trash.rs` + `shell.rs::open_trash`）

### 4.1 入口

| 方式 | 说明 | selector |
| --- | --- | --- |
| ribbon 回收站按钮 | tooltip「回收站」；打开前先按保留策略清理过期项 | `ribbon-trash`（外层兼容 `sidebar-trash`） |
| 恢复/彻底删除 | 恢复由宿主写结构；彻底删除需**两次点击**（第一次变「确认彻底删除」） | `trash-restore-<N>` / `trash-purge-<N>` |
| 关闭 | `Esc` / 关闭按钮 / 点遮罩 | `trash-close` |

### 4.2 尺寸总表

| 元素 | 尺寸 | 来源 |
| --- | --- | --- |
| 遮罩 | `inset 0`，`bg overlay_scrim`，垂直+水平居中 | `trash.rs:472-495` |
| 面板 | 宽 **560**，`max_w 92%`，`max_h 82%`；高度自适应（= header + 列表内容，上限 82%），**无固定高** | `:416-428` |
| 面板圆角/边框/阴影 | `rounded_md`=6，`border 1`，`shadow_lg`，`bg surface` | `:421-428` |
| header | 高 **40**，`px 12`，`justify_between`，`gap 8`，下边框 1px | `:433-455` |
| 标题 | 13px，`text` | `:445-453` |
| 关闭按钮 | 高 **24**，`px 8`，`rounded_sm`，11px，1px 边框，`status_bar_text` | `close_button` `:242-270` |
| 错误行 | 11px，`danger`，`px 12 / py 4`，下边框 1px | `:456-469` |
| 列表容器 | `p 4`，`gap 1`，`overflow-y` | `:392-403` |
| 普通行 | 无固定高：`px 8 / py 4`，`gap 8`，`rounded_sm`，hover `sidebar_selected_bg` | `:283-294` |
| 行标题 / 次行 | 13px `text` / 11px `status_bar_text`；两行 `gap 1` | `:296-321` |
| 行按钮（恢复/彻底删除） | 高 **24**，`px 8`，`rounded_sm`，11px，1px 边框；彻底删除二次确认时文字 `danger` | `:322-373` |
| 空态 | 12px，`p 8`，`status_bar_text` | `:404-414` |

行高参考（计算值，标题+meta 两行）：`4+4(py) + 21(13px) + 1(gap) + 18(11px) + 2(边框) ≈ 50px`。

### 4.3 布局树

```
trash-overlay (inset 0, bg=overlay_scrim, 居中)
└─ trash-panel (w=560, max-w 92%, max-h 82%, r=6, border=1, bg=surface, shadow_lg, flex-col)
   ├─ header (h=40, px=12, justify-between)
   │  ├─ title 13px「回收站」
   │  └─ close (h=24, px=8, 11px「关闭」)
   ├─ [error] (11px, danger, px=12, py=4, border-b)
   └─ trash-list (p=4, gap=1, overflow-y, flex-1)
      ├─ row (px=8, py=4, gap=8, r=4, hover=sidebar_selected_bg)
      │  ├─ text col (flex-1, gap=1)
      │  │  ├─ title 13px text
      │  │  └─ meta 11px muted  「YYYY-MM-DD HH:MM · 父路径」
      │  ├─ 恢复 (h=24, px=8, 11px)
      │  └─ 彻底删除 (h=24, px=8, 11px; 二次确认 danger)
      └─ [empty] 12px p=8「回收站是空的」
```

### 4.4 文案

| key | 中文 |
| --- | --- |
| `trash.panel_title` | 回收站 |
| `trash.close` | 关闭 |
| `trash.empty` | 回收站是空的 |
| `trash.restore` | 恢复 |
| `trash.purge` / `trash.purge_confirm` | 彻底删除 / 确认彻底删除 |
| `trash.root_label` | 根目录（父路径回退文案） |
| `trash.load_failed_detail` | 回收站加载失败：{error} |
| 行 meta | `{本地时间 YYYY-MM-DD HH:MM} · {父路径}`（动态） |
| 宿主提示（侧栏 notice 行，不在面板内） | `trash.restored` 已恢复 / `trash.restore_failed` 恢复失败（详见 stderr）/ `trash.restore_sync_frozen` 同步进行中，稍后再恢复 / `trash.purged` 已彻底删除 / `trash.purge_failed` 彻底删除失败（详见 stderr） |

### 4.5 颜色

`overlay_scrim` / `surface` / `sidebar_border` / `text` / `status_bar_text` / `sidebar_selected_bg` / `danger`。

### 4.6 未找到 / 注意

- **未找到面板内的保留策略文案**：保留时间与说明只在设置页「回收站」分区（`settings.trash.*`）；
  面板里只有标题、关闭、行、空态、错误。不要给面板加「N 天后自动删除」横幅。
- **未找到「彻底删除」的常驻按钮**：默认就叫「彻底删除」，点一次才变「确认彻底删除」（原地变化，不弹确认框）。
- 面板没有行级选中/多选、没有搜索/分页；点击行本身不做事（只有按钮可点）。

---

## 5. 模板选择器（`templates.rs`）

### 5.1 入口

| 方式 | 说明 | selector |
| --- | --- | --- |
| ribbon「从模板新建」 | tooltip「从模板新建」；`TemplatePickerPurpose::NewNote` | `ribbon-template`（兼容 `sidebar-new-from-template`） |
| 编辑器右键「插入 → 模板…」 | `TemplatePickerPurpose::Insert`；没有打开的笔记时只给提示 | 见编辑器菜单 |
| 关闭 | `Esc`、点遮罩、点行（选中后由宿主插入/新建） | `template-picker` |

插件关闭时：只给侧栏 notice「模板插件未启用（在设置页「插件」里开启）」，不打开选择器。

### 5.2 尺寸总表

| 元素 | 尺寸 | 来源 |
| --- | --- | --- |
| 遮罩 | `inset 0`，`bg overlay_scrim`，`pt 72`，水平居中、顶对齐 | `templates.rs:1185-1205` |
| 面板 | 宽 **520**；高 = **列表高 + 92**；`p 8`，`gap 4`，`rounded_md`=6，`border 1`，`shadow_lg` | `:1128-1145` |
| 列表高 | `clamp(行数 × 38, 0, 320)` —— **空列表 = 0**（见 §5.6） | `:1108` |
| 标题行 | 标题 12px `text` + 右侧 hint 10px `status_bar_text`，`gap 8`，`justify_between` | `:1148-1172` |
| 搜索行 | 左侧「搜索模板…」11px + 输入框容器（高 **26**，`px 8`，`input_bg`，1px 边框，`rounded_sm`） | `:1173-1183`, `search_box` `:1019-1045` |
| 行 | 高 **38**，`px 8`，`flex-col` 居中，`gap 1`，`rounded_sm`；选中/悬停 `sidebar_selected_bg` | `:1058-1105` |
| 行标题 / 路径 | 12px `text` 单行省略 / 10px `status_bar_text` 单行省略 | 同上 |
| 行间距 | `gap 1`（4px） | `:1116` |
| 空态 | 11px，`py 8`，`status_bar_text` | `:1119-1128` |

面板总高举例：5 行 → `190 + 92 = 282px`；20 行 → `320 + 92 = 412px`。

### 5.3 布局树

```
template-picker (inset 0, bg=overlay_scrim, pt=72, 居中, flex-col)
└─ panel (w=520, h=list_h+92, p=8, gap=4, r=6, border=1, bg=surface, shadow_lg)
   ├─ header (row, justify-between, gap=8)
   │  ├─ title 12px（插入模板 / 从模板新建）
   │  └─ hint 10px（输入过滤 · ↑/↓ 选择 · Enter 确认 · Esc 关闭 · 点击插入）
   ├─ search-row (row, gap=8)
   │  ├─ label 11px「搜索模板…」
   │  └─ search-box (h=26, px=8, r=4, input_bg, border=1)
   └─ list (h=clamp(n*38,0,320), gap=4, overflow-y)
      ├─ row ×n (h=38, px=8, flex-col center, gap=1, r=4)
      │  ├─ title 12px
      │  └─ path 10px muted
      └─ [empty] 11px py=8
```

### 5.4 文案

| key | 中文 |
| --- | --- |
| `templates.picker_title_insert` / `templates.picker_title_new` | 插入模板 / 从模板新建 |
| `templates.picker_hint` | 输入过滤 · ↑/↓ 选择 · Enter 确认 · Esc 关闭 · 点击插入 |
| `templates.picker_search` | 搜索模板…（注意：是**输入框左侧标签**，不是占位） |
| `templates.empty_missing` | 模板文件夹「{folder}」不存在（不会自动创建） |
| `templates.empty_folder` | 模板文件夹「{folder}」里还没有笔记 |
| `templates.empty_no_match` | 没有匹配的模板 |
| `templates.empty_no_folder` | 未配置模板文件夹（设置页「模板」） |
| 宿主提示（侧栏 notice） | `templates.inserted` 已插入模板「{name}」/ `templates.created` 已从模板新建「{title}」/ `templates.empty_no_note` 先打开一篇笔记才能插入模板 / `templates.insert_failed` … |

### 5.5 颜色

`overlay_scrim` / `surface` / `sidebar_border` / `input_bg` / `input_border` /
`sidebar_selected_bg` / `text` / `status_bar_text`。

### 5.6 未找到 / 注意

- **空列表高度 = 0**：`list_height = (rows.len() as f32 * 38.0).clamp(0.0, 320.0)`，0 行时列表高 0，
  空态文字（`py 8`）在 `overflow_y_scroll` 的 0 高容器里**会被裁掉**——代码现状如此。
  画手册时建议给空态 60px 可见高度（日记选择器就是这么修的，见 §6.2），并在实现里注明与原 UI 的差异。
- 选择器没有排序/分组/滚动条样式定制；搜索没有「无结果」以外的状态。
- 面板高度 **不是** 固定 412：只有列表满 320 时才是 412。

---

## 6. 今日日记（`daily_notes.rs`）

### 6.1 入口与创建行为

| 项 | 事实 | 来源 |
| --- | --- | --- |
| 入口 | ribbon「今日日记」按钮（tooltip「今日日记」） | `ribbon-daily`（兼容 `sidebar-daily-note`） |
| 前置 | 插件 `enabled`；关闭时侧栏 notice「日记插件未启用（在设置页「插件」里开启）」 | `shell.rs:4022-4028` |
| 路径 | `{folder}/{日期格式渲染}`，默认 `日记` + `YYYY/MM/YYYY-MM-DD` → `日记/2026/12/2026-12-06` | `daily_notes.rs:96-100`；`note_path` `:378` |
| 已存在 | 直接打开，不覆盖、不重复创建；notice「已打开今日日记「{path}」」 | `shell.rs:4038-4045` |
| 不存在 | 一次结构提交里创建缺失的目录链 + 笔记；再插入模板正文（可失败降级空日记） | `:4071-4134` |
| 模板缺失 | 仍创建空日记；notice「日记模板「{path}」不存在：已创建空日记（可在设置页修正路径）」 | `:942-947` |
| 无模板正文 | 不插入，notice「已创建今日日记「{path}」」 | `:940` |
| 创建失败 | notice「创建今日日记失败：{reason}」 | `:941` |
| 路径非法 | 「日期格式没有生成有效笔记名（检查「日记」设置）」/「相对日期偏移超出范围…」 | `:948-956` |

**没有「今日日记」覆盖层/弹层**：入口直接创建并打开笔记。唯一相关弹层是设置页里
「选择模板笔记…」打开的**日记模板选择器**（`daily-template-picker`），结构见 6.2。

### 6.2 日记模板选择器尺寸（`daily_notes.rs:735-925`）

| 元素 | 尺寸 |
| --- | --- |
| 遮罩 / 面板 | 同模板选择器：`pt 72`；宽 **520**；高 = 列表高 + **92**；`p 8`；`gap 4`；`rounded_md`；`shadow_lg` |
| 列表高 | 空列表 **60**；否则 `clamp(n × 38, 38, 320)`（**有下限，可见空态**） |
| 行 | 高 **38**，`px 8`，row，`justify_between`，`gap 8`，`rounded_sm`；选中/悬停 `sidebar_selected_bg` |
| 行文字 | 标题 12px `text` + 路径 10px `status_bar_text`；「当前」标记：✓ 11px + 文案 10px，`link` |
| 标题 / hint / 搜索 / 空态 | 12px / 10px / 11px / 11px（`py 8`），与模板选择器一致 |

### 6.3 文案（选择器 + 设置区 + notice）

| key | 中文 |
| --- | --- |
| `daily_notes.template_picker_title` | 选择日记模板 |
| `daily_notes.template_picker_hint` | ↑/↓ 选择 · Enter 确认 · Esc 关闭 |
| `daily_notes.template_picker_search` | 搜索（标签） |
| `daily_notes.template_picker_current` | 当前 |
| `daily_notes.template_picker_empty_library` | 库中还没有笔记；先新建一篇笔记，再选择日记模板 |
| `daily_notes.template_picker_empty_match` | 没有匹配的笔记 |
| `daily_notes.title` / `hint` | 日记 / 本机设置；不同步、不写正文；日期格式里的“/”会生成子目录。相对日期：{{date:-1d}}（昨天）… |
| `daily_notes.folder_label` | 日记文件夹（新笔记位置） |
| `daily_notes.date_format_label` | 日期格式（“/” 生成子目录） |
| `daily_notes.presets_label` | 日期格式预设（点击即保存） |
| `daily_notes.preset_flat/year_month/year_month_day/recommended` | 平铺 / 按年月 / 按年月日 / 推荐 |
| `daily_notes.template_label` / `template_hint` | 日记模板路径（可选）/ 留空 = 无模板；可以是任意普通笔记路径，如 模板/日记模板 |
| `daily_notes.pick_template` | 选择模板笔记… |
| `daily_notes.example` | 今天的日记：{path} |
| `daily_notes.open_today` | 今日日记（ribbon tooltip） |

### 6.4 颜色

选择器：`overlay_scrim` / `surface` / `sidebar_border` / `sidebar_selected_bg` / `text` / `status_bar_text` / `link`。
设置区：`text` / `status_bar_text` / `input_bg` / `input_border` / `accent`+`on_accent` / `caret`（notice）。

### 6.5 未找到 / 注意

- **未找到**：日记入口的独立弹层/预览；没有「今天」标题栏或日历；创建是「点了就建并打开」。
- 默认日期格式来自代码（`YYYY/MM/YYYY-MM-DD`），会生成三级目录；手册示例路径应体现子目录。

---

## 7. 同步 / 设备面板（V1，`dev_sync/panel.rs`）

### 7.1 入口与可见性

| 项 | 事实 |
| --- | --- |
| 入口 | 设置页「同步」分类（`settings-nav-sync`）；进入即渲染，无展开/收起 |
| 宿主容器 | `settings-toggle-sync`（同步内容容器），其后是公开信息区 |
| 面板根 | `dev-sync-panel` |
| 默认可见 | 设备列表 + 「同步」/「停止」/「刷新设备」/「邀请设备…」/ 本机「改名…」/ 其它 active 行「移除设备（不轮换密钥）」 |
| 实验入口（默认隐藏） | 「轮换密钥…」/「应用轮换」只在 `MENGHUNOTE_EXPERIMENTAL_ROTATION=1`；V2 管理区只在 `MENGHUNOTE_EXPERIMENTAL_V2=1` |
| 产品构建 header | 「同步面板」（中性）；`dev-sync` 构建 header 是「DEV ONLY / 非生产 / localhost」（`danger`） |

### 7.2 尺寸总表

| 元素 | 尺寸 | 来源 |
| --- | --- | --- |
| 面板 | `w_full`（设置内容区内宽 556；面板内宽 536），`p 10`，`gap 4`，`rounded_sm`=4，`border 1`，`shadow_lg`，`bg status_bar_bg` | `panel.rs:1833-1845` |
| header 行 | 11px（dev 时 `danger`） | `:1846-1856` |
| 状态行 | 12px：`状态：{status}｜在途 {op}｜{progress}｜关闭：{close}` | `:1857-1863` |
| relay / error / notice / sync-state 行 | 均 11px；error 行在**产品**里也显示（最近错误：无）；notice 行「最近操作：…」；sync-state「同步：空闲」/「{task}：{line}」 | `:1864-1893` |
| 发布提示行 | 10px | `:1895-1905` |
| 命令按钮 | `px 6 / py 3`，`rounded_sm`，11px，1px 边框，`bg input_bg`；danger 文字；dimmed = opacity 0.6 | `action_button` `:755-795` |
| 命令行 | `row`，`flex_wrap`，`gap 4`；按钮：同步 / [重试发布基线] / 停止 | `:1795-1840` |
| 设备标题 | 12px `SEMIBOLD`「设备」 | `:1247-1252` |
| 设备说明 / 警告 | 10px：manager/non-manager 两条 hint；`danger` 的「移除只阻断…」警告 | `:1253-1268` |
| 「刷新设备」按钮 | 同命令按钮（11px，px6/py3） | `:1269-1276` |
| 设备行 | `px 4 / py 2`，`flex-col`，`gap 2`（`gap_0p5`），`rounded_sm`，1px `input_border`；**无固定行高** | `:949-960` |
| 设备行第一行 | `row`，`gap 4`，`items_center`：名字 11px `text`（有才显示）+ 状态 11px `text` + 短 id 10px `status_bar_text`「{short8} · 指纹 {8位}」 | `:961-990` |
| 设备行按钮 | 批准/移除/改名：`px 6 / py 3`，11px，1px 边框 | `:991-1035` |
| 邀请区 | `pt 4` + 上边框，`gap 4`；标题 11px；按钮 11px；隐藏说明/TTL/已复制 10px | `:1166-1235` |
| 改名行 | `gap 4`；提示 10px；输入行 + 保存/取消按钮 | `:1038-1100` |

设备行高（计算值）：无按钮 `2+2(py) + 18(11px 行) + 2(gap) + 16(10px 行) + 2(边框) ≈ 42px`；
带操作按钮时按钮是设备行的**第二个子元素**（另起一行，高 `18+6+2≈26`），整行 ≈ `42 + 2 + 26 ≈ 70px`。
面板高（计算值，仅 V1 常驻内容、无改名/邀请链接）：约 `10*2 + 正文若干行 + 按钮行 + 设备区`，≈ 420–520px，随设备数增长。

### 7.3 布局树

```
dev-sync-panel (w_full, p=10, gap=4, r=4, border=1, bg=status_bar_bg, shadow_lg)
├─ header 11px（产品「同步面板」/ dev「DEV ONLY / 非生产 / localhost」danger）
├─ state 12px「状态：就绪」
├─ relay 11px（relay 地址与模式）
├─ error 11px「最近错误：无」
├─ notice 11px「最近操作：无」
├─ sync-state 11px「同步：空闲」
├─ publish-hint 10px「初始基线在创建时自动发布；…」
├─ command row (wrap, gap=4): 同步 | [重试发布基线] | 停止
└─ dev-sync-devices (pt=4, border-t, gap=4)
   ├─ 设备 (12px semibold)
   ├─ hint 10px (manager / non-manager)
   ├─ warning 10px danger（移除语义）
   ├─ 刷新设备 (11px button)
   ├─ member row ×n (px=4, py=2, gap=2, r=4, border=1)
   │  ├─ line1: [名字 11px] 状态 11px  {short8} · 指纹 {8} 10px
   │  ├─ [操作按钮行: 批准… / 移除… / 改名…]（11px，另起一行）
   │  └─ [改名行]
   ├─ invite area (pt=4, border-t, gap=4)
   │  ├─ 「邀请设备（单 vault；创建者批准后生效）」11px
   │  ├─ 「邀请设备…」按钮 11px
   │  ├─ [blocked 原因 10px]
   │  └─ [链接隐藏说明 10px + TTL 10px + 复制邀请链接 / 已复制 10px]
   └─ [rotation 区（实验）]
```

### 7.4 文案

| key | 中文 |
| --- | --- |
| `settings.sync.panel_title` | 同步面板 |
| `sync_panel.banner.dev` | DEV ONLY / 非生产 / localhost |
| `sync_panel.state_line.prefix` | 状态：{status} |
| `sync_panel.state.ready` | 就绪 |
| `sync_panel.state.busy` | 执行中：{label} {op} |
| `sync_panel.state.failed` | 失败：{reason} |
| `sync_panel.state.reconciling` / `flushing` / `setup` / `uninitialized` | 对账中 / 等待落盘 / 初始化中 / 未初始化 |
| `sync_panel.state.paused` | 已暂停：{reason} |
| `sync_panel.state.waiting_backup` / `waiting_ime` | 等待恢复码备份确认 / 等待输入法结束 |
| `sync_panel.error.none` / `error.line` | 最近错误：无 / 最近错误：{error} |
| `sync_panel.notice.none` / `notice.line` | 最近操作：无 / 最近操作：{notice} |
| `sync_panel.sync.idle` | 同步：空闲 |
| `sync_panel.sync.line` | {task}：{line} |
| `sync_panel.publish.hint_ready` | 初始基线在创建时自动发布；基线已就绪时此面板不显示发布按钮 |
| `sync_panel.publish.hint_missing` | 初始基线未发布：创建后会自动发布，失败可重试（重试需要先打开一篇笔记） |
| `sync_panel.button.sync` / `stop` | 同步 / 停止 |
| `sync_panel.button.publish_retry` | 重试发布基线 |
| `sync_panel.button.refresh_devices` | 刷新设备 |
| `sync_panel.button.invite` / `copy_invite` | 邀请设备… / 复制邀请链接 |
| `sync_panel.button.rename` | 改名… |
| `sync_panel.button.revoke` / `revoke_confirm` | 移除设备（不轮换密钥）/ 确认移除 |
| `sync_panel.button.approve` / `approve_confirm` | 批准… / 确认批准 |
| `sync_panel.button.rotate` / `apply_epoch`（实验） | 轮换密钥… / 应用轮换 |
| `sync_panel.devices.title` | 设备 |
| `sync_panel.devices.empty` | 设备列表：尚未读到（点「刷新设备」重试） |
| `sync_panel.devices.hint_manager` | 丢失设备时，在另一台设备上点「移除」即可；移除只阻断它继续访问 relay。 |
| `sync_panel.devices.hint_non_manager` | 改名只能改本机；任何设备（含管理设备）都不能改其它设备的名字。 |
| `sync_panel.status.active/pending/revoked/expired` | 可用 / 待批准 / 已移除 / 已过期 |
| `sync_panel.devices.self` | 「 · 本机」 |
| `sync_panel.devices.fingerprint` / `_unknown` | 指纹 {digest} / 指纹 — |
| `sync_panel.invite.title` | 邀请设备（单 vault；创建者批准后生效） |
| `sync_panel.invite.hidden` | 链接明文不会显示在面板上：只通过「复制邀请链接」进剪贴板（一次性 token） |
| `sync_panel.invite.ttl_remaining` | 邀请 {minutes} 分 {seconds} 秒内有效（一次性；含令牌，关闭面板即丢） |
| `sync_panel.invite.copied` | 已复制邀请链接；关闭面板即失效（链接不再显示） |
| `sync_panel.invite.blocked.*` | 有操作在途 / 创建端尚未发布初始基线… / 本机没有管理密钥… / 同步/轮换在途… / worker 已停止… |
| `sync_panel.approve.pending_notice` | 等待确认批准：请与加入端核对设备 id 与 sign/hpke 短 hash，再点「确认批准」 |
| `sync_panel.approve.confirm_title` | 确认批准这台设备？ |
| `sync_panel.revoke.*`（确认/成功/失败） | 见 catalog「sync_panel.revoke.*」 |
| `sync_panel.close.*` | 可关闭 / 等待 durable 确认 / 不可关闭：{reason} |

### 7.5 颜色

`status_bar_bg`（面板底）/ `sidebar_border`（边框、分区上边线）/ `input_bg` + `input_border`（按钮）/
`text` / `status_bar_text` / `danger`（DEV 标、移除类按钮、revoke 警告、安全暂停）/
`accent`+`on_accent`（开关/选中，本面板少用）/ `link`（改名提示等）。

### 7.6 未找到 / 注意

- **面板没有固定宽高**：宽度 100% 内容区、高度随内容；靠内边距与行内容撑开。
- **同步面板内没有「设备二维码」「复制设备 id」**：设备行只有短 id + 指纹文本（复制入口在设置「同步」的公开信息区，不在本面板）；邀请链接不进面板（只进剪贴板）。
- 设备状态不是彩色徽标，而是 11px 文本（可用/待批准/已移除/已过期 + 本机标记）。
- V2 管理区默认隐藏；手册主图不要画它。

---

## 8. 笔记历史时间线（`note_history.rs`）

### 8.1 入口

| 方式 | 说明 | selector |
| --- | --- | --- |
| 侧栏笔记行右键 →「历史记录…」 | `history.menu_label`；目录行没有这一项 | 菜单项（`MenuAction::History`） |
| 关闭 | `Esc` / 关闭按钮 / 点遮罩 | `note-history` |
| 恢复 | 右侧「恢复为新笔记」：新建**根级**新笔记并写入该版本正文，标题 `{原标题}（历史）` | `note-history-restore` |

### 8.2 尺寸总表

| 元素 | 尺寸 | 来源 |
| --- | --- | --- |
| 遮罩 | `inset 0`，`bg overlay_scrim`，居中 | `note_history.rs:555-575` |
| 面板 | **760 × 460**，`max_w 92%`，`max_h 88%`；`rounded_md`=6，`border 1`，`shadow_lg`，`bg surface` | `:520-540` |
| header | 高 **40**，`px 12`，`justify_between`，`gap 8`，下边框 1px | `:541-559` |
| 标题 | 13px：`历史记录 · {笔记标题}` | `:530-538` |
| 关闭按钮 | 高 **24**，`px 8`，`rounded_sm`，11px | `:249-290` |
| 左侧列表 | 宽 **300**，`flex_shrink 0`，`h_full`，`p 4`，`gap 1`，右边框 1px，独立滚动 | `:533-545` |
| 时间线行 | 高 **46**，`px 8`，`flex-col` 居中，`gap 1`，`rounded_sm`；选中/悬停 `sidebar_selected_bg` | `:305-330` |
| 行内第一行 | 时间 11px `text` + 右侧 meta（来源 · 设备）10px `status_bar_text` | `:331-352` |
| 行内第二行 | 标题 11px `status_bar_text`，单行省略 | `:353-360` |
| 右侧预览区 | `flex-1`，`gap 8`，`p 8` | `:365-375` |
| 预览头 | 11px `status_bar_text`：`{时间} · {标题} · {来源}` 或「只读预览」 | `:366-385` |
| 预览框 | `flex-1`，`p 8`，`rounded_sm`，1px `sidebar_border`，`bg window_bg`，12px `text`，可滚动 | `:386-404` |
| 恢复按钮 | 高 **26**，`px 12`，`rounded_sm`，11px，1px 边框；没有选中版本时文字 `status_bar_text` 且不可点 | `:405-435` |
| 空态 | 11px，`p 8`，`status_bar_text` | `:546-562` |

### 8.3 布局树

```
note-history (inset 0, bg=overlay_scrim, 居中)
└─ note-history-panel (w=760, h=460, max 92%/88%, r=6, border=1, bg=surface, shadow_lg, flex-col)
   ├─ header (h=40, px=12, justify-between)
   │  ├─ title 13px「历史记录 · 笔记标题」
   │  └─ close (h=24, px=8, 11px「关闭」)
   └─ body (row, flex-1)
      ├─ list (w=300, p=4, gap=1, border-r, overflow-y)
      │  ├─ row ×n (h=46, px=8, gap=1, r=4)
      │  │  ├─ line1: 时间 11px | meta 10px muted
      │  │  └─ line2: 标题 11px muted
      │  └─ [empty] 11px p=8
      └─ preview (flex-1, p=8, gap=8)
         ├─ header 11px muted
         ├─ preview-box (flex-1, p=8, r=4, border=1, bg=window_bg, 12px)
         └─ footer (justify-end): 恢复为新笔记 (h=26, px=12, 11px)
```

### 8.4 文案

| key | 中文 |
| --- | --- |
| `history.menu_label` | 历史记录… |
| `history.panel_title` | 历史记录 |
| `history.close` | 关闭 |
| `history.preview_hint` | 选择左侧版本以只读预览 |
| `history.read_only_preview` | 只读预览 |
| `history.empty` | 还没有本机历史版本（编辑停止约 2 秒后会自动记录） |
| `history.empty_body` | （该版本正文为空） |
| `history.restore_label` | 恢复为新笔记 |
| `history.source.local` / `sync` / `checkpoint` | 本机 / 同步 / 基线 |
| `history.restore_title` | {stem}（历史）{suffix} |
| `history.restored` | 已恢复为新笔记「{title}」 |
| `history.restore_rejected` | 恢复失败：「{title}」正文写入被拒绝 |
| `history.load_failed` / `read_version_failed` / `version_missing` | 历史记录加载失败：{error} / 读取历史版本失败：{error} / 该历史版本已不存在 |

### 8.5 颜色

`overlay_scrim` / `surface` / `sidebar_border` / `sidebar_selected_bg` / `text` /
`status_bar_text` / `window_bg`。

### 8.6 未找到 / 注意

- **未找到**：diff 视图、分页、搜索、跨设备时间线开关（`device_id` 目前恒 `None`）；
  当前条目只有「时间 / 来源（·设备）/ 标题」。
- 行高固定 46；恢复标题重名时按 ` 2`/` 3`… 去重（`unique_title`），手册示例应体现「（历史）」后缀。
- 恢复是「新建一篇根级笔记」，**不改写**当前笔记，也不改 CRDT 历史；手册文案要避免"还原/回滚"。

---

## 9. 全部附件窗口（`onboarding/attachment_list.rs` + `app_root.rs::render_attachment_list`）

### 9.1 入口

| 方式 | 说明 | selector |
| --- | --- | --- |
| 设置 →「同步」→ 未引用资产行 →「查看所有附件…」 | 只读列表；不删除、不保存 | `settings-attachment-list-open` |
| 刷新 / 关闭 / 点遮罩 / `Esc` | `Esc` 关闭顺序：附件预览 → 附件窗口 → 同步日志 → 设置页 | `attachment-list-refresh` / `close` |
| 点图片行 | 打开全窗口图片预览（列表保持打开） | `attachment-row-<i>` |

### 9.2 尺寸总表

| 元素 | 尺寸 | 来源 |
| --- | --- | --- |
| 遮罩 | `inset 0`，`bg overlay_scrim`，居中 | `app_root.rs:7858-7875` |
| 面板 | 宽 **760**；高 `clamp(窗口高 − 160, 260, 620)`；`p 14`，`gap 8`，`rounded_md`，`border 1`，`shadow_lg`，`bg surface` | `:7785-7800` |
| 顶部行 | 标题 **20px** + 计数 11px + 「刷新」「关闭」动作按钮（`px 10 / py 5`，12px），`gap 8` | `:7805-7850` |
| 提示行 | 11px `status_bar_text` | `:7846` |
| 摘要行 | 11px `status_bar_text` | `:7850-7857` |
| 列表 | `flex-1`，`gap 4`，`pr 4`，`overflow-y` | `:7642-7655` |
| 行 | `px 8 / py 6`，`flex-col`，`gap 4`，`rounded 4`，`bg window_bg`；**无固定行高** | `:7682-7700` |
| 行第一行（表格列） | 名称 `flex-1`（12px `text`）｜媒体 **w 52**（11px muted）｜大小 **w 78**（11px muted）｜状态 **w 156**（11px，按状态变色）；列 `gap 8` | `:7702-7745` |
| 行第二行（meta） | 11px muted：`引用 N 处 · 引用：标题1、标题2、标题3 等 N 篇`（最多 3 个标题） | `:7746-7760` |
| 空/加载/错误 | 11px；错误 `danger` | `:7762-7785` |

单行高（计算值，无 meta）：`6+6(py) + 19(12px 行) + 2 ≈ 33px`；带 meta 行：`+ 4(gap) + 18(11px) ≈ 55px`。

### 9.3 表格列（代码里是手写列宽，不是 `table`）

| 列 | 宽度 | 字号 | 颜色 | 内容 |
| --- | --- | --- | --- | --- |
| 名称 | `flex-1`（剩余宽度） | 12 | `text` | 展示名：正文链接文字优先，否则 `附件-<hash8>.<ext>` |
| 媒体类型 | 52 | 11 | `status_bar_text` | `PNG` / `JPEG` / `SVG` / `PDF` / `未知` 等 |
| 大小 | 78 | 11 | `status_bar_text` | `12.3 KiB`；仅占位 = `—` |
| 状态 | 156 | 11 | 仅占位=`danger`；未引用=`warning`；已引用=`status_bar_text` | 见 §9.4 |

### 9.4 状态标签文案

| 条件 | 文案（key） |
| --- | --- |
| 无本地字节 | `settings.attachment_list.missing` 仅占位（未下载） |
| 有字节 + 被引用 | `settings.attachment_list.referenced` 已引用 |
| 有字节 + 未引用 + 已标记 | `settings.attachment_list.orphan` 未引用 · 已标记待清理 |
| 有字节 + 未引用 | `settings.attachment_list.unreferenced` 未引用 |

### 9.5 布局树

```
app-root-attachment-list-backdrop (inset 0, bg=overlay_scrim, 居中)
└─ attachment-list-panel (w=760, h=clamp(H-160,260,620), p=14, gap=8, r=6, border=1, bg=surface)
   ├─ header (row, gap=8): 标题 20px | count 11px | flex-1 | 刷新 | 关闭
   ├─ hint 11px
   ├─ summary 11px
   └─ list (flex-1, gap=4, pr=4, overflow-y)
      └─ row (px=8, py=6, gap=4, r=4, bg=window_bg)
         ├─ line1 (row, gap=8, items_center)
         │  ├─ name (flex-1, 12px)
         │  ├─ media (w=52, 11px)
         │  ├─ size  (w=78, 11px)
         │  └─ status (w=156, 11px)
         └─ [meta 11px]
```

图片预览覆盖层（同一入口的二级层，`app_root.rs:7920-7985`）：

| 元素 | 尺寸 |
| --- | --- |
| 遮罩 | `inset 0`，`bg image_overlay_bg`，居中 |
| 面板 | 90% × 90%；`p 12`，`gap 8`，`rounded_md`，`border 1`，`shadow_lg` |
| 标题 / 名称 / meta / hint | 20px / 12px / 11px / 11px |
| 图片区 | `flex-1` 内 92% × 92%，`object_fit contain`；无图时状态文案 12px 居中 |
| 关闭 | `action_button`（`px 10 / py 5`，12px） |

### 9.6 文案

| key | 中文 |
| --- | --- |
| `settings.attachment_list.title` | 全部附件 |
| `settings.attachment_list.hint` | 本机 assets 表里的全部附件；名称优先取正文链接文字，没有则用内容哈希；已引用、未引用和仅占位（未下载）都会列出。点击图片行可预览。 |
| `settings.attachment_list.summary` | 共 {total} 个附件 · {bytes} · 已引用 {referenced} · 未引用 {unreferenced} · 仅占位 {missing} |
| `settings.attachment_list.loading` / `empty` / `error` | 读取附件列表… / 还没有附件 / 读取附件列表失败：{reason} |
| `settings.attachment_list.refs` / `notes` / `more` | 引用 {count} 处 / 引用：{titles} / ` 等 {count} 篇` |
| `settings.attachment_list.name` / `unknown` | 附件-{hash} / 未知 |
| 预览：`preview_title` / `preview_hint` / `preview_loading` / `preview_unsupported` / `preview_failed` / `preview_missing` / `preview_close` | 附件预览 / 点击任意处或按 Esc 关闭 / 正在解码图片… / 该附件不是可预览的图片（支持 PNG / JPEG / WebP / GIF） / 预览失败：{reason} / 附件字节不在本机（可能尚未同步） / 关闭 |

### 9.7 颜色

`overlay_scrim` / `image_overlay_bg` / `surface` / `sidebar_border` / `window_bg` /
`text` / `status_bar_text` / `sidebar_selected_bg`（图片行 hover）/ `danger` / `warning`。

### 9.8 未找到 / 注意

- **未找到表头行**：列是每行内重复的手写宽度，没有「名称/类型/大小/状态」表头。
  手册画表头属于**合理补充**，需在实现里标注与原 UI 的差异。
- **未找到排序控件**：固定按「已引用 → 未引用 → 仅占位」、同组按内容哈希排序。
- 行会因 meta 行有无而高度不同；没有虚拟滚动（全量渲染）。
- 预览只支持 contain，不缩放/不平移；SVG/PDF 显示「不是可预览的图片」。

---

## 10. 导出（`export.rs` + `shell.rs::export_all`）

### 10.1 入口与行为

| 项 | 事实 | 来源 |
| --- | --- | --- |
| 入口 | 侧栏动作行「导出」按钮（与 ＋笔记/＋文件夹/＋数据库 同一行，高 22，flex-1，12px） | `shell.rs:7829-7845` |
| 行为 | **没有导出对话框/选项面板**：点一下直接后台导出全部笔记 | `shell.rs:4332-4420` |
| 目标目录 | `{库文件父目录}/export/{YYYYMMDD-HHMMSS}/`（本地时间）；同秒重名加 `-2`/`-3`… | `export.rs:154-178`；`shell.rs:4348-4356` |
| 文件命名 | 普通笔记 `{标题}.md`（缺尾换行时补一个 `\n`）；`.base` 文档 `{标题}.base`（YAML 逐字节原样）；目录按树结构；重名 ` (2)` 加在扩展名之前（大小写不敏感） | `export.rs:208-276` |
| 失败处理 | 单篇失败计入 `failures`，不中断；完成后给成功/失败计数 | `export.rs:278-345` |
| 进行中 | 再次点击只给提示「导出正在进行中…」，不重入 | `shell.rs:4333-4337` |

### 10.2 尺寸

| 元素 | 尺寸 |
| --- | --- |
| 「导出」按钮 | 高 **22**，`flex-1`，12px，`status_bar_text`；无独立边框/底色 |
| 结果提示 | 侧栏 notice 行：`w_full`、`px 8 / py 4`、11px、`caret` 色（成功/失败同一行样式） |
| 导出进度 | 无进度条；只把按钮文字换成「导出中…」并禁用重入 |

### 10.3 布局（在侧栏动作行内）

```
sidebar action row (w_full, border-b, px=8, py=4, row, gap=8)
├─ ＋ 笔记 (h=22, flex-1, 12px)
├─ ＋ 文件夹 (h=22, flex-1, 12px)
├─ ＋ 数据库 (h=22, flex-1, 12px)
└─ 导出 (h=22, flex-1, 12px)  ← sidebar-export
```

### 10.4 文案

| key | 中文 |
| --- | --- |
| `sidebar.export` / `sidebar.exporting` | 导出 / 导出中… |
| `sidebar.export.starting` | 正在导出… |
| `sidebar.export.in_progress` | 导出正在进行中… |
| `sidebar.export.no_vault_dir` | 找不到库所在目录，无法导出 |
| `sidebar.export.create_dir_failed` | 建导出目录失败 {path}：{error} |
| `sidebar.export.done.one` / `.other` | 已导出 {count} 篇到 {path} |
| `sidebar.export.done_with_failures.one` / `.other` | 已导出 {count} 篇到 {path}，失败 {failed} 条 |
| `sidebar.export.failed` | 导出失败：{error} |

### 10.5 颜色

`status_bar_text`（按钮）/ `caret`（notice 行；成功与失败同色，代码没有为失败单独设色）。

### 10.6 未找到 / 注意

- **未找到导出面板/对话框/格式选项**：没有「导出为 PDF/HTML」「包含附件」「选择目录」等 UI；
  导出固定为 Markdown（`.md`）+ Bases（`.base`），目录固定在库目录下，不可选。
- 手册若需要「导出」一节，应画**侧栏动作行按钮 + 完成后的侧栏提示**，不要画对话框。

---

## 11. 未找到 / 不确定项汇总（给 Lead 的勾选清单）

| # | 界面 | 结论 |
| --- | --- | --- |
| 1 | 搜索 | 无快捷键提示文案、无关闭按钮；空态 div 文本为空串（真实空态文案在状态行） |
| 2 | 搜索 | 分组标题 14px 未设 `text_color`（走 GPUI 默认色）；若手册要保证深色可读，建议用 `text` 并标注 |
| 3 | 图谱 | **无图例**（全仓库无 legend/图例）；无节点 tooltip / 右键菜单 |
| 4 | 设置 | **无下拉控件**（无 select/combobox）；下拉语义=胶囊按钮组 |
| 5 | 回收站 | 面板内**无保留策略文案**；保留策略只在设置页 |
| 6 | 模板选择器 | 空列表时列表高 0，空态文案在代码里会被裁掉（建议手册给 60px 可见空态） |
| 7 | 今日日记 | 无独立弹层；入口即创建并打开笔记；唯一相关弹层是日记模板选择器 |
| 8 | 同步面板 | 无固定宽高；无二维码/复制设备 id；状态是文本不是彩色徽标；V1 默认无轮换 |
| 9 | 笔记历史 | 无 diff/分页/搜索；行高固定 46 |
| 10 | 全部附件 | 无表头行、无排序控件；列宽手写在每行（52/78/156） |
| 11 | 导出 | **无对话框/无选项**：一次点击后台导出到固定目录 |
| 12 | 通用 | `shadow_lg` 是双层 BoxShadow（见 §0.1），不是单一 0 0 x；SVG 里可用「两层半透明黑投影」近似 |

## 12. 给 SVG 生成器的实现备注（建议，非代码事实）

1. 画布建议 **1280×800**：ribbon 44 + 侧栏 220 + 主区；底栏 24。覆盖层用 `inset 0` 全窗口，
   按 §0.4 的顺序决定谁压在谁上。
2. 面板宽高优先用本文「固定值」；只有下列元素**自适应**：搜索面板高、回收站面板高、
   同步面板高、附件行高、设置面板高（`clamp(H-112,240,900)`）、附件面板高（`clamp(H-160,260,620)`）。
3. 文本排版：字号按表；行盒用 `round(字号 × 1.618)`；搜索输入框例外（15px / 行高 22，垂直居中）。
4. 颜色一律用 §0.3 的 token 名做变量，浅/深两套值从 `theme.rs` 取；不要在生成器里写死 hex。
5. 圆角 `sm=4` / `md=6`；边框统一 1px。少数非边框尺寸：搜索光标宽 2、进度条高 4、图谱节点边 1、表格选中描边 2。
6. 需要"真实感"的细节：搜索命中片段底色、图谱节点状态矩阵、插件开关的 16px 圆滑块、
   历史行 46 高、附件状态三色（danger/warning/muted）。

## 13. 证据索引（文件 → 内容）

| 文件 | 覆盖内容 |
| --- | --- |
| `crates/app/src/search_overlay.rs` | 搜索浮层布局/状态行/分组/高亮/开关/结果区 |
| `crates/app/src/search_input.rs` | 输入框 28 高、15px、caret 2px、IME |
| `crates/app/src/search_service.rs` | `DEBOUNCE_MS=180`、`TICK_MS=50`、`DEFAULT_LIMIT=20`、阶段/百分比 |
| `crates/app/src/graph.rs` | 节点/边常量、LOD 阈值、hint_line 文案、半径/缩放 |
| `crates/app/src/shell.rs` | `render_graph`（header 40 / filter 32 / search 168）、`ribbon_button`、`render_settings`（旧卡片）、导出入口、回收站/模板入口 |
| `crates/app/src/onboarding/app_root.rs` | 设置页 760/导航 152/项 26、附件窗口 760、附件预览、设置入口 64 |
| `crates/app/src/theme_settings.rs` / `language_settings.rs` | 三选一胶囊按钮、当前行 |
| `crates/app/src/shortcuts.rs` | 默认快捷键、命令表、录制文案 |
| `crates/app/src/trash_settings.rs` / `trash.rs` | 回收站设置 14px 标题、回收站面板 560/40/24 |
| `crates/app/src/templates.rs` / `daily_notes.rs` | 选择器 520 / 行 38 / 面板高 +92、日记创建路径/notice |
| `crates/app/src/note_history.rs` | 历史面板 760×460、行 46、恢复按钮 26 |
| `crates/app/src/onboarding/attachment_list.rs` | 附件状态/摘要/展示名/媒体标签 |
| `crates/app/src/dev_sync/panel.rs` | 同步面板 p10、设备行、按钮 11px、邀请区 |
| `crates/app/src/export.rs` | 导出命名/时间戳/失败计数 |
| `crates/i18n/src/catalog.rs` | 全部 zh-CN 文案（本文 §1.4/2.5/3.5/4.4/5.4/6.3/7.4/8.4/9.6/10.4） |
| `crates/app/src/theme.rs`（LIGHT/DARK） | token 的真实颜色值（本文不复述 hex） |
