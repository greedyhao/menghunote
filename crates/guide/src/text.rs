//! 文本度量与换行。
//!
//! ## 为什么不用真实字体
//!
//! headless 测试平台（`gpui` 的 `TestPlatform`）默认用 `NoopTextSystem`：**所有字形
//! 宽度都是 0**，拿不到真实排版。手册又必须在任何机器上产出**逐字节相同**的 SVG
//! （否则 `--check` 在 CI 里永远红）。所以这里用一张**确定性**的字宽表：
//!
//! - CJK / 全角字符：1 em（Microsoft YaHei、Noto Sans CJK、苹方的中日韩字形都是方块）；
//! - ASCII：Arial/Helvetica 的 advance width（千分之一 em），比例字体最常见的度量；
//! - 字重：normal/medium/semibold/bold 用固定放大系数。
//!
//! 这是**估算**，不是排版引擎。代价是极端情况下估算宽度和浏览器实际渲染差几个像素；
//! 收益是同一份源码在任何机器、任何字体环境下生成的图完全一致，`--check` 才有意义。
//! 因此所有文本框都留了余量，长文本一律先按此表断行再交给 SVG `text-anchor` 对齐。

/// 字重。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weight {
    /// 常规（400）。
    #[default]
    Normal,
    /// 中等（500）。
    Medium,
    /// 半粗（600）。
    Semibold,
    /// 粗体（700）。
    Bold,
}

impl Weight {
    /// SVG 的 `font-weight` 数值。
    #[must_use]
    pub fn css(self) -> u16 {
        match self {
            Self::Normal => 400,
            Self::Medium => 500,
            Self::Semibold => 600,
            Self::Bold => 700,
        }
    }

    /// 字宽放大系数（粗体在比例字体里整体略宽）。
    #[must_use]
    pub fn width_factor(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Medium => 1.02,
            Self::Semibold => 1.05,
            Self::Bold => 1.08,
        }
    }
}

/// UI 字体栈：Windows 优先 Microsoft YaHei UI（与 app 的 `FONT_FAMILY` 一致），
/// 其次 Linux/macOS 的常见中文无衬线，最后兜底 sans-serif。
pub const FONT_FAMILY: &str =
    "Microsoft YaHei UI, Microsoft YaHei, Noto Sans CJK SC, Source Han Sans SC, \
     PingFang SC, Segoe UI, Helvetica Neue, Arial, DejaVu Sans, Liberation Sans, sans-serif";

/// 等宽字体栈（代码块、快捷键、文件名）。
pub const MONO_FAMILY: &str = "Consolas, Cascadia Mono, JetBrains Mono, SFMono-Regular, Menlo, \
     DejaVu Sans Mono, Liberation Mono, monospace";

/// 是否按 1 em 计宽的字符（CJK、全角标点、假名、韩文、常见 emoji 区段）。
#[must_use]
pub fn is_wide(c: char) -> bool {
    matches!(
        c as u32,
        0x11_00..=0x11_5f        // 谚文字母
        | 0x2e_80..=0x30_3f      // CJK 部首、标点
        | 0x30_40..=0x33_ff      // 假名、注音
        | 0x34_00..=0x4d_bf      // CJK 扩展 A
        | 0x4e_00..=0x9f_ff      // CJK 基本区
        | 0xa0_00..=0xa4_cf      // 彝文
        | 0xac_00..=0xd7_a3      // 韩文音节
        | 0xf9_00..=0xfa_ff      // CJK 兼容表意
        | 0xfe_30..=0xfe_4f      // CJK 兼容标点
        | 0xff_00..=0xff_60      // 全角 ASCII
        | 0xff_e0..=0xff_e6      // 全角符号
        | 0x1_f3_00..=0x1_f9_ff   // emoji（大致区间）
        | 0x2_00_00..=0x3_ff_fd  // CJK 扩展 B+
    )
}

/// 一个 ASCII 字符的 advance width（千分之一 em，取自 Arial/Helvetica 度量）。
fn ascii_width(c: char) -> f32 {
    let w = match c {
        ' ' => 278,
        '!' | '.' | ',' | ':' | ';' | '\'' | '|' => 278,
        '"' | '`' => 333,
        '#' | '$' | '+' | '<' | '=' | '>' | '~' => 584,
        '%' => 889,
        '&' => 667,
        '(' | ')' | '-' | '/' | '[' | '\\' | ']' => 278,
        '*' => 389,
        '@' => 1015,
        '0'..='9' => 556,
        'A' | 'B' | 'E' | 'F' | 'K' | 'P' | 'S' | 'V' | 'X' | 'Y' | 'Z' => 667,
        'C' | 'D' | 'H' | 'N' | 'O' | 'R' | 'T' | 'U' => 722,
        'G' | 'Q' => 778,
        'I' => 278,
        'J' => 500,
        'L' => 556,
        'M' => 833,
        'W' => 944,
        '^' => 469,
        '_' => 556,
        'a' | 'b' | 'd' | 'e' | 'g' | 'h' | 'n' | 'o' | 'p' | 'q' | 'u' => 556,
        'c' | 'k' | 's' | 'v' | 'x' | 'y' | 'z' => 500,
        'f' | 't' => 278,
        'i' | 'j' | 'l' => 222,
        'm' => 833,
        'r' => 333,
        'w' => 722,
        '{' | '}' => 334,
        _ => 556,
    };
    w as f32 / 1000.0
}

