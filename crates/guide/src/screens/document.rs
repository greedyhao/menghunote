//! 编辑器正文的"迷你排版器"。
//!
//! 真实编辑器是**逐行**布局的（Typora 式：一行源码 = 一个行盒，标题只是字号更大），
//! 没有块间距。这里照抄同一套规则：
//!
//! - 行高 = `round(字号 × 1.5)`（`editor::theme::line_height_for`）；
//! - 正文 15/22、H1 26/39、H2 22/33、H3 19/29、H4 17/26、H5–H6 16/24；
//! - 列表每层缩进 24、引用每层缩进 16 + 竖条 3 + 间距 6；
//! - 代码块灰底 4px 圆角、等宽 13/20；
//! - 表格表头 28、数据行 26、单元格 13px、左右内边距 8。
//!
//! 这样画出来的"截图"和真实排版是同一套数值，改版式时只需要改 `tokens::METRICS`。

use crate::color::Color;
use crate::icons::{icon, Icon};
use crate::scene::{Align, Kind, Node, Scene};
use crate::text::{self, Weight};
use crate::tokens::{Palette, METRICS};

/// 正文里的一行。
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// 标题（`level` = 1..=6）。
    Heading {
        /// 级别。
        level: u8,
        /// 文本。
        text: String,
    },
    /// 普通段落。
    Paragraph(String),
    /// 带行内样式的段落（粗体/斜体/行内代码/链接）。
    Rich(Vec<Span>),
    /// 列表项。
    ListItem {
        /// 缩进层级（0 起）。
        depth: usize,
        /// 是否有序列表（否则是圆点）。
        ordered: bool,
        /// 序号（有序列表用）。
        index: usize,
        /// 文本。
        text: String,
    },
    /// 任务项。
    Task {
        /// 缩进层级。
        depth: usize,
        /// 是否勾选。
        checked: bool,
        /// 文本。
        text: String,
    },
    /// 引用。
    Quote {
        /// 缩进层级。
        depth: usize,
        /// 文本。
        text: String,
    },
    /// 代码块。
    Code {
        /// 语言标签（右上角显示）。
        lang: String,
        /// 代码行。
        lines: Vec<String>,
    },
    /// 表格。
    Table {
        /// 表头。
        header: Vec<String>,
        /// 数据行。
        rows: Vec<Vec<String>>,
        /// 选中的单元格 `(行, 列)`（含表头，0 起）。
        selected: Option<(usize, usize)>,
    },
    /// 图片/附件对象。
    Image {
        /// 替代文字（显示在占位框里）。
        alt: String,
        /// 框高。
        height: f32,
        /// 是否处于选中态（显示悬浮工具条）。
        selected: bool,
    },
    /// Mermaid 图（用占位框 + 源码表示）。
    Mermaid {
        /// 源码行。
        source: Vec<String>,
    },
    /// 分隔线。
    Rule,
    /// 空行。
    Blank,
}

impl Line {
    /// 便捷构造：一级标题。
    #[must_use]
    pub fn h1(text: impl Into<String>) -> Self {
        Self::Heading {
            level: 1,
            text: text.into(),
        }
    }

    /// 便捷构造：二级标题。
    #[must_use]
    pub fn h2(text: impl Into<String>) -> Self {
        Self::Heading {
            level: 2,
            text: text.into(),
        }
    }

    /// 便捷构造：三级标题。
    #[must_use]
    pub fn h3(text: impl Into<String>) -> Self {
        Self::Heading {
            level: 3,
            text: text.into(),
        }
    }

    /// 便捷构造：段落。
    #[must_use]
    pub fn p(text: impl Into<String>) -> Self {
        Self::Paragraph(text.into())
    }

    /// 便捷构造：无序列表项。
    #[must_use]
    pub fn bullet(depth: usize, text: impl Into<String>) -> Self {
        Self::ListItem {
            depth,
            ordered: false,
            index: 0,
            text: text.into(),
        }
    }

    /// 便捷构造：有序列表项。
    #[must_use]
    pub fn numbered(depth: usize, index: usize, text: impl Into<String>) -> Self {
        Self::ListItem {
            depth,
            ordered: true,
            index,
            text: text.into(),
        }
    }

    /// 便捷构造：任务项。
    #[must_use]
    pub fn task(depth: usize, checked: bool, text: impl Into<String>) -> Self {
        Self::Task {
            depth,
            checked,
            text: text.into(),
        }
    }

    /// 便捷构造：引用。
    #[must_use]
    pub fn quote(depth: usize, text: impl Into<String>) -> Self {
        Self::Quote {
            depth,
            text: text.into(),
        }
    }
}

