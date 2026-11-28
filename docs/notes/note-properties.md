# 笔记属性（YAML frontmatter）

> 2026-11-19 首版；2026-11-23 增加**属性类型 + 失焦保存 + 日期选择器**；
> 同日再改为**显式类型表 + tags 系统类型 + 历史值补全 + 右键菜单**；
> 2026-11-25 增加**属性 key 自动补全**（全库已有属性名 + 类型图标，点选后进入值编辑）。
> Obsidian 风格：笔记最开头写 `---` 后，编辑器把它变成「笔记属性」面板，
> 源码里的 YAML 不再铺成正文。

## 1. 数据格式

只认**文档第 0 行**的 frontmatter：

```markdown
---
tags: [rust, 笔记]
count: 3
published: true
due: 2026-11-23
name: "123"
---
正文从关闭分隔符的下一行开始。
```

- 打开/关闭分隔符：`---`（关闭也接受 `...`）；
- 属性行按**第一个 `:`** 切成 key/value；空行与 `#` 注释行跳过；
- value 一律按**原文**保存（引号、数组写法都不丢）；
- 没有闭合行 / 不在第 0 行 → 不是 frontmatter，按普通 Markdown 水平线处理。

## 2. 类型系统

类型**显式保存在 vault 级类型表**（`meta` 表键 `menghunote.property_types.v1`），
不再从 value 推断：

- 所有属性**默认 Text**；旧笔记打开后不会因为值是 `3` / `true` / `2026-11-23`
  自动变成 Number/Checkbox/Date；
- 用户通过行首类型图标（或右键菜单）手动切换，**按属性 key 全局生效**：vault 内
  所有同名属性一起变；
- `tags` 是**系统保留 key**，固定为 `Tags` 类型，不读也不写类型表，不能切换成
  其它类型（类型菜单对它是空的）；
- 类型表只影响编辑控件与写回规范值，物理格式仍是「一行 `key: value`」。

| 类型 | 图标 | 编辑方式 | 写回规范形式 |
| --- | --- | --- | --- |
| Text | `≡` | 行内输入框 + 历史值补全 | 原文（不再自动加引号） |
| Number | `#` | 行内输入框 | 数字字面量原样；非法输入放弃 |
| Checkbox | `☑` | 点方框切换 | `true` / `false` |
| Date | `◷` | 日期选择器 | `YYYY-MM-DD` |
| List | `☰` | 行内输入框（逗号分隔） | `render_list`（`[a, b]`） |
| Tags | `＃` | 行内输入框（逗号分隔）+ 标签补全 | `render_list`（`[a, b]`） |

### 2.1 类型表持久化

- 存储在 vault SQLite 的 `meta` 表（不新增 schema、不改同步 wire）；
- 格式是纯文本 `MNPROP1\n<hex(key)>\t<type>\n`，key 用 UTF-8 十六进制避免
  转义/换行；未知类型/损坏行只跳过，整表损坏按空表处理（启动不阻塞）；
- 内存先更新再写盘；写盘失败只打日志，下次启动回退到上次成功持久化的表；
- **不参与多设备同步**（同一设备的本地渲染配置）；换设备后需要重新选择类型。

### 2.2 类型转换（类型菜单）

点行首类型图标打开菜单（`property-type-menu`；`tags` 行不打开），选择目标类型后
按下列规则把**当前 value** 转成规范值，并**一次**整篇写回（一个撤销组）：

| 目标类型 | 规则 |
| --- | --- |
| Text | `unquote_text(current)`（剥掉旧引号；空 → 空） |
| Number | 当前是数字字面量 → 保留 trim 后原样；否则 `0` |
| Checkbox | `parse_bool` 成功 → `true`/`false`（小写）；否则 `false` |
| Date | `parse_date` 成功 → 保留原样；否则**今天** |
| List | `parse_list` 成功 → `render_list` 规范化；否则按逗号拆分、trim、去空项再 `render_list`；空 → `[]` |

类型菜单固定 5 项（Text/Number/Checkbox/Date/List）；`Tags` 是系统类型，不出现在
切换菜单里。

### 2.3 自动补全（key / 历史值）

编辑 **key** 时：

- 实时按当前输入前缀（不区分大小写）过滤**全库出现过的属性名**
  （`note_frontmatter_prop.prop_key`；首次查询后缓存，本次会话提交过的新 key 也补进
  缓存，未物化的新 key 在同一会话里也能被其它笔记补全到）；
- **排除当前笔记里已有的 key**（含正在编辑的这一条），避免补出重复属性；
- 下拉 `property-key-suggestions` 贴在 key 输入框正下方，宽度固定 220px；每项显示
  **类型图标 + 属性名**（类型来自显式类型表），最多 8 条；
