//! 场景图 → SVG 字符串。
//!
//! 输出规则（**`--check` 依赖它逐字节稳定**）：
//!
//! - 固定两空格缩进，属性顺序固定，数字最多两位小数且去掉多余的 0；
//! - 不用随机 id（裁剪路径按遍历顺序编号 `c0`、`c1`…）；
//! - 颜色写成 `#rrggbb`，透明度另用 `fill-opacity` / `stroke-opacity`（兼容性比
//!   8 位 hex 好，Word/Inkscape/resvg 都认）；
//! - 文本用 `<text>` + `font-family` 字体栈，不内嵌字体、不转曲——中文由阅读方
//!   的系统字体渲染，文件小、可搜索、可复制。

use crate::color::Color;
use crate::scene::{Align, Kind, Node, Scene, Stroke};
use crate::text::{FONT_FAMILY, MONO_FAMILY};

/// 基线在行盒顶部之下的比例。
///
/// CJK 无衬线字体的 ascent 约 0.8 em；手册里所有 `top` 都是“行盒顶”，
/// 这里统一换算成 SVG 的 alphabetic baseline，避免依赖 `dominant-baseline`
/// （老渲染器支持不一致）。
const BASELINE_RATIO: f32 = 0.80;

/// 把场景图渲染成 SVG 文本。
#[must_use]
pub fn render(scene: &Scene) -> String {
    let mut out = String::with_capacity(scene.nodes.len() * 96 + 512);
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" \
         role=\"img\" aria-labelledby=\"title desc\" font-family=\"{family}\">\n",
        w = num(scene.width),
        h = num(scene.height),
        family = FONT_FAMILY,
    ));
    if !scene.title.is_empty() {
        out.push_str(&format!(
            "  <title id=\"title\">{}</title>\n",
            escape(&scene.title)
        ));
    }
    if !scene.desc.is_empty() {
        out.push_str(&format!(
            "  <desc id=\"desc\">{}</desc>\n",
            escape(&scene.desc)
        ));
    }
    out.push_str(&format!(
        "  <rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"{}\"/>\n",
        scene.background.hex(),
        w = num(scene.width),
        h = num(scene.height),
    ));
    let mut clip_index = 0usize;
    for node in &scene.nodes {
        write_node(&mut out, node, 1, &mut clip_index);
    }
    out.push_str("</svg>\n");
    out
}

fn write_node(out: &mut String, node: &Node, depth: usize, clip_index: &mut usize) {
    let indent = "  ".repeat(depth);
    let opacity = if (node.opacity - 1.0).abs() > f32::EPSILON {
        format!(" opacity=\"{}\"", num(node.opacity))
    } else {
        String::new()
    };
    let transform = match &node.transform {
        Some(transform) => format!(" transform=\"{}\"", escape(transform)),
        None => String::new(),
    };
    match &node.kind {
        Kind::Rect { x, y, w, h } => {
            let radius = node.radius.min(w.min(*h) / 2.0).max(0.0);
            let rx = if radius > 0.0 {
                format!(" rx=\"{}\"", num(radius))
            } else {
                String::new()
            };
            out.push_str(&format!(
                "{indent}<rect{transform} x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{rx}{}{}{}/>\n",
                num(*x),
                num(*y),
                num(*w),
                num(*h),
                paint("fill", node.fill),
                stroke_attrs(node.stroke.as_ref()),
                opacity,
            ));
        }
        Kind::Line { x1, y1, x2, y2 } => {
            // 1px 线落在整数坐标上会被抗锯齿摊成两行灰线；水平/垂直线挪半像素保持锐利。
            let mut x1 = *x1;
            let mut y1 = *y1;
            let mut x2 = *x2;
            let mut y2 = *y2;
            if let Some(stroke) = &node.stroke {
                if stroke.width <= 1.0 {
                    if (y1 - y2).abs() < f32::EPSILON && y1.fract().abs() < f32::EPSILON {
                        y1 += 0.5;
                        y2 += 0.5;
                    } else if (x1 - x2).abs() < f32::EPSILON && x1.fract().abs() < f32::EPSILON {
                        x1 += 0.5;
                        x2 += 0.5;
                    }
                }
            }
            let dash = dash_attr(&node.dash);
            out.push_str(&format!(
                "{indent}<line{transform} x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{}{dash}{opacity}/>\n",
                num(x1),
                num(y1),
                num(x2),
                num(y2),
                stroke_attrs(node.stroke.as_ref()),
            ));
        }
        Kind::Circle { cx, cy, r } => {
            out.push_str(&format!(
                "{indent}<circle{transform} cx=\"{}\" cy=\"{}\" r=\"{}\"{}{}{}/>\n",
                num(*cx),
                num(*cy),
                num(*r),
                paint("fill", node.fill),
                stroke_attrs(node.stroke.as_ref()),
                opacity,
            ));
        }
        Kind::Path { d } => {
            out.push_str(&format!(
                "{indent}<path{transform} d=\"{}\"{}{}{}/>\n",
                escape(d),
                paint("fill", node.fill),
                stroke_attrs(node.stroke.as_ref()),
                opacity,
            ));
        }
        Kind::Text {
            text,
            x,
            top,
            size,
            weight,
            mono,
            italic,
            align,
        } => {
            let baseline = top + size * BASELINE_RATIO;
            let anchor = match align {
                Align::Left => String::new(),
                Align::Center => " text-anchor=\"middle\"".to_owned(),
                Align::Right => " text-anchor=\"end\"".to_owned(),
            };
            // 默认字体族写在根 `<svg>` 上（可继承），只有等宽片段单独覆盖：
            // 每段文字都重复一遍字体栈会让文件大 20% 以上。
            let family = if *mono {
                format!(" font-family=\"{MONO_FAMILY}\"")
            } else {
                String::new()
            };
            let style = if *italic {
                " font-style=\"italic\""
            } else {
                ""
            };
            out.push_str(&format!(
                "{indent}<text{transform} x=\"{}\" y=\"{}\"{family} font-size=\"{}\" font-weight=\"{}\"{style}{anchor}{}{}>{}</text>\n",
                num(*x),
                num(baseline),
                num(*size),
                weight.css(),
                paint("fill", node.fill),
                opacity,
                escape(text),
            ));
        }
        Kind::Group { children } => {
            out.push_str(&format!("{indent}<g{transform}{opacity}>\n"));
            for child in children {
                write_node(out, child, depth + 1, clip_index);
            }
            out.push_str(&format!("{indent}</g>\n"));
        }
        Kind::Clip {
            x,
            y,
            w,
            h,
            radius,
            children,
        } => {
            let id = format!("c{clip_index}");
            *clip_index += 1;
            let rx = if (*radius).min(w.min(*h) / 2.0) > 0.0 {
                format!(" rx=\"{}\"", num(radius.min(w.min(*h) / 2.0)))
            } else {
                String::new()
            };
            out.push_str(&format!(
                "{indent}<clipPath id=\"{id}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{rx}/></clipPath>\n",
                num(*x),
                num(*y),
                num(*w),
                num(*h),
            ));
            out.push_str(&format!(
                "{indent}<g{transform} clip-path=\"url(#{id})\"{opacity}>\n"
            ));
            for child in children {
                write_node(out, child, depth + 1, clip_index);
            }
            out.push_str(&format!("{indent}</g>\n"));
        }
    }
}