/// 行内片段样式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanStyle {
    /// 普通正文。
    Normal,
    /// 粗体（`**text**`）。
    Bold,
    /// 斜体（`*text*`）。
    Italic,
    /// 行内代码（`` `code` ``）。
    Code,
    /// 链接（`[text](url)` 或 `[[wiki]]`）。
    Link,
    /// 删除线（`~~text~~`）。
    Strike,
    /// 未解析的 wiki 链接（灰色波浪线）。
    Unresolved,
}

/// 行内片段。
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    /// 文本。
    pub text: String,
    /// 样式。
    pub style: SpanStyle,
}

impl Span {
    /// 普通文本。
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: SpanStyle::Normal,
        }
    }

    /// 粗体。
    #[must_use]
    pub fn bold(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: SpanStyle::Bold,
        }
    }

    /// 斜体。
    #[must_use]
    pub fn italic(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: SpanStyle::Italic,
        }
    }

    /// 行内代码。
    #[must_use]
    pub fn code(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: SpanStyle::Code,
        }
    }

    /// 链接。
    #[must_use]
    pub fn link(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: SpanStyle::Link,
        }
    }

    /// 未解析的 wiki 链接。
    #[must_use]
    pub fn unresolved(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: SpanStyle::Unresolved,
        }
    }

    /// 删除线。
    #[must_use]
    pub fn strike(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: SpanStyle::Strike,
        }
    }
}

/// 标题字号（与 `editor::theme::heading_font_size` 一致）。
#[must_use]
pub fn heading_size(level: u8) -> f32 {
    match level {
        1 => 26.0,
        2 => 22.0,
        3 => 19.0,
        4 => 17.0,
        _ => 16.0,
    }
}

/// 行高（与 `editor::theme::line_height_for` 一致）。
#[must_use]
pub fn line_height(size: f32) -> f32 {
    (size * 1.5).round().max(1.0)
}

/// 正文渲染结果：占用的总高度。
pub struct Rendered {
    /// 内容底部 y。
    pub bottom: f32,
}

/// 把一组行画进场景。
#[allow(clippy::too_many_arguments)]
pub fn render(
    scene: &mut Scene,
    lines: &[Line],
    x: f32,
    top: f32,
    width: f32,
    palette: &Palette,
) -> Rendered {
    let mut y = top;
    for line in lines {
        y = render_line(scene, line, x, y, width, palette);
    }
    Rendered { bottom: y }
}