- 点选后立即写入 key，并**直接进入该行的 value 编辑**（Obsidian 语义：先选属性名，
  紧接着填值）；Checkbox / Date 没有文本值输入，只写入 key；
- 空输入也弹列表（相当于从全库属性名里挑一个）；没有候选时不显示浮层。

编辑 **value** 时（只对 Text / Tags 生效）：

- 实时按**当前输入前缀**过滤并弹出下拉
  （`property-suggestions`，最多 8 条）：
  - Text 用整段输入做前缀；
  - Tags 用**最后一个逗号后**的片段做前缀，点选后合并进当前列表（当前片段是前缀
    则替换，否则追加；忽略大小写去重）；
- 数据来源：vault 的 `note_frontmatter_prop` 派生表（全库同名 key 的去重值）。
  首次编辑某个 key 时查一次库并缓存；本次会话每次属性提交都会把新值补进缓存；
- 大小写不敏感前缀匹配，显示保留原大小写，按小写排序去重；
- 点选建议立即提交并关闭输入框（与 Obsidian 点选建议的“填值”语义一致）；
- 只对 Text / Tags 生效；Number/Checkbox/Date/List 不弹补全。

### 2.4 右键菜单

- **类型图标**右键：`属性类型`（展开类型子菜单）/ `剪切` / `复制` / `粘贴` / `移除`；
  `tags` 行没有 `属性类型`（固定类型，不能修改）；
- **key 文本**右键：只有 `剪切` / `复制` / `粘贴`，**没有** `属性类型`；
- `复制` 写 `key: value` 到剪贴板；`剪切` = 复制 + 删除；`粘贴` 若剪贴板首行是
  `key: value` 就插入一条新属性（同名 key 拒绝），否则作为当前 value 替换；
- 菜单挂在面板根上（不是行内），避免被后续行盖住。

## 3. 交互

- **自动补全**：空笔记第一行输入完 `---` 就**立即**变成
  `---\n\n---\n`（不用 Enter），caret 落在关闭分隔符后的正文起点（中间空行是隐藏的，
  不能直接输入），属性面板出现；
- **面板（正文顶部块）**：frontmatter 存在时，正文整体下移面板高度，
  面板用 `-scroll_y` 平移，**随正文一起滚动**（像图片/表格块一样，不固定在窗口上方）：
  - 标题行 `▾/▸` 折叠/展开，折叠后只留标题行、正文随之上移；
  - 标题行「清除」→ 清空全部属性（保留 `---` 分隔符，仍可继续添加）；
  - 每行 `类型图标 + key + value`；空值显示「没有值」（List 的 `[]` 也显示「没有值」）；
  - 点**类型图标** → 打开类型菜单；点 key / value → 行内输入框（默认全选）；
    value 编辑是**整行字段**（见 §3.2），key 编辑是盖在 key 格上的小浮层；
  - 右键类型图标/ key 打开对应右键菜单（见 §2.4）；
  - Checkbox 行点方框直接 `true ↔ false`，不打开输入框；
  - Date 行点 value 打开日期选择器；
  - `+ 添加笔记属性` → 追加 `property: ` 并直接编辑 key；
  - 行尾 `×` → 删除该属性；
- **写回**：每次提交是**一条整篇替换**（`EditorView::replace_source_text`），
  一个撤销组；写回后 caret 回到正文起点；写回前保存、写回后恢复 `scroll_y`，
  已滚动的正文不会被弹回顶部；
- **鼠标语义**：面板内所有“点一下就改”的动作（折叠/清除、类型菜单、日期选择、
  补全、增删属性等）都走 `on_click`（按下不动作，抬起且仍在同一元素上才触发）；
  右键菜单仍在 mouse-down 打开（GPUI 的 `on_mouse_up` 在“右键直接抬手”时依赖
  hover 命中链，可能静默跳过，见 §2.4）；
- **源码隐藏**：frontmatter 的 source 区间在投影里永远 `Hidden`，不参与
  caret 显现；打开笔记时初始 caret 落在正文起点，避免退格改到 `---`。

### 3.1 失焦保存

所有属性输入框（key 与 value 共用 `PropertyInput`）都是**失焦即保存**：

- 点完输入直接点正文/别处就保存，**不要求 Enter**；Enter 仍然保存；
- `Esc` 取消：不写库、源码不变；
- 切换编辑另一行时，先把旧输入框的当前文本按旧字段提交，再开新输入；
- 同一只输入框只提交一次（Enter 之后的失焦不会重复写库）；
- `Changed` 只更新输入框内部缓存并重绘补全下拉，不逐键写库——一次输入结束只产生
  一个撤销组。

### 3.2 行内值编辑字段（Obsidian 式）

编辑 value 时**整行**换成一个圆角字段（selector `property-edit`）：

```
[ 类型图标  key │ <输入框 ……………………………>  (逗号分隔提示) ]
```

