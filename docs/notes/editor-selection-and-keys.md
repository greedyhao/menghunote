# 编辑器：鼠标选择、剪贴板与常用快捷键

> 2026-11-20（2026-11-23 补：正文双击选词、Ctrl+A/X/C/V、右键编辑菜单、配对符号、图片复制）。
> 正文编辑器与标题栏的选区/按键约定。

## 鼠标

- **单击正文**：mouse-up 才落 caret（mouse-down 只记锚点），避免按下瞬间显现隐藏 Markdown 并闪蓝选；3px 内抖动仍算单击。
- **拖拽**：越过阈值后实时扩选。
- **Shift+单击**：从原选区 anchor 扩到点击处，连续 Shift+单击继续扩同一 anchor。
- **标题栏**：点击按位置落 caret；按住拖动可正向/反向选字；拖出标题区域仍更新；点击其他区域确认标题编辑。
- **正文双击选词**：在**纯文本**上按词选择（任务框/表格单元格/对象/链接分支已在它之前处理，
  双击它们仍进入对象/单元格/打开链接）。规则与标题栏共用 `crate::word_select::word_range_at`：
  连续 CJK+ASCII alphanumeric/`_` 算一个词，空白/标点/emoji 只选自身一个字符。
  词区间先在 **display** 文本上求出，再经投影映射回源码（隐藏的 `**` 等不参与分词、也不能被选进来）；
  选区**立即提交**（不等 mouse-up），随后轻微拖动不会把它塌成 caret。
- **标题栏双击**：同一个 `word_select` 规则（原来在 `sidebar_rename` 里的单测已迁到 `word_select`）。
- **Esc**：有选区时先折叠到 head；无选区再走对象源码/表格选中/菜单等既有行为。

## 快捷键

| 按键 | 行为 |
| --- | --- |
| `Ctrl+←/→` | 按词移动（display 文本，隐藏标记不参与） |
| `Ctrl+Shift+←/→` | 按词扩展选择 |
| `Ctrl+L` | 选中当前源码行（含行尾换行） |
| `Ctrl+Home/End` | 到文件开头/结尾（display 起点，frontmatter 存在时落正文） |
| `Ctrl+Shift+Home/End` | 从 anchor 选到文件首/尾 |
| `Ctrl+A` | 全选**正文**：有 frontmatter 时从 `body_start` 开始（隐藏的 `---`/属性行不进选区），无 frontmatter 从 0 到文件末尾；空文档/只有 frontmatter 不 panic |
| `Ctrl+C` | 选中图片对象时复制**图片二进制**（见下）；否则复制对象 Markdown / 选区源码（带本应用元数据前缀） |
| `Ctrl+X` | 有选区：复制选区源码到剪贴板 + **一次**删除（一个撤销组）；无选区 no-op（不写剪贴板） |
| `Ctrl+V` / `Ctrl+Shift+V` | 保持既有剪贴板分流（本应用 Markdown → 文件 → 图片 → 普通文本；`Shift` 强制纯文本） |
| `Ctrl+B` / `Ctrl+I` | 加粗/斜体（可改绑） |
| `F2` | 重命名当前笔记（可改绑） |
| `Ctrl+K` / `Ctrl+F` | 搜索（可改绑） |

- 中文连续汉字按一个词 run；标点/空白/emoji 是分隔符；不做 ICU 词典分词。
- `Ctrl+A/X/C/V` 的判断统一走 `crate::text_shortcuts`（标题/表格单元格共用同一套：
  `copy_shortcut` / `cut_shortcut` / `paste_shortcut` / `shortcut_action`），正文不再写裸修饰键；
  `Ctrl+L`、方向键、`Home/End`、撤销/重做等既有分支不变。
- **IME 组合态**（`is_composing()`）下 `Ctrl+A/X/C` 一律不拦截（交输入法，不写剪贴板、不改选区）。
- **同步持闸**（`frozen_by_external_commit`，外部提交期间）不写剪贴板、不改正文（与既有粘贴闸一致）。
- IME 组合中 Ctrl+方向键不处理，交输入法；标题栏输入法组合时点击/拖选不动 marked。

## 正文右键菜单

- 普通正文：**剪切 / 复制 / 粘贴 / 全选** 四行，分隔线后保留「插入 → 表格 / 模板…」；
  普通链接上仍是「打开链接 / 复制链接 / 复制 Markdown」（不变）。
- 菜单项 selector：`editor-context-cut` / `-copy` / `-paste` / `-select-all` / `-insert-table` /
  `-insert-template`；菜单本体 `editor-context-menu`。
- 动作在 **mouse-down** 执行，随后菜单关闭并吞掉同一次手势的 mouse-up；**不移动正文 caret**
  （保留一帧命中矩形放行窗口级监听，下一帧 render 清空）。
- 菜单高度**按实际行数计算**（`context_menu_height(rows, headers, separators)`），与
  `context_menu_rect` 同源；位置仍夹在编辑器视口内。`theme::EDITOR_CONTEXT_MENU_HEIGHT/LINK_HEIGHT`
  不再被使用（常量保留，未删除以免影响其它引用）。
- 菜单里的动作复用键盘路径：剪切/复制/全选与 `Ctrl+X/C/A` 是同一实现；粘贴调用
  `paste_from_clipboard(false, cx)`（不经过 `&mut Window`）。

## 选区上输入成对符号

- 规则是纯函数 `crates/app/src/editor/pair.rs::selection_pair_for_typed`：只接受**恰好一个字符**
  的 `(`→`)`、`[`→`]`、`{`→`}`、`<`→`>`、`` ` ``→`` ` ``；折叠 caret 一律不配对。