fn render_line(
    scene: &mut Scene,
    line: &Line,
    x: f32,
    y: f32,
    width: f32,
    palette: &Palette,
) -> f32 {
    match line {
        Line::Heading { level, text } => {
            let size = heading_size(*level);
            let height = line_height(size);
            let text_top = y + (height - size) / 2.0;
            scene.push(Node::text(text.clone(), x, text_top, size, palette.text));
            y + height
        }
        Line::Paragraph(text) => {
            let height = METRICS.line_height;
            let text_top = y + (height - METRICS.font_size) / 2.0;
            let lines = text::wrap(text, width, METRICS.font_size, Weight::Normal);
            for (index, line) in lines.iter().enumerate() {
                scene.push(Node::text(
                    line.clone(),
                    x,
                    text_top + index as f32 * height,
                    METRICS.font_size,
                    palette.text,
                ));
            }
            y + height * lines.len() as f32
        }
        Line::Rich(spans) => {
            let height = METRICS.line_height;
            let size = METRICS.font_size;
            let mut cursor = x;
            for span in spans {
                let weight = match span.style {
                    SpanStyle::Bold => Weight::Bold,
                    _ => Weight::Normal,
                };
                let color = match span.style {
                    SpanStyle::Link => palette.link,
                    SpanStyle::Code => palette.text,
                    SpanStyle::Normal | SpanStyle::Bold | SpanStyle::Italic => palette.text,
                    SpanStyle::Strike | SpanStyle::Unresolved => palette.text_muted,
                };
                let width = text::measure(&span.text, size, weight) * italic_factor(span.style);
                let text_top = y + (height - size) / 2.0;
                if span.style == SpanStyle::Code {
                    scene.push(
                        Node::rounded(cursor - 2.0, text_top - 1.5, width + 4.0, size + 3.0, 3.0)
                            .fill(palette.code_bg),
                    );
                }
                scene.push(
                    Node::text(span.text.clone(), cursor, text_top, size, color)
                        .weight(weight)
                        .mono_if(span.style == SpanStyle::Code)
                        .italic_if(span.style == SpanStyle::Italic),
                );
                if span.style == SpanStyle::Unresolved {
                    scene.push(
                        Node::path(wavy_path(cursor, text_top + size + 2.0, width, 2.0, 1.2))
                            .stroke(palette.text_disabled, 1.0),
                    );
                }
                if span.style == SpanStyle::Strike {
                    scene.push(
                        Node::line(
                            cursor,
                            text_top + size * 0.55,
                            cursor + width,
                            text_top + size * 0.55,
                        )
                        .stroke(palette.text_muted, 1.0),
                    );
                }
                cursor += width;
            }
            y + height
        }
        Line::ListItem {
            depth,
            ordered,
            index,
            text,
        } => {
            let height = METRICS.line_height;
            let indent = *depth as f32 * METRICS.list_indent;
            let marker = if *ordered {
                format!("{}.", index + 1)
            } else {
                "•".to_owned()
            };
            let text_top = y + (height - METRICS.font_size) / 2.0;
            // marker 右对齐到 gutter 右边界，正文从 gutter 之后开始。
            scene.push(
                Node::text(
                    marker,
                    x + indent + 18.0,
                    text_top,
                    METRICS.font_size,
                    palette.text_muted,
                )
                .align(Align::Right),
            );
            let body_x = x + indent + 24.0;
            let lines = text::wrap(
                text,
                width - indent - 24.0,
                METRICS.font_size,
                Weight::Normal,
            );
            for (line_index, line) in lines.iter().enumerate() {
                scene.push(Node::text(
                    line.clone(),
                    body_x,
                    text_top + line_index as f32 * height,
                    METRICS.font_size,
                    palette.text,
                ));
            }
            y + height * lines.len() as f32
        }
        Line::Task {
            depth,
            checked,
            text,
        } => {
            let height = METRICS.line_height;
            let indent = *depth as f32 * METRICS.list_indent;
            let box_size = (METRICS.line_height - 8.0).min(METRICS.task_box);
            let box_y = y + (height - box_size) / 2.0;
            let box_x = x + indent + 4.0;
            let (fill, border) = if *checked {
                (palette.task_box_checked_bg, palette.task_box_checked_border)
            } else {
                (palette.task_box_bg, palette.task_box_border)
            };
            scene.push(
                Node::rounded(box_x, box_y, box_size, box_size, METRICS.task_box_radius)
                    .fill(fill)
                    .stroke(border, 1.5),
            );
            if *checked {
                scene.push(icon(
                    Icon::Check,
                    box_x + 2.5,
                    box_y + 2.5,
                    box_size - 5.0,
                    palette.task_box_check,
                ));
            }
            let body_x = box_x + box_size + 8.0;
            let text_top = y + (height - METRICS.font_size) / 2.0;
            let color = if *checked {
                palette.text_muted
            } else {
                palette.text
            };
            let lines = text::wrap(text, x + width - body_x, METRICS.font_size, Weight::Normal);
            for (line_index, line) in lines.iter().enumerate() {
                scene.push(Node::text(
                    line.clone(),
                    body_x,
                    text_top + line_index as f32 * height,
                    METRICS.font_size,
                    color,
                ));
            }
            y + height * lines.len() as f32
        }
        Line::Quote { depth, text } => {
            let height = METRICS.line_height;
            let indent = *depth as f32 * METRICS.quote_indent;
            let bar_x = x + indent;
            let body_x = bar_x + METRICS.quote_bar_w + METRICS.quote_bar_gap;
            let lines = text::wrap(text, x + width - body_x, METRICS.font_size, Weight::Normal);
            let block_height = height * lines.len() as f32;
            scene.push(
                Node::rect(bar_x, y + 2.0, METRICS.quote_bar_w, block_height - 4.0)
                    .fill(palette.quote_border),
            );
            let text_top = y + (height - METRICS.font_size) / 2.0;
            for (line_index, line) in lines.iter().enumerate() {
                scene.push(Node::text(
                    line.clone(),
                    body_x,
                    text_top + line_index as f32 * height,
                    METRICS.font_size,
                    palette.quote_text,
                ));
            }
            y + block_height
        }
        Line::Code { lang, lines } => {
            let code_size = METRICS.font_size;
            let code_line = METRICS.line_height;
            let pad = 8.0;
            let block_height = lines.len() as f32 * code_line + pad * 2.0;
            scene.push(
                Node::rounded(x, y, width, block_height, METRICS.code_radius).fill(palette.code_bg),
            );
            // 右上角「复制」按钮（只在光标离开代码块时浮出，这里按“已浮出”画）。
            let copy_w = 26.0;
            let copy_h = 22.0;
            let copy_x = x + width - copy_w - 4.0;
            let copy_y = y + 4.0;
            scene.push(
                Node::rounded(copy_x, copy_y, copy_w, copy_h, 4.0)
                    .fill(palette.surface)
                    .stroke(palette.object_toolbar_border, 1.0),
            );
            scene.push(icon(
                Icon::Copy,
                copy_x + 6.0,
                copy_y + 4.0,
                14.0,
                palette.object_toolbar_text,
            ));
            let _ = lang;
            let mut code_y = y + pad;
            for code in lines {
                // 极简高亮：整行注释用注释色，其余用正文色（真实编辑器有完整
                // syntect 着色，手册不追求逐 token 一致）。
                let trimmed = code.trim_start();
                let color = if trimmed.starts_with("//") || trimmed.starts_with('#') {
                    palette.syntax_comment
                } else {
                    palette.text
                };
                let mut node = Node::text(code.clone(), x + pad, code_y, code_size, color).mono();
                // 长行不越过复制按钮：截断到按钮左侧。
                if let Kind::Text { text, .. } = &mut node.kind {
                    *text = text::truncate(
                        text,
                        width - pad - copy_w - 12.0,
                        code_size,
                        Weight::Normal,
                    );
                }
                scene.push(node);
                code_y += code_line;
            }
            y + block_height
        }
        Line::Table {
            header,
            rows,
            selected,
        } => {
            let columns = header.len().max(1);
            let cell_pad = METRICS.table_cell_pad_x;
            let column_width = (width / columns as f32).max(56.0);
            let table_width = column_width * columns as f32;
            let mut row_y = y;
            // 表头
            scene.push(
                Node::rect(x, row_y, table_width, METRICS.table_header_h)
                    .fill(palette.table_header_bg),
            );
            for (column, label) in header.iter().enumerate() {
                let cell_x = x + column as f32 * column_width;
                if Some((0, column)) == *selected {
                    scene.push(
                        Node::rect(cell_x, row_y, column_width, METRICS.table_header_h)
                            .fill(palette.table_cell_selected_bg),
                    );
                }
                scene.push(Node::text(
                    label.clone(),
                    cell_x + cell_pad,
                    row_y + (METRICS.table_header_h - METRICS.table_font_size) / 2.0,
                    METRICS.table_font_size,
                    palette.text,
                ));
            }
            row_y += METRICS.table_header_h;
            for (row_index, row) in rows.iter().enumerate() {
                scene.push(
                    Node::rect(x, row_y, table_width, METRICS.table_row_h).fill(palette.table_bg),
                );
                for column in 0..columns {
                    let cell_x = x + column as f32 * column_width;
                    if Some((row_index + 1, column)) == *selected {
                        scene.push(
                            Node::rect(cell_x, row_y, column_width, METRICS.table_row_h)
                                .fill(palette.table_cell_selected_bg),
                        );
                    }
                    if let Some(value) = row.get(column) {
                        scene.push(Node::text(
                            value.clone(),
                            cell_x + cell_pad,
                            row_y + (METRICS.table_row_h - METRICS.table_font_size) / 2.0,
                            METRICS.table_font_size,
                            palette.text,
                        ));
                    }
                }
                row_y += METRICS.table_row_h;
            }
            // 网格线（最后画，压在单元格底色上）。
            let table_height = METRICS.table_header_h + METRICS.table_row_h * rows.len() as f32;
            scene.push(
                Node::rect(x, y, table_width, table_height)
                    .stroke(palette.table_border, METRICS.table_border_w),
            );
            for column in 1..columns {
                let cell_x = x + column as f32 * column_width;
                scene.vline(cell_x, y, y + table_height, palette.table_border);
            }
            scene.hline(
                x,
                x + table_width,
                y + METRICS.table_header_h,
                palette.table_border,
            );
            for row in 1..rows.len() {
                let line_y = y + METRICS.table_header_h + METRICS.table_row_h * row as f32;
                scene.hline(x, x + table_width, line_y, palette.table_border);
            }
            if let Some((row, column)) = *selected {
                let cell_x = x + column as f32 * column_width;
                let cell_y = if row == 0 {
                    y
                } else {
                    y + METRICS.table_header_h + METRICS.table_row_h * (row - 1) as f32
                };
                let cell_h = if row == 0 {
                    METRICS.table_header_h
                } else {
                    METRICS.table_row_h
                };
                scene.push(
                    Node::rect(cell_x, cell_y, column_width, cell_h)
                        .stroke(palette.table_cell_selected_border, 2.0),
                );
            }
            y + table_height
        }
        Line::Image {
            alt,
            height,
            selected,
        } => {
            let box_height = *height;
            scene.push(
                Node::rounded(x, y, width, box_height, METRICS.object_radius)
                    .fill(palette.object_placeholder_bg)
                    .stroke(palette.object_placeholder_border, 1.0),
            );
            scene.push(
                Node::text(
                    alt.clone(),
                    x + width / 2.0,
                    y + (box_height - METRICS.object_label_size) / 2.0,
                    METRICS.object_label_size,
                    palette.object_label_color,
                )
                .align(Align::Center),
            );
            if *selected {
                // 悬浮工具条：两枚 28×28 圆角按钮，贴在图片右上角上方。
                let toolbar_w = METRICS.object_toolbar_button_w * 2.0 + 4.0;
                let toolbar_x = x + width - toolbar_w;
                let toolbar_y = y - METRICS.object_toolbar_h - 4.0;
                scene.push(
                    Node::rounded(
                        toolbar_x,
                        toolbar_y,
                        toolbar_w,
                        METRICS.object_toolbar_h,
                        6.0,
                    )
                    .fill(palette.object_toolbar_bg)
                    .stroke(palette.object_toolbar_border, 1.0),
                );
                scene.push(icon(
                    Icon::Search,
                    toolbar_x + 6.0,
                    toolbar_y + 6.0,
                    16.0,
                    palette.object_toolbar_text,
                ));
                scene.push(icon(
                    Icon::Code,
                    toolbar_x + METRICS.object_toolbar_button_w + 10.0,
                    toolbar_y + 6.0,
                    16.0,
                    palette.object_toolbar_text,
                ));
                scene.push(
                    Node::rounded(x, y, width, box_height, METRICS.object_radius)
                        .stroke(palette.object_selected_border, 2.0),
                );
            }
            y + box_height
        }
        Line::Mermaid { source } => {
            let box_height = 120.0;
            scene.push(
                Node::rounded(x, y, width, box_height, METRICS.object_radius)
                    .fill(palette.mermaid_placeholder_bg),
            );
            let mut code_y = y + 12.0;
            for code in source {
                scene.push(
                    Node::text(
                        code.clone(),
                        x + 12.0,
                        code_y,
                        13.0,
                        palette.mermaid_placeholder_text,
                    )
                    .mono(),
                );
                code_y += 20.0;
            }
            y + box_height
        }
        Line::Rule => {
            scene.hline(x, x + width, y + 8.0, palette.border);
            y + 17.0
        }
        Line::Blank => y + METRICS.line_height,
    }
}

