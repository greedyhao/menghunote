//! 教程标注：编号徽标、高亮框、引线。
//!
//! 手册里的每张图都有 1–4 个编号标注，正文用「图 N ①…」引用。标注画在界面图
//! **上层**，颜色统一取强调色，避免和界面本身的语义色（危险/警告）混淆。

use crate::color::Color;
use crate::scene::{Align, Node, Scene};
use crate::tokens::Palette;

/// 徽标直径（像素）。
pub const BADGE_SIZE: f32 = 20.0;

/// 编号徽标：实心圆 + 居中的白色数字。
#[must_use]
pub fn badge(number: usize, cx: f32, cy: f32, palette: &Palette) -> Node {
    let r = BADGE_SIZE / 2.0;
    let text = number.to_string();
    // 数字在圆内视觉居中：基线 ≈ 圆心 + 0.35 × 字号。
    let size = 12.0;
    let top = cy - size * 0.45;
    Node::group(vec![
        Node::circle(cx, cy, r)
            .fill(palette.accent)
            .stroke(palette.on_accent, 1.5),
        Node::text(text, cx, top, size, palette.on_accent)
            .align(Align::Center)
            .weight(crate::text::Weight::Bold),
    ])
}

/// 高亮框：2px 强调色描边 + 外圈柔光，用于圈出"这一步点这里"。
#[must_use]
pub fn highlight(x: f32, y: f32, w: f32, h: f32, radius: f32, palette: &Palette) -> Node {
    let glow = palette.accent.with_alpha(28);
    Node::group(vec![
        Node::rounded(x - 3.0, y - 3.0, w + 6.0, h + 6.0, radius + 3.0).stroke(glow, 3.0),
        Node::rounded(x, y, w, h, radius).stroke(palette.accent, 2.0),
    ])
}

/// 引线：从徽标指向目标，末端带箭头。
#[must_use]
pub fn leader(from: (f32, f32), to: (f32, f32), palette: &Palette) -> Node {
    let (x1, y1) = from;
    let (x2, y2) = to;
    let angle = (y2 - y1).atan2(x2 - x1);
    let head = 6.0_f32;
    let spread = 0.45_f32;
    let left = (
        x2 - head * (angle - spread).cos(),
        y2 - head * (angle - spread).sin(),
    );
    let right = (
        x2 - head * (angle + spread).cos(),
        y2 - head * (angle + spread).sin(),
    );
    Node::group(vec![
        Node::line(x1, y1, x2, y2).stroke(palette.accent, 1.5),
        Node::path(format!(
            "M{} {} L{} {} L{} {} Z",
            crate::svg::num(left.0),
            crate::svg::num(left.1),
            crate::svg::num(x2),
            crate::svg::num(y2),
            crate::svg::num(right.0),
            crate::svg::num(right.1),
        ))
        .fill(palette.accent),
    ])
}

/// 半透明聚光遮罩：整屏压暗，只留中间一个矩形"窗口"。
///
/// 用四块矩形拼（上/下/左/右），坐标严格相接，避免多边形填充规则的兼容问题。
#[must_use]
pub fn spotlight(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    screen_w: f32,
    screen_h: f32,
    palette: &Palette,
) -> Node {
    let scrim = palette.overlay_scrim;
    Node::group(vec![
        Node::rect(0.0, 0.0, screen_w, y).fill(scrim),
        Node::rect(0.0, y + h, screen_w, screen_h - y - h).fill(scrim),
        Node::rect(0.0, y, x, h).fill(scrim),
        Node::rect(x + w, y, screen_w - x - w, h).fill(scrim),
    ])
}

/// 图注文字（画在画布底部，方便单独贴图时也知道这是哪一步）。
#[must_use]
pub fn caption(text: &str, x: f32, y: f32, palette: &Palette) -> Node {
    Node::text(text, x, y, 12.0, palette.text_muted)
}

/// 画布外框：给整张图一个 1px 边框 + 圆角，贴到文档里不糊边。
#[must_use]
pub fn frame(width: f32, height: f32, palette: &Palette) -> Node {
    Node::rounded(0.5, 0.5, width - 1.0, height - 1.0, 8.0).stroke(palette.border, 1.0)
}

/// 把颜色调成"压在遮罩上"的样式（用于遮罩下方的界面元素）。
#[must_use]
pub fn dimmed(color: Color) -> Color {
    color.mix(Color::rgb(0x00_00_00), 0.18)
}

/// 标注放在窗口外的哪一侧。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// 左侧页边。
    Left,
    /// 右侧页边。
    Right,
    /// 顶部页边。
    Top,
}

/// 给截图四周留出页边（标注徽标画在页边里，不压住界面内容）。
///
/// 返回的画布比原图大 `2 × margin`，原图整体平移 `(margin, margin)`；
/// 同时把底色换成页边色，并在原图边缘画 1px 边框（"这是一张窗口截图"）。
#[must_use]
pub fn with_margin(mut scene: Scene, margin: f32, palette: &Palette, page_bg: Color) -> Scene {
    let nodes = std::mem::take(&mut scene.nodes);
    scene.width += margin * 2.0;
    scene.height += margin * 2.0;
    scene.background = page_bg;
    scene.push(Node::group(nodes).transform(format!(
        "translate({} {})",
        crate::svg::num(margin),
        crate::svg::num(margin)
    )));
    scene.push(
        Node::rounded(
            margin + 0.5,
            margin + 0.5,
            scene.width - margin * 2.0 - 1.0,
            scene.height - margin * 2.0 - 1.0,
            8.0,
        )
        .stroke(palette.border, 1.0),
    );
    scene
}

/// 一个编号标注的落点（窗口坐标）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalloutTarget {
    /// 编号（从 1 开始）。
    pub number: usize,
    /// 落点 x（窗口坐标）。
    pub x: f32,
    /// 落点 y（窗口坐标）。
    pub y: f32,
    /// 徽标放在哪一侧页边。
    pub side: Side,
}

impl CalloutTarget {
    /// 构造。
    #[must_use]
    pub const fn new(number: usize, x: f32, y: f32, side: Side) -> Self {
        Self { number, x, y, side }
    }
}

/// 页边标注：徽标画在左右页边，引线落到 `target`（窗口坐标）。
///
/// `target` 用**窗口坐标**（不含页边），内部自动加 `margin`。
pub fn margin_callout(
    scene: &mut Scene,
    palette: &Palette,
    number: usize,
    target: (f32, f32),
    margin: f32,
    side: Side,
    window_width: f32,
) {
    let (tx, ty) = (target.0 + margin, target.1 + margin);
    match side {
        Side::Left => {
            let cx = margin / 2.0;
            scene.push(
                Node::line(cx + BADGE_SIZE / 2.0 + 2.0, ty, tx - 4.0, ty)
                    .stroke(palette.accent.with_alpha(160), 1.0),
            );
            scene.push(badge(number, cx, ty, palette));
        }
        Side::Right => {
            let cx = window_width + margin * 1.5;
            scene.push(
                Node::line(tx + 4.0, ty, cx - BADGE_SIZE / 2.0 - 2.0, ty)
                    .stroke(palette.accent.with_alpha(160), 1.0),
            );
            scene.push(badge(number, cx, ty, palette));
        }
        Side::Top => {
            let cy = margin / 2.0;
            scene.push(
                Node::line(tx, cy + BADGE_SIZE / 2.0 + 2.0, tx, ty - 4.0)
                    .stroke(palette.accent.with_alpha(160), 1.0),
            );
            scene.push(badge(number, tx, cy, palette));
        }
    }
}