/// 单个字符的 advance width（em）。
#[must_use]
pub fn char_em(c: char) -> f32 {
    if is_wide(c) {
        1.0
    } else if c.is_ascii() {
        ascii_width(c)
    } else {
        // 拉丁扩展/希腊/西里尔等：按比例字体的常见均值。
        0.55
    }
}

/// 文本宽度（像素）。
#[must_use]
pub fn measure(text: &str, size: f32, weight: Weight) -> f32 {
    let em: f32 = text.chars().map(char_em).sum();
    em * size * weight.width_factor()
}

/// 是否可以在该字符**之前**断行（CJK 逐字可断，拉丁按空格/连字符断）。
fn breakable_before(c: char) -> bool {
    is_wide(c) || c == ' ' || c == '\t' || c == '-' || c == '/' || c == '_' || c == '.'
}

/// 按宽度断行（保留显式 `\n`）。
///
/// 贪心算法：能塞进 `max_width` 就继续塞，塞不下就在最近的可断点回退。
/// 单个"词"比整行还宽时（超长 URL / 无空格中文串）按字符硬断，避免溢出。
#[must_use]
pub fn wrap(text: &str, max_width: f32, size: f32, weight: Weight) -> Vec<String> {
    let max_width = max_width.max(1.0);
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            out.push(String::new());
            continue;
        }
        let chars: Vec<char> = paragraph.chars().collect();
        let mut line_start = 0usize;
        let mut last_break: Option<usize> = None;
        let mut i = 0usize;
        while i < chars.len() {
            let candidate: String = chars[line_start..=i].iter().collect();
            let width = measure(&candidate, size, weight);
            if width > max_width && i > line_start {
                // 当前行超宽：在最近的可断点回退；没有可断点就硬断在 i 之前。
                let cut = match last_break {
                    Some(b) if b > line_start => b,
                    _ => i,
                };
                let line: String = chars[line_start..cut].iter().collect();
                let trimmed = line.trim_end().to_owned();
                out.push(trimmed);
                line_start = cut;
                // 跳过断点处的空格，避免行首出现空白。
                while line_start < chars.len() && chars[line_start] == ' ' {
                    line_start += 1;
                }
                last_break = None;
                i = line_start;
                continue;
            }
            if i > line_start && breakable_before(chars[i]) {
                last_break = Some(i);
            }
            i += 1;
        }
        if line_start < chars.len() {
            let line: String = chars[line_start..].iter().collect();
            out.push(line.trim_end().to_owned());
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// 单行截断：超出宽度时用 `…` 结尾。
#[must_use]
pub fn truncate(text: &str, max_width: f32, size: f32, weight: Weight) -> String {
    if measure(text, size, weight) <= max_width {
        return text.to_owned();
    }
    let ellipsis = "…";
    let ellipsis_width = measure(ellipsis, size, weight);
    let budget = (max_width - ellipsis_width).max(0.0);
    let mut acc = String::new();
    let mut width = 0.0;
    for c in text.chars() {
        let w = char_em(c) * size * weight.width_factor();
        if width + w > budget {
            break;
        }
        width += w;
        acc.push(c);
    }
    acc.push_str(ellipsis);
    acc
}

#[cfg(test)]
mod tests {
    use super::{measure, truncate, wrap, Weight};

    #[test]
    fn cjk_is_one_em_and_ascii_is_narrower() {
        assert_eq!(measure("中", 10.0, Weight::Normal), 10.0);
        assert!(measure("i", 10.0, Weight::Normal) < measure("M", 10.0, Weight::Normal));
    }

    #[test]
    fn bold_is_wider_than_normal() {
        assert!(measure("笔记", 14.0, Weight::Bold) > measure("笔记", 14.0, Weight::Normal));
    }

    #[test]
    fn wrap_breaks_cjk_by_character() {
        let lines = wrap(
            "这是一个很长的中文标题需要折行显示",
            70.0,
            14.0,
            Weight::Normal,
        );
        assert!(lines.len() >= 2, "{lines:?}");
        for line in &lines {
            assert!(measure(line, 14.0, Weight::Normal) <= 70.0, "{line}");
        }
    }

    #[test]
    fn wrap_keeps_explicit_newlines() {
        let lines = wrap("第一行\n第二行", 500.0, 14.0, Weight::Normal);
        assert_eq!(lines, vec!["第一行".to_owned(), "第二行".to_owned()]);
    }

    #[test]
    fn wrap_hard_breaks_unbreakable_token() {
        let lines = wrap("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 20.0, 10.0, Weight::Normal);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| !l.is_empty()));
    }

    #[test]
    fn truncate_appends_ellipsis_only_when_needed() {
        assert_eq!(truncate("短", 100.0, 12.0, Weight::Normal), "短");
        let long = truncate("这是一个很长很长的标题", 40.0, 12.0, Weight::Normal);
        assert!(long.ends_with('…'));
        assert!(measure(&long, 12.0, Weight::Normal) <= 40.0 + 0.01);
    }
}
