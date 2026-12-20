//! 场景图：手册里每张界面图都是一棵「矩形/文字/线条/路径」组成的树。
//!
//! 刻意做得比 GPUI 的元素树小得多——手册只需要"看起来像界面"的静态图，
//! 不需要布局引擎、命中测试或动画。所有坐标都是**绝对像素**（原点在左上角），
//! 由各个界面构建器自己算好，这样生成出来的 SVG 数值完全确定。

use crate::color::Color;
use crate::text::{self, Weight};

/// 水平对齐方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// 左对齐：`x` 是左边界。
    #[default]
    Left,
    /// 居中：`x` 是水平中心。
    Center,
    /// 右对齐：`x` 是右边界。
    Right,
}

/// 描边。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// 颜色。
    pub color: Color,
    /// 线宽（像素）。
    pub width: f32,
}

impl Stroke {
    /// 构造描边。
    #[must_use]
    pub fn new(color: Color, width: f32) -> Self {
        Self { color, width }
    }
}

/// 图形的几何内容。
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// 矩形（`radius > 0` 时是圆角矩形）。
    Rect {
        /// 左上角 x。
        x: f32,
        /// 左上角 y。
        y: f32,
        /// 宽。
        w: f32,
        /// 高。
        h: f32,
    },
    /// 线段。
    Line {
        /// 起点 x。
        x1: f32,
        /// 起点 y。
        y1: f32,
        /// 终点 x。
        x2: f32,
        /// 终点 y。
        y2: f32,
    },
    /// 圆。
    Circle {
        /// 圆心 x。
        cx: f32,
        /// 圆心 y。
        cy: f32,
        /// 半径。
        r: f32,
    },
    /// 任意 SVG path（图标、箭头）。
    Path {
        /// `d` 属性。
        d: String,
    },
    /// 单行文本。
    Text {
        /// 文本内容。
        text: String,
        /// 对齐基准 x（含义随 [`Align`] 变化）。
        x: f32,
        /// 行盒顶部 y（不是基线；序列化时换算）。
        top: f32,
        /// 字号（像素）。
        size: f32,
        /// 字重。
        weight: Weight,
        /// 是否等宽字体。
        mono: bool,
        /// 是否斜体。
        italic: bool,
        /// 水平对齐。
        align: Align,
    },
    /// 一组节点（可整体设置透明度）。
    Group {
        /// 子节点，按绘制顺序排列。
        children: Vec<Node>,
    },
    /// 裁剪区（圆角裁剪）。
    Clip {
        /// 左上角 x。
        x: f32,
        /// 左上角 y。
        y: f32,
        /// 宽。
        w: f32,
        /// 高。
        h: f32,
        /// 圆角。
        radius: f32,
        /// 子节点。
        children: Vec<Node>,
    },
}

/// 场景图节点。
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// 几何内容。
    pub kind: Kind,
    /// 填充色（`None` = 不填充）。
    pub fill: Option<Color>,
    /// 描边。
    pub stroke: Option<Stroke>,
    /// 圆角半径（仅 [`Kind::Rect`] / [`Kind::Clip`] 使用）。
    pub radius: f32,
    /// 虚线样式（空 = 实线）。
    pub dash: Vec<f32>,
    /// 整体透明度（1.0 = 不透明）。
    pub opacity: f32,
    /// 可选的 SVG `transform`（图标缩放/平移用）。
    pub transform: Option<String>,
}

impl Node {
    fn bare(kind: Kind) -> Self {
        Self {
            kind,
            fill: None,
            stroke: None,
            radius: 0.0,
            dash: Vec::new(),
            opacity: 1.0,
            transform: None,
        }
    }

    /// 矩形。
    #[must_use]
    pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self::bare(Kind::Rect { x, y, w, h })
    }

    /// 圆角矩形。
    #[must_use]
    pub fn rounded(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Self {
        let mut node = Self::rect(x, y, w, h);
        node.radius = radius;
        node
    }

    /// 线段。
    #[must_use]
    pub fn line(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self::bare(Kind::Line { x1, y1, x2, y2 })
    }

    /// 圆。
    #[must_use]
    pub fn circle(cx: f32, cy: f32, r: f32) -> Self {
        Self::bare(Kind::Circle { cx, cy, r })
    }

    /// SVG path。
    #[must_use]
    pub fn path(d: impl Into<String>) -> Self {
        Self::bare(Kind::Path { d: d.into() })
    }

    /// 单行文本，`top` 是行盒顶部。
    #[must_use]
    pub fn text(text: impl Into<String>, x: f32, top: f32, size: f32, color: Color) -> Self {
        let mut node = Self::bare(Kind::Text {
            text: text.into(),
            x,
            top,
            size,
            weight: Weight::Normal,
            mono: false,
            italic: false,
            align: Align::Left,
        });
        node.fill = Some(color);
        node
    }

    /// 一组节点。
    #[must_use]
    pub fn group(children: Vec<Self>) -> Self {
        Self::bare(Kind::Group { children })
    }

    /// 裁剪组。
    #[must_use]
    pub fn clip(x: f32, y: f32, w: f32, h: f32, radius: f32, children: Vec<Self>) -> Self {
        Self::bare(Kind::Clip {
            x,
            y,
            w,
            h,
            radius,
            children,
        })
    }

    /// 设置填充色。
    #[must_use]
    pub fn fill(mut self, color: Color) -> Self {
        self.fill = Some(color);
        self
    }

    /// 设置描边。
    #[must_use]
    pub fn stroke(mut self, color: Color, width: f32) -> Self {
        self.stroke = Some(Stroke::new(color, width));
        self
    }

    /// 设置圆角。
    #[must_use]
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// 设置虚线（`[实线长度, 空白长度, ...]`）。
    #[must_use]
    pub fn dashed(mut self, pattern: &[f32]) -> Self {
        self.dash = pattern.to_vec();
        self
    }

    /// 设置整体透明度。
    #[must_use]
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.0, 1.0);
        self
    }

    /// 设置 SVG 变换（如 `translate(10 20) scale(0.5)`）。
    #[must_use]
    pub fn transform(mut self, transform: impl Into<String>) -> Self {
        self.transform = Some(transform.into());
        self
    }

    /// 设置水平对齐。
    #[must_use]
    pub fn align(mut self, align: Align) -> Self {
        if let Kind::Text { align: slot, .. } = &mut self.kind {
            *slot = align;
        }
        self
    }

    /// 设置字重。
    #[must_use]
    pub fn weight(mut self, weight: Weight) -> Self {
        if let Kind::Text { weight: slot, .. } = &mut self.kind {
            *slot = weight;
        }
        self
    }

    /// 改用等宽字体。
    #[must_use]
    pub fn mono(mut self) -> Self {
        if let Kind::Text { mono, .. } = &mut self.kind {
            *mono = true;
        }
        self
    }

    /// 按条件决定是否等宽（行内代码用）。
    #[must_use]
    pub fn mono_if(mut self, mono: bool) -> Self {
        if let Kind::Text { mono: slot, .. } = &mut self.kind {
            *slot = mono;
        }
        self
    }

    /// 按条件决定是否斜体。
    #[must_use]
    pub fn italic_if(mut self, italic: bool) -> Self {
        if let Kind::Text { italic: slot, .. } = &mut self.kind {
            *slot = italic;
        }
        self
    }

    /// 改用斜体。
    #[must_use]
    pub fn italic(mut self) -> Self {
        if let Kind::Text { italic, .. } = &mut self.kind {
            *italic = true;
        }
        self
    }

    /// 文本内容是否为空（序列化时会跳过空文本）。
    #[must_use]
    pub fn is_empty_text(&self) -> bool {
        matches!(&self.kind, Kind::Text { text, .. } if text.is_empty())
    }
}

