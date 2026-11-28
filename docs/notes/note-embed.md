# 普通笔记转写 `![[note]]`（第一版）

> 2026-11-28。用户选定「完整正文转写」；画布 `.excalidraw` / 数据库 `.base` 仍是
> 原有预览，本文只覆盖**普通笔记**。

## 语法与投影

- 整行独占的 `![[目标笔记]]` / `![[目标笔记#标题]]` 投影成**整行 Object**；
  混排、引用、列表、代码块、表格里的 `![[...]]` 不投影（保持源码）。
- 目标不再要求 `.excalidraw` / `.base` 后缀：`![[笔记]]`、`![[笔记.md]]` 都是普通
  笔记转写；`EmbedKind::Note` 由 `crates/markdown` 判定，`EditorController` 仍用
  统一的 `ObjectKind::Drawing`（"整行嵌入"）承载，app 再按 kind 分支渲染。
- 已知媒体后缀（`.png/.jpg/.jpeg/.gif/.webp/.svg/.pdf/.mp3/.mp4/.wav/.ogg/.webm`）
  继续按普通文本：wiki 图片/附件嵌入尚未实现，不能误报成“笔记不存在”。
- 目标带 `#标题` 时：转写仍显示整篇目标笔记；点击打开目标后滚动到该标题
  （`EditorView::scroll_to_heading`，与 `[[Note#标题]]` 同一路径）。
- 第一版 `|别名` 不参与渲染；后续可做别名标题/折叠。

## 渲染

- **只读转写**：宿主（`AppShell::ensure_note_embed`）为目标正文开一个独立
  `SessionDriver` + `EditorView`（`EditorView::new_read_only`），复用完整 Markdown
  渲染（标题/列表/表格/图片/Mermaid/嵌入等），只读：
  - 不接收键盘/鼠标编辑、不聚焦、不显示 caret；
  - 写回类路径关闭（引用对账、粘贴/拖放、源码编辑、工具条、右键菜单）；
  - 保留内部滚动（默认高度 **360px**；右上角常驻「放大」按钮点击后 **720px**，
    再点恢复；超出部分在转写块内滚动）；
  - 子视图**禁止继续嵌套转写**（`set_note_embeds_enabled(false)`），避免循环和
    多会话爆炸；目标里的 `![[...]]` 只显示占位。
- **块外观**：整行块（`ObjectPaint.rect` 铺满内容宽），外层 1px 边 + 圆角；
  右上角常驻「放大」按钮（与内嵌画布同一套 `maximize-2` 图标），只切换高度，
  不打开目标笔记；
  未注入/失败时显示「笔记转写加载中…」/「笔记不存在」等占位文案。
- **点击**：转写块任意位置由只读子视图发 `WikiLinkRequested`，宿主走 wiki 打开
  路径；自嵌入 / 正在编辑的笔记不创建子视图，只写占位文案（避免同一文档双会话）。
- **重命名联动**：`rename_links` 的 `drawing_embed_sources_for_title` 扫描所有
  `![[...]]`（含普通笔记目标）；改名时保留路径前缀/别名，`![[旧笔记]]` 自动改
  新标题（storage 测试 `note_embed_sources_are_scanned_and_rewritten`）。

## 生命周期

- 子视图由 `AppShell.embedded_notes` 持有（`Entity<EditorView>` + 事件订阅）；
  父 `EditorView` 只按 key（`target + line`）渲染绝对定位块。
- 切换/关闭活动笔记时清空 `embedded_notes`，子视图与独立正文会话一起释放。
- 目标缺失/打开失败只写占位，不阻塞父笔记；不会自动建笔记。

## 已知限制

- 默认 360px / 展开 720px，内部滚动；后续可做按内容高度自适应。
- 只做整篇转写，不支持 Obsidian 的 `^块` 引用、选择性章节转写、可编辑嵌入。
- 子视图不递归嵌套（第一版明确）；目标含嵌套 `![[...]]` 时显示「嵌套转写暂不支持」占位。
- `|别名` 不参与显示；后续再做。
- 转写子视图不参与搜索/图谱/反向链接（links 派生表仍只记 wiki 链接）。

## 验证

- `crates/markdown`：`drawing_tests` 48 个（普通笔记目标 kind=Note、非法写法保持纯文本）；
- `crates/editor`：`drawing_tests` 含普通笔记 Object 投影；
- `crates/storage`：`rename_links` 11 个（新增 note embed 改名联动）；
- `crates/app/tests/headless_note_embed.rs` **5** 个：
  `note_embed_renders_readonly_transcription_and_opens_target`、
  `note_embed_zoom_button_expands_without_opening_target`、
  `missing_note_embed_shows_error_and_keeps_source`、
  `note_embed_does_not_recurse_into_target_embeds`、
  `self_note_embed_shows_error_without_second_session`。