/// 画一个"行内代码"样式的片段（正文里用）。
#[must_use]
pub fn inline_code(text: &str, x: f32, top: f32, size: f32, palette: &Palette) -> Vec<Node> {
    let width = text::measure(text, size, Weight::Normal) + 8.0;
    vec![
        Node::rounded(x, top - 1.0, width, size + 4.0, 3.0).fill(palette.code_bg),
        Node::text(text, x + 4.0, top, size, palette.text).mono(),
    ]
}

/// 画一个"选中高亮"的文本片段（搜索命中用）。
#[must_use]
pub fn highlight_span(
    text: &str,
    x: f32,
    top: f32,
    size: f32,
    palette: &Palette,
) -> (Vec<Node>, f32) {
    let width = text::measure(text, size, Weight::Normal);
    (
        vec![
            Node::rounded(x, top - 1.0, width + 2.0, size + 3.0, 2.0)
                .fill(palette.search_highlight_bg),
            Node::text(text, x + 1.0, top, size, palette.search_highlight_text),
        ],
        width,
    )
}

/// 颜色便捷：把透明度压到某个比例（遮罩下的界面）。
#[must_use]
pub fn dim(color: Color, amount: f32) -> Color {
    color.mix(Color::rgb(0x00_00_00), amount)
}

/// 斜体在多数无衬线字体里略窄。
fn italic_factor(style: SpanStyle) -> f32 {
    if style == SpanStyle::Italic {
        0.97
    } else {
        1.0
    }
}

/// 波浪线路径（未解析链接的下划线）。
fn wavy_path(x: f32, y: f32, width: f32, period: f32, amplitude: f32) -> String {
    let mut d = format!("M{} {}", crate::svg::num(x), crate::svg::num(y));
    let mut cursor = x;
    let mut up = true;
    while cursor < x + width {
        cursor = (cursor + period).min(x + width);
        let dy = if up { amplitude } else { -amplitude };
        let mid = cursor - period / 2.0;
        d.push_str(&format!(
            " Q{} {} {} {}",
            crate::svg::num(mid),
            crate::svg::num(y + dy * 2.0),
            crate::svg::num(cursor),
            crate::svg::num(y)
        ));
        up = !up;
    }
    d
}