- 字段宽度 = 行内容宽度（左右各 8px 内边距），**随窗口伸缩**；不再是固定 300px、
  悬在行中间的浮层（真机反馈"文本框超过文字长度、设计不好看"）；
- 字段高度 = 行高 - 2（26px），上下各留 1px；左边是类型图标 + key（只读，带 1px
  竖分隔线），右边是输入框；
- 输入框本身**不画**白底/边框（`RenameInput::new_cell_selected_frameless`），
  外框只由字段提供，避免"框中框"；
- 编辑期间行尾 `×` 隐藏（Obsidian 同款；提交后回来）；
- 历史值补全下拉（`property-suggestions`）贴在该行下面、与值输入左边界对齐，
  并拉伸到面板右内边距（不再固定 240px）；
- key 编辑仍用盖在 key 格上的小浮层（`property-edit`），宽度 = key 列。

### 3.3 各类型的 value 提交规则

- **Text**：原文写回（不再自动加引号）。显式类型表保证 `123` 仍是 Text；
  空文本保存为空 value。
- **Number**：trim 后必须是合法数字字面量才写；非法输入**不写库**（保持旧值，
  输入框关闭，相当于放弃）。
- **List**：把输入按逗号拆分、trim、去空项后 `render_list`；空输入 → `[]`。
- **Key**：trim 后非空才写；空 key 放弃（不能破坏 YAML 结构）。
- **Checkbox / Date**：没有文本输入路径（分别用点击切换与日期选择器）。

### 3.4 日期选择器

点 Date 属性的 value 打开浮层（`property-date-picker`）：

- 头部 `‹` / `›` 只切月（不写库、不关浮层），中间显示 `YYYY 年 M 月`；
- 星期行从**一**到**日**（周一起始），6×7 日期格；非本月空白格不渲染点击；
- 当前 value 所在日期高亮；没有值时从今天所在月开始；
- 点某一天或底部「今天」→ 写回 `YYYY-MM-DD` 并关闭浮层（一个撤销组）。

### 3.5 列表示例

```yaml
tags: [rust, 笔记]          # 普通项
quoted: ["b, c", d]         # 双引号内的逗号不切分
escaped: ["a\"b", "c\\d"]   # 双引号内 \" 与 \\ 还原
empty: []                   # 空列表（面板显示「没有值」）
```

`render_list` 负责规范输出：项为空串、首尾有空白、含逗号/方括号/引号/反斜杠/换行
时加双引号并转义，保证 `parse_list → render_list → parse_list` 逐项往返。

### 3.6 鼠标语义（2026-11-25）

- 属性面板与其余普通点击控件（侧栏、搜索、回收站、模板/日记、历史、Bases、图谱、
  设置、编辑器工具条）统一用 `on_click`：按下只记录手势，抬起并仍命中同一元素才
  执行动作；按下后拖出/拖动不触发；
- 仍保留 mouse-down 的只有：拖拽/选区起点（正文、表格行列把手、侧栏拖拽、画布）、
  文本输入框的指针按下、右键菜单打开、以及纯 `stop_propagation` 的遮罩/容器守卫；
- 例外：代码块右上角的浮动「复制」按钮仍用 mouse-down。它每帧重建，GPUI 的
  mouse-up hover 命中链在按钮序号变化时不稳定（偶发不响应），按下触发更可靠。

## 4. 分隔线

frontmatter 之后、正文里的 `---`（以及 `***` / `___`）按 CommonMark 渲染成一条横线：

- 语义来自 `menghunote-markdown` 的 `LineKind::ThematicBreak`；
- 源码整行在投影里隐藏，display 是一条空行；
- `EditorElement::paint_thematic_breaks` 在行高中心自绘 1px 横线，宽度 = 正文内容宽；
- 它不是 Object，不参与图片/表格工具条；caret 落在该空行时仍是普通文本行。

## 5. 代码位置

| 层 | 文件 |
| --- | --- |
| 纯解析/类型枚举/列表渲染 | `crates/markdown/src/frontmatter.rs`（editor 侧 `pub use` 兼容导出） |
| 显式类型表（vault meta） | `crates/app/src/property_types.rs` |
| 属性 key 列表 / 历史值扫描缓存 | `crates/app/src/property_suggestions.rs` |
| 投影隐藏 + 初始 caret | `crates/editor/src/model/markdown.rs`、`controller.rs` |
| 自动补全 | `crates/app/src/editor/view.rs`（`try_open_frontmatter`） |
| 属性面板 / 类型菜单 / 日期选择器 | `crates/app/src/note_properties.rs` |
| 失焦保存输入框封装 | `crates/app/src/property_input.rs`（包 `sidebar_rename::RenameInput`） |
| 宿主创建/注入 | `crates/app/src/shell.rs`（`open_entry`，弱引用注入编辑器） |
| 滚动/折叠布局 | `crates/app/src/editor/view.rs`（`properties_inset`）+ `element.rs`（整体下移） |
| 分隔线 | `crates/editor/src/model/block.rs`（`BlockKind::ThematicBreak`）+ `element.rs`（自绘横线） |
| 文案 | `crates/i18n` 的 `properties.*` + `crates/app/src/ui_text.rs` |

