# 正文字体：比例字体（2026-11-23）

## 问题

编辑器正文/标题此前统一使用 **Consolas**（等宽）。等宽字体的 U+0020 固定约
1/2 em，中英混排时空格明显比 Obsidian 宽；用户给出的对比截图里
`- [ ]`、英文单词之间都能看到“空隙过大”。

## 结论

- 正文、标题、侧栏、设置页等 UI 字体改为 **Microsoft YaHei UI**（比例字体，
  Windows 自带，拉丁与中文同一族，避免逐字回退造成的基线/字宽漂移）；
- **代码块与行内代码仍用 Consolas**（`theme::MONO_FAMILY` / `code_block_font()`），
  列对齐、语法高亮与制表符宽度不受影响；
- 字号、行高、内边距不变（`FONT_SIZE=15`、`DEFAULT_LINE_HEIGHT=22`），
  只改变字宽与空格宽度；因此折行位置会变，但布局的“行高/行顶”契约不变。

## 代码位置

| 位置 | 说明 |
| --- | --- |
| `crates/app/src/editor/theme.rs` | `FONT_FAMILY`（比例）/ `MONO_FAMILY`（等宽） |
| `crates/app/src/editor/glyph.rs` | 正文按 `theme::font()` shaping；代码块/行内代码用 mono |
| `crates/app/src/sidebar_rename.rs` | 标题输入框与正文同一字体 |

## 影响与测试

- 折行、光标 x 坐标、对象行缩进按**真实 shaping** 计算，没有写死字宽；
  headless 测试使用同一套 shaping，因此断言仍成立。
- 回归命令：

```bash
cargo test -p menghunote-app --no-fail-fast
cargo test -p menghunote-editor -p menghunote-markdown -p menghunote-i18n
```

- 真实 Windows 观感（DPI、字体回退、中文粗体）仍需真机确认。