/// 一张完整的界面图。
#[derive(Clone, Debug)]
pub struct Scene {
    /// 画布宽（像素）。
    pub width: f32,
    /// 画布高（像素）。
    pub height: f32,
    /// 画布底色。
    pub background: Color,
    /// SVG `<title>`（无障碍 + 文档里显示）。
    pub title: String,
    /// SVG `<desc>`。
    pub desc: String,
    /// 绘制顺序（后画的盖住先画的）。
    pub nodes: Vec<Node>,
}

impl Scene {
    /// 新建一张画布。
    #[must_use]
    pub fn new(width: f32, height: f32, background: Color) -> Self {
        Self {
            width,
            height,
            background,
            title: String::new(),
            desc: String::new(),
            nodes: Vec::new(),
        }
    }

    /// 设置标题。
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// 设置描述。
    #[must_use]
    pub fn with_desc(mut self, desc: impl Into<String>) -> Self {
        self.desc = desc.into();
        self
    }

    /// 追加一个节点。
    pub fn push(&mut self, node: Node) {
        if node.is_empty_text() {
            return;
        }
        self.nodes.push(node);
    }

    /// 追加一批节点。
    pub fn extend(&mut self, nodes: impl IntoIterator<Item = Node>) {
        for node in nodes {
            self.push(node);
        }
    }

    /// 便捷方法：矩形填充。
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.push(Node::rect(x, y, w, h).fill(color));
    }

    /// 便捷方法：圆角矩形填充。
    pub fn fill_rounded(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        self.push(Node::rounded(x, y, w, h, radius).fill(color));
    }

    /// 便捷方法：1px 水平分隔线。
    pub fn hline(&mut self, x1: f32, x2: f32, y: f32, color: Color) {
        self.push(Node::line(x1, y, x2, y).stroke(color, 1.0));
    }

    /// 便捷方法：1px 垂直分隔线。
    pub fn vline(&mut self, x: f32, y1: f32, y2: f32, color: Color) {
        self.push(Node::line(x, y1, x, y2).stroke(color, 1.0));
    }

    /// 便捷方法：单行文本（自动按 `max_width` 截断）。
    pub fn label(&mut self, text: &str, x: f32, top: f32, size: f32, color: Color, max_width: f32) {
        let text = text::truncate(text, max_width, size, Weight::Normal);
        self.push(Node::text(text, x, top, size, color));
    }

    /// 便捷方法：多行文本，返回占用高度（含行高）。
    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(
        &mut self,
        text: &str,
        x: f32,
        top: f32,
        max_width: f32,
        size: f32,
        line_height: f32,
        color: Color,
    ) -> f32 {
        let lines = text::wrap(text, max_width, size, Weight::Normal);
        let mut y = top;
        for line in &lines {
            self.push(Node::text(line.clone(), x, y, size, color));
            y += line_height;
        }
        y - top
    }
}

#[cfg(test)]
mod tests {
    use super::{Node, Scene};
    use crate::color::Color;

    #[test]
    fn empty_text_is_not_pushed() {
        let mut scene = Scene::new(10.0, 10.0, Color::rgb(0xff_ff_ff));
        scene.push(Node::text("", 0.0, 0.0, 12.0, Color::rgb(0x00_00_00)));
        assert!(scene.nodes.is_empty());
    }

    #[test]
    fn paragraph_reports_consumed_height() {
        let mut scene = Scene::new(200.0, 200.0, Color::rgb(0xff_ff_ff));
        let used = scene.paragraph(
            "一行\n两行",
            0.0,
            0.0,
            100.0,
            12.0,
            16.0,
            Color::rgb(0x00_00_00),
        );
        assert!((used - 32.0).abs() < 0.01);
        assert_eq!(scene.nodes.len(), 2);
    }
}