fn paint(attr: &str, color: Option<Color>) -> String {
    match color {
        None => format!(" {attr}=\"none\""),
        Some(color) if color.a == 255 => format!(" {attr}=\"{}\"", color.hex_rgb()),
        Some(color) => format!(
            " {attr}=\"{}\" {attr}-opacity=\"{}\"",
            color.hex_rgb(),
            num(color.alpha_unit())
        ),
    }
}

fn stroke_attrs(stroke: Option<&Stroke>) -> String {
    match stroke {
        None => String::new(),
        Some(stroke) if stroke.color.a == 255 => format!(
            " stroke=\"{}\" stroke-width=\"{}\"",
            stroke.color.hex_rgb(),
            num(stroke.width)
        ),
        Some(stroke) => format!(
            " stroke=\"{}\" stroke-width=\"{}\" stroke-opacity=\"{}\"",
            stroke.color.hex_rgb(),
            num(stroke.width),
            num(stroke.color.alpha_unit())
        ),
    }
}

fn dash_attr(dash: &[f32]) -> String {
    if dash.is_empty() {
        return String::new();
    }
    let pattern: Vec<String> = dash.iter().map(|v| num(*v)).collect();
    format!(" stroke-dasharray=\"{}\"", pattern.join(" "))
}

/// 数字格式化：最多两位小数，去掉尾随 0，`-0` 归零。
#[must_use]
pub fn num(value: f32) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 {
        return "0".to_owned();
    }
    let mut text = format!("{rounded:.2}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

/// XML 文本转义。
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{num, render};
    use crate::color::Color;
    use crate::scene::{Align, Node, Scene};

    #[test]
    fn numbers_are_stable() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(1.5), "1.5");
        assert_eq!(num(1.234), "1.23");
        assert_eq!(num(-0.0), "0");
        assert_eq!(num(1024.0), "1024");
    }

    #[test]
    fn renders_svg_shell_with_title_and_background() {
        let scene = Scene::new(10.0, 20.0, Color::rgb(0xff_ff_ff))
            .with_title("A & B")
            .with_desc("desc");
        let svg = render(&scene);
        assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(svg.contains("viewBox=\"0 0 10 20\""));
        assert!(svg.contains("<title id=\"title\">A &amp; B</title>"));
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn transparent_fill_uses_opacity_attribute() {
        let mut scene = Scene::new(10.0, 10.0, Color::rgb(0xff_ff_ff));
        scene.push(Node::rect(0.0, 0.0, 1.0, 1.0).fill(Color::rgba(0x00_00_00_80)));
        let svg = render(&scene);
        assert!(
            svg.contains("fill=\"#000000\" fill-opacity=\"0.5\""),
            "{svg}"
        );
    }

    #[test]
    fn centered_text_uses_anchor() {
        let mut scene = Scene::new(10.0, 10.0, Color::rgb(0xff_ff_ff));
        scene.push(Node::text("标题", 5.0, 0.0, 12.0, Color::rgb(0x00_00_00)).align(Align::Center));
        assert!(render(&scene).contains("text-anchor=\"middle\""));
    }
}