## 6. 固定 selector（headless 断言用）

| selector | 含义 |
| --- | --- |
| `note-properties` | 属性面板根（没有 frontmatter 时不渲染） |
| `property-row-<index>` | 第 index 条属性行 |
| `property-type-<index>` | 行首类型图标（点击开类型菜单） |
| `property-type-menu` | 类型菜单浮层 |
| `property-type-option-text/number/checkbox/date/list` | 类型菜单选项 |
| `property-context-menu` | 属性行右键菜单 |
| `property-context-type` | 右键菜单「属性类型」 |
| `property-type-submenu` | 类型子菜单 |
| `property-type-submenu-checkbox/date/list/number/text` | 子菜单类型项 |
| `property-context-cut/copy/paste/remove` | 右键菜单剪贴板/移除 |
| `property-suggestions` | value 历史值补全下拉 |
| `property-suggestion-<index>` | value 补全候选项 |
| `property-key-suggestions` | key 补全下拉 |
| `property-key-suggestion-<index>` | key 补全候选项 |
| `property-key-<index>` | 点击编辑 key |
| `property-value-<index>` | 点击编辑 value / 打开日期选择器 |
| `property-check-<index>` | 复选框方框（点击切换） |
| `property-date-picker` | 日期选择器浮层 |
| `property-date-prev` / `property-date-next` | 切上/下月（不写库） |
| `property-date-day-<day>` | 日期格 |
| `property-date-today` | 「今天」 |
| `property-delete-<index>` | 删除该属性 |
| `property-edit` | 行内输入框覆盖层 |
| `properties-add` | 「添加笔记属性」 |
| `properties-collapse` | 折叠/展开面板 |
| `properties-clear` | 清除全部属性 |

## 7. 测试

```bash
# 纯模型：类型推断 / 布尔 / 数字 / 日期 / 列表 / 引号文本（15 个 frontmatter 单测）
cargo test -p menghunote-markdown frontmatter

# app：默认 Text / 显式类型持久化与跨笔记生效、类型菜单转换、复选框、
#      失焦保存、数字/列表提交、日期选择器、Esc、引号文本、key/Text/Tags 补全、
#      右键菜单（类型图标 vs key、tags 固定类型）
cargo test -p menghunote-app --test headless_properties

# app：既有属性面板回归（渲染/自动补全/Enter 保存/增删/折叠/滚动/分隔线/标题）
cargo test -p menghunote-app --test headless_excalidraw

# 最终静态检查
cargo clippy -p menghunote-app -p menghunote-markdown --all-targets -- -D warnings
```

（Linux 跑 headless 测试需要 `libxkbcommon-dev libxkbcommon-x11-dev`，见
`docs/notes/ui-headless-tests.md`。）

## 8. 已知限制

- 只支持常用 YAML 子集：列表只认 **flow sequence**（`[a, b]`），不支持块列表
  （`- a` 多行）、嵌套列表、对象/map；
- 类型表按 key **全局**生效：同一 key 在不同笔记里不能有不同控件类型；
- 类型表是**本机**的（存 vault `meta`，不参与多设备同步）；
- 手工改源码不会改变显式类型；`tags` 即使写成普通文本也仍按 Tags 显示；
- 编辑属性会**重写整段 frontmatter**：手工写在里面的注释/空行/`...` 关闭符不保留；
- 单引号文本只剥外层引号，不处理 YAML 的 `''` 转义；列表项里的单引号不是转义语法；
- 多行 value（真正的 YAML 多行标量）不支持：面板输入框是单行的，写回总是单行；
- 日期选择器只按本地时区取「今天」，不做时区/日历系统（农历等）转换；
- 点侧栏其它笔记会重建面板，**未提交的属性输入随旧面板丢弃**（该手势不产生
  正文失焦）；需要保存时先点正文/标题等可聚焦控件；
- 补全只读已物化的 `note_frontmatter_prop`；刚写、尚未物化完成的其它笔记值/key
  可能要等下一次查询才出现（本会话提交过的 key 会先补进缓存）；缓存不随外部同步/
  其它进程写入自动失效；
- 没有属性重命名全部/属性查询/按类型排序过滤；
- 面板属性很多时整体下推正文（没有独立滚动区）；
- 不做 `![[xxx.excalidraw]]` 嵌入、不做属性查询/模板变量。