- 命中条件（`insert_text_inner`，在反引号自动补全**之前**）：平台打字（`allow_backtick`）、
  选区非空、当前选区两端所在行不是 FencedCode/IndentedCode/Table/Html。
- 执行走 `EditorController::wrap_selection`：**一次** `compose_edits`（两条插入）→ 一个
  `EditRequest`/一个撤销组；选区保留在**内层**文本上（两端各右移 `open` 的 scalar 数，方向保持）。
- 折叠 caret 的反引号配对仍由既有反引号逻辑处理（`headless_backtick` 不变）；代码块/表格内输入
  成对符号是普通替换（不补另一侧）。

## 图片直接复制

- 选中图片对象后 `Ctrl+C`（或右键「复制」）：从 `ImageService::asset_bytes(hash)` 只读取**原始
  容器字节**（不解码、不跨线程），用 `ImportImageFormat::sniff` 判格式并映射到
  `gpui::ImageFormat`（Png/Jpeg/Webp/Gif/Bmp）。
- 写出的 `ClipboardItem` 含两项：`ClipboardEntry::Image`（图片，供其它应用粘贴）+
  `ClipboardEntry::String`（该图片完整 Markdown 源码 + `MARKDOWN_METADATA_PREFIX` 元数据，
  粘回本应用按 Markdown 还原）。成功时提示「已复制图片」。
- 资产字节不可读 / 格式未知时**退回**既有 Markdown 复制（不会静默丢失）。
- 未选中图片时普通选区复制仍是文本（不带图片条目）。

## 焦点与 caret

- 标题输入框获得焦点时，正文 **不画 caret**（修复“标题一个光标、正文又一个光标”）；提交/取消标题后焦点还给正文。
- 正文 caret 约 **530 ms** 闪烁：复用 50 ms `pump` 推进相位（不为光标单独起 timer）；按键/点击/移动/聚焦失焦都立刻回到可见并重新计时，IME 组合期间常亮。
- IME preedit 会先插入临时 **display 文本**再折行：组合串占据真实宽度，后续文字被推移/折行（Obsidian 式），不再盖在已有文字上。本帧**唯一** caret 画在组合串末尾，起点不重复画；preedit 下划线与 caret 闪烁相互独立。
- 组合期间 `EditorElement` 用 `EditorView::composition_display()` 的临时文本布局，`Controller` 的 source/投影/选区坐标不变；空选区替换可视化删除选区文本，提交/取消后下一帧回到正常布局。跨换行替换也进入临时布局，行度量沿用原 display 行，提交后修正。
- 标题/重命名输入框 caret 同样约 **530 ms** 闪烁（独立 timer，输入/点击/移动重置；`caret_blink_visible` 供 headless 断言）。
- 组合串进入临时布局后，`compose_style_runs` 会删除选区样式、插入 Plain preedit、平移后缀样式；空 spans 仍要有覆盖全文的 Plain run（GPUI 0.10 `shape_line` 零字形回归）。

## 标题编辑样式与 About

- 标题非编辑态与编辑态统一 **28px BOLD**；编辑输入框占满 **48px 行高**（`is_large_title()`
  时 `style.size.height = relative(1.0)`），所以点击后文字基线不跳、不再「上移 7px」。
- 标题与编辑输入框都挂 **`cursor_text()`** 文本光标（不再用手形指针）。
- 设置 →「关于」版本文案为 **`menghunote {version}（GPUI Kit {gpui_kit_version}；SQLite 单库为持久化真源）`**，
  其中 `gpui_kit_version` 由 `crates/app/build.rs` 从 `Cargo.lock` 中实际解算的 `gpui-kit`
  版本解析并注入（`MENGHUNOTE_GPUI_KIT_VERSION`），不再手写版本号；中英 catalog
  （zh-CN / en）共用同一占位符，升级依赖后自动跟随。

## 测试

- `headless_pointer_and_format`：mouse-up、Shift+单击、拖拽、Ctrl+B/I；**正文双击**选 ASCII 词 /
  CJK 连续词 / 标点只选自身、双击后轻微拖动不塌成 caret、双击链接仍打开。
- `headless_clipboard`：`Ctrl+A` 从 frontmatter 之后全选（空文档不 panic）、`Ctrl+X` 复制+删除+
  一次撤销、无选区不写剪贴板、IME 组合态 `Ctrl+A` 不动选区、选中图片 `Ctrl+C` 写图片字节 +
  Markdown 文本项、普通选区复制仍是文本。
- `headless_pairs`：五种成对符号包裹选区（内层选区保持、一次撤销）、折叠 caret 不配对、
  代码块内不配对。
- `headless_context_menu`：正文菜单四项都在；右键剪切（删源码 + 剪贴板 + 菜单消失 + 一次撤销）、
  右键全选、右键粘贴（在 caret 插入）；既有「插入 → 表格」用例保持。
- `headless_editor_shortcuts`：按词移动/选择、Ctrl+L、Ctrl+Home/End、Esc 折叠。
- `headless_note_title`：点击定位、拖选（正/反向/越界）、Ctrl+A/C/V（标题侧）。
- `word_select::tests::double_click_word_range_handles_cjk_ascii_and_punctuation`：CJK+ASCII 同词、
  空白只选自身、emoji 不并词；`editor::pair::tests`：五种符号/折叠 caret/多字符。
- `headless_ime_preedit`：F8 preedit 进入绘制路径、插入布局文本推移后续文字、串尾 caret 位置、取消无残留。
- `headless_backtick`：折叠 caret 反引号规则不变（成对插入/跳过/围栏/IME 不触发）。
