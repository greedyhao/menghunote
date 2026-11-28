//! 笔记开头的 YAML frontmatter（Obsidian 风格属性面板的纯模型）。
//!
//! 只解析一个**保守子集**：文档第 0 行必须是 `---`，直到下一行 `---` / `...`
//! 结束；属性行按第一个 `:` 切成 key/value。value 一律按原文保存（引号/数组写法
//! 不丢），类型只在**读取时推断**（[`PropertyType`]）：面板据此决定图标、编辑控件
//! 与写回时的规范写法；持久化格式仍是「一行 `key: value`」，没有 types.json。
//!
//! 这里不依赖 GPUI，也不改正文：只给出 span 与属性列表，供 `MarkdownDocument`
//! 隐藏源码、app 画属性面板、以及把面板编辑写回 source 使用。
//!
//! # 归属（ADR 0027 M1）
//!
//! 本模块从 `menghunote-editor` 逐字下沉到纯 `markdown` crate，供数据层（storage）
//! 与编辑器共用同一份「原文 + 字节 span」口径。所有 `Range<usize>` 都是相对
//! `notes.body_md` / 源码全文的 **UTF-8 半开字节区间 `[start, end)`**，与
//! [`crate::Span`]、`links.start_byte` 同口径；中文/emoji 不做 char 换算。
//! editor 侧保留 `pub use` 兼容导出，16 处既有调用点零修改。

use std::ops::Range;

/// 打开/关闭分隔符。
pub const DELIMITER: &str = "---";

/// 一条 `key: value` 属性。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontmatterProperty {
    /// 去掉首尾空白后的 key。
    pub key: String,
    /// 去掉首尾空白后的 value（保留引号/数组等原始写法）。
    pub value: String,
    /// 整行（含行尾换行）。
    pub line: Range<usize>,
    /// key 在 source 里的字节范围。
    pub key_range: Range<usize>,
    /// value 在 source 里的字节范围（空值 = 冒号后的空区间）。
    pub value_range: Range<usize>,
}

/// 文档开头的 frontmatter 块。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frontmatter {
    /// 从开头 `---` 到关闭行（含其行尾换行）。
    pub span: Range<usize>,
    /// 关闭分隔符所在行起点。
    pub closing_start: usize,
    /// 关闭行之后正文的起点。
    pub body_start: usize,
    /// 属性（按文档顺序；空行/注释行被跳过）。
    pub properties: Vec<FrontmatterProperty>,
}

impl Frontmatter {
    /// 空值（`[]` / `null` / `~` / 空串）在面板里显示为「没有值」。
    #[must_use]
    pub fn is_empty_value(value: &str) -> bool {
        let value = value.trim();
        value.is_empty() || value == "[]" || value == "null" || value == "~"
    }

    /// 生成一份新的 frontmatter（保留正文原样）。
    ///
    /// 只用于面板编辑：会按当前属性列表重排；手工写在 frontmatter 里的注释/空行
    /// 不保留（编辑属性本来就是“重写这段元数据”）。
    #[must_use]
    pub fn render(&self, source: &str, properties: &[FrontmatterProperty]) -> String {
        let body = &source[self.body_start..];
        let mut out = String::from("---\n");
        for property in properties {
            out.push_str(property.key.trim());
            out.push_str(": ");
            out.push_str(property.value.trim());
            out.push('\n');
        }
        out.push_str("---\n");
        out.push_str(body);
        out
    }

    /// 用新的属性列表重写整篇源码。
    #[must_use]
    pub fn with_properties(&self, source: &str, properties: &[FrontmatterProperty]) -> String {
        self.render(source, properties)
    }
}

// ---------------------------------------------------------------------------
// 属性值类型（读取时推断，不落盘）
// ---------------------------------------------------------------------------
//
// 为什么不做真正的 YAML 类型存储：属性面板的持久化格式就是「一行 key: value」，
// 没有 types.json 之类旁路（用户可能直接用别的编辑器改源码）。类型只能在读的时候
// 从**当前原文**推断，写回时再由面板把值写成该类型的规范形式（例如 Text 的 `123`
// 写成 `"123"`）。这样文件本身就是唯一真源，同步/导出不需要额外元数据。

/// 属性值在面板里的类型（由原文推断，不是持久化字段）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropertyType {
    /// 普通文本（含引号文本、空值、无法归类的写法）。
    Text,
    /// 十进制整数/小数（可带正负号）。
    Number,
    /// `true` / `false`（大小写不敏感）。
    Checkbox,
    /// 严格 `YYYY-MM-DD`。
    Date,
    /// `[a, b]` flow sequence。
    List,
    /// 系统保留的 `tags` 属性：标签集合（`[a, b]`），不可被用户切换成其它类型。
    Tags,
}

impl PropertyType {
    /// 按 value 原文推断类型（委托 [`infer_property_type`]）。
    ///
    /// **注意**：这只是旧版/只读辅助；属性面板的显式类型由 vault 级类型表决定，
    /// 缺省一律 [`Text`](Self::Text)，`tags` 由保留名强制 [`Tags`](Self::Tags)。
    #[must_use]
    pub fn infer(value: &str) -> Self {
        infer_property_type(value)
    }

    /// 持久化用的稳定短名（vault 级类型表 / 测试契约）。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Checkbox => "checkbox",
            Self::Date => "date",
            Self::List => "list",
            Self::Tags => "tags",
        }
    }

    /// 解析稳定短名；未知值返回 `None`（前向兼容，不阻塞启动）。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "text" => Some(Self::Text),
            "number" => Some(Self::Number),
            "checkbox" => Some(Self::Checkbox),
            "date" => Some(Self::Date),
            "list" => Some(Self::List),
            "tags" => Some(Self::Tags),
            _ => None,
        }
    }

    /// 是否用文本输入框编辑（Text/Number/List/Tags；Checkbox/Date 用专用控件）。
    #[must_use]
    pub const fn uses_text_input(self) -> bool {
        matches!(self, Self::Text | Self::Number | Self::List | Self::Tags)
    }

    /// 是否参与历史值自动补全（Text 与系统 Tags）。
    #[must_use]
    pub const fn uses_value_suggestions(self) -> bool {
        matches!(self, Self::Text | Self::Tags)
    }
}

/// 按 value 原文推断类型。
///
/// 判定顺序是**有意的**：先判「引号文本」（`"123"` 必须仍是 Text，否则来回编辑
/// 会把用户显式写下的字符串变成数字），再判列表、布尔、日期、数字，其余为 Text。
#[must_use]
pub fn infer_property_type(value: &str) -> PropertyType {
    let value = value.trim();
    if value.is_empty() {
        return PropertyType::Text;
    }
    let bytes = value.as_bytes();
    if bytes.len() >= 2 {
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            // 引号文本永远 Text：面板显示时去掉引号，写回时再按需加回。
            return PropertyType::Text;
        }
    }
    if value.starts_with('[') && value.ends_with(']') && parse_list(value).is_some() {
        return PropertyType::List;
    }
    if parse_bool(value).is_some() {
        return PropertyType::Checkbox;
    }
    if parse_date(value).is_some() {
        return PropertyType::Date;
    }
    if is_number_literal(value) {
        return PropertyType::Number;
    }
    PropertyType::Text
}

/// 解析布尔字面量：trim 后 `true` / `false`，大小写不敏感；其它 → `None`。
#[must_use]
pub fn parse_bool(value: &str) -> Option<bool> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("true") {
        Some(true)
    } else if value.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

/// 是否是十进制数字字面量：可选 `+`/`-`，整数或小数（小数点两侧都必须有数字）。
///
/// 明确**不接受**：空串、`NaN`/`Inf`、指数（`1e3`）、十六进制（`0x10`）、下划线
/// 分隔（`1_000`）、`.5`/`5.` 这类缺一侧数字的写法——它们都按 Text 处理，
/// 避免把用户写的普通字符串误判成数字。
#[must_use]
pub fn is_number_literal(value: &str) -> bool {
    let value = value.trim();
    let value = match value.strip_prefix('+').or_else(|| value.strip_prefix('-')) {
        Some(rest) => rest,
        None => value,
    };
    if value.is_empty() {
        return false;
    }
    match value.split_once('.') {
        None => value.bytes().all(|byte| byte.is_ascii_digit()),
        Some((int, frac)) => {
            !int.is_empty()
                && !frac.is_empty()
                && int.bytes().all(|byte| byte.is_ascii_digit())
                && frac.bytes().all(|byte| byte.is_ascii_digit())
        }
    }
}

/// 解析严格 `YYYY-MM-DD` 日期；校验真实历法（含闰年规则），非法 → `None`。
///
/// 年份要求 1..=9999（`0000` 不是真实历法年份）；月/日按当月天数校验。
#[must_use]
pub fn parse_date(value: &str) -> Option<(i32, u32, u32)> {
    let value = value.trim();
    let bytes = value.as_bytes();
    if bytes.len() != 10 {
        return None;
    }
    for (index, byte) in bytes.iter().enumerate() {
        match index {
            4 | 7 => {
                if *byte != b'-' {
                    return None;
                }
            }
            _ => {
                if !byte.is_ascii_digit() {
                    return None;
                }
            }
        }
    }
    let year: i32 = value.get(0..4)?.parse().ok()?;
    let month: u32 = value.get(5..7)?.parse().ok()?;
    let day: u32 = value.get(8..10)?.parse().ok()?;
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    if day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some((year, month, day))
}

/// 解析 `[ ... ]`（flow sequence）列表。
///
/// 支持双引号项（引号内的逗号不切分、反斜杠转义按 [`unquote_text`] 同一套还原）；
/// 单引号不是转义语法（`'a'` 只是普通项）。空项（`[a, , b]`、`[a, ]`）、
/// 未闭合引号、缺括号一律返回 `None`（宁可当 Text，也不静默改写用户原文）。
#[must_use]
pub fn parse_list(value: &str) -> Option<Vec<String>> {
    let value = value.trim();
    let inner = value.strip_prefix('[')?.strip_suffix(']')?;
    let inner = inner.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let mut raw_items = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for ch in inner.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => {
                current.push(ch);
                escaped = true;
            }
            '"' => {
                in_quotes = !in_quotes;
                current.push(ch);
            }
            ',' if !in_quotes => raw_items.push(std::mem::take(&mut current)),
            _ => current.push(ch),
        }
    }
    if in_quotes {
        // 引号没闭合：宁可当 Text，也不猜用户意图。
        return None;
    }
    raw_items.push(current);

    let mut items = Vec::with_capacity(raw_items.len());
    for raw in raw_items {
        let raw = raw.trim();
        if raw.is_empty() {
            return None;
        }
        if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
            items.push(unescape_double_quoted(&raw[1..raw.len() - 1]));
        } else {
            items.push(raw.to_owned());
        }
    }
    Some(items)
}

/// 生成规范列表文本：`[a, "b, c"]`；空列表是 `[]`。
///
/// 需要引号的项（空串、首尾空白、含逗号/方括号/引号/反斜杠/换行）用双引号包裹并
/// 转义——保证 [`parse_list`] 能逐项还原，不丢内容。
#[must_use]
pub fn render_list(items: &[String]) -> String {
    if items.is_empty() {
        return "[]".to_owned();
    }
    let rendered: Vec<String> = items.iter().map(|item| render_list_item(item)).collect();
    format!("[{}]", rendered.join(", "))
}

/// 去掉外层双/单引号并解转义；不是合法引号文本时**原样返回**。
///
/// 双引号内 `\\`、`\"`、`\n`、`\r` 会被还原，其它反斜杠序列按字面保留；
/// 单引号只剥外层（YAML 的 `''` 转义不在本子集内）。
#[must_use]
pub fn unquote_text(value: &str) -> String {
    let text = value.trim();
    if text.len() >= 2 {
        let bytes = text.as_bytes();
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if first == b'"' && last == b'"' {
            return unescape_double_quoted(&text[1..text.len() - 1]);
        }
        if first == b'\'' && last == b'\'' {
            return text[1..text.len() - 1].to_owned();
        }
    }
    value.to_owned()
}

/// 把一段**文本内容**写成能保持 Text 类型的 value。
///
/// 文本会被推断成非 Text（`123`/`true`/`[a]`/日期）、首尾有空白、含换行、或本身
/// 以同一对引号包着（不包裹会在下次读取时被剥掉引号）时，用双引号包裹并转义；
/// 否则原样返回。空串返回空串（空值本来就是 Text）。
#[must_use]
pub fn quote_text_if_needed(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let quote_wrapped = (text.starts_with('"') && text.ends_with('"'))
        || (text.starts_with('\'') && text.ends_with('\''));
    let needs_quotes = text.trim() != text
        || text.contains('\n')
        || text.contains('\r')
        || quote_wrapped
        || infer_property_type(text) != PropertyType::Text;
    if needs_quotes {
        format!("\"{}\"", escape_double_quoted(text))
    } else {
        text.to_owned()
    }
}

/// 双引号文本的转义：`\` 与 `"` 必须转义，换行/回车转成 `\n`/`\r` 保证单行。
fn escape_double_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

/// [`escape_double_quoted`] 的逆运算；未知转义按字面保留（不吞字符）。
fn unescape_double_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn render_list_item(item: &str) -> String {
    let needs_quotes = item.is_empty()
        || item.trim() != item
        || item
            .chars()
            .any(|ch| matches!(ch, ',' | '[' | ']' | '"' | '\\' | '\n' | '\r'));
    if needs_quotes {
        format!("\"{}\"", escape_double_quoted(item))
    } else {
        item.to_owned()
    }
}

fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// 解析文档开头的 frontmatter；没有闭合行/不在第 0 行时返回 `None`。
#[must_use]
pub fn parse(source: &str) -> Option<Frontmatter> {
    let first_end = line_end(source, 0)?;
    let first = source.get(0..first_end)?;
    if first.trim_end_matches([' ', '\t', '\r']) != DELIMITER {
        return None;
    }
    let after_open = next_line_start(source, first_end)?;

    let mut cursor = after_open;
    let mut closing = None;
    while cursor < source.len() {
        let end = line_end(source, cursor)?;
        let line = source.get(cursor..end)?;
        let trimmed = line.trim_end_matches([' ', '\t', '\r']);
        if trimmed == DELIMITER || trimmed == "..." {
            closing = Some((cursor, end));
            break;
        }
        cursor = next_line_start(source, end)?;
    }
    let (closing_start, closing_end) = closing?;
    let body_start = next_line_start(source, closing_end).unwrap_or(closing_end);
    let span = 0..body_start;

    let mut properties = Vec::new();
    let mut line_start = after_open;
    while line_start < closing_start {
        let end = line_end(source, line_start)?;
        let line = source.get(line_start..end)?;
        let content = line.trim_end_matches([' ', '\t', '\r']);
        let trimmed = content.trim_start();
        if !trimmed.is_empty() && !trimmed.starts_with('#') {
            if let Some(colon) = trimmed.find(':') {
                let key = trimmed[..colon].trim();
                if !key.is_empty() {
                    let line_trim_start = line.len() - line.trim_start().len();
                    let key_start = line_start + line_trim_start;
                    let value_begin = line_start + line_trim_start + colon + 1;
                    let value_line_end = line_start + content.len();
                    let value_slice = source.get(value_begin..value_line_end)?;
                    let raw_value = value_slice.trim();
                    let value_start =
                        value_begin + (value_slice.len() - value_slice.trim_start().len());
                    let value_end = value_start + raw_value.len();
                    properties.push(FrontmatterProperty {
                        key: key.to_owned(),
                        value: raw_value.to_owned(),
                        line: line_start..next_line_start(source, end).unwrap_or(end),
                        key_range: key_start..key_start + key.len(),
                        value_range: value_start..value_end,
                    });
                }
            }
        }
        line_start = next_line_start(source, end)?;
    }

    Some(Frontmatter {
        span,
        closing_start,
        body_start,
        properties,
    })
}

fn line_end(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut index = start;
    while index < bytes.len() && bytes[index] != b'\n' {
        index += 1;
    }
    Some(index)
}

fn next_line_start(source: &str, line_end: usize) -> Option<usize> {
    if line_end < source.len() && source.as_bytes()[line_end] == b'\n' {
        Some(line_end + 1)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{
        infer_property_type, is_number_literal, parse, parse_bool, parse_date, parse_list,
        quote_text_if_needed, render_list, unquote_text, Frontmatter, PropertyType,
    };

    const SAMPLE: &str = "---\ntags: []\ndate_created: 2025-08-10T22:23:41\n---\n正文\n第二行";

    #[test]
    fn parses_obsidian_style_properties_and_body_start() {
        let frontmatter = parse(SAMPLE).expect("frontmatter");
        assert_eq!(frontmatter.properties.len(), 2);
        assert_eq!(frontmatter.properties[0].key, "tags");
        assert!(Frontmatter::is_empty_value(
            &frontmatter.properties[0].value
        ));
        assert_eq!(frontmatter.properties[1].key, "date_created");
        assert_eq!(frontmatter.properties[1].value, "2025-08-10T22:23:41");
        assert_eq!(frontmatter.body_start, SAMPLE.find("正文").unwrap());
        assert_eq!(&SAMPLE[frontmatter.body_start..], "正文\n第二行");
    }

    #[test]
    fn no_frontmatter_without_closing_line() {
        assert!(parse("---\ntags: []\n").is_none());
        assert!(parse("正文\n---\ntags: []\n---\n").is_none());
        assert!(parse("").is_none());
    }

    #[test]
    fn render_replaces_only_the_frontmatter() {
        let frontmatter = parse(SAMPLE).expect("frontmatter");
        let properties = frontmatter.properties.clone();
        let rendered = frontmatter.with_properties(SAMPLE, &properties);
        assert_eq!(rendered, SAMPLE);
    }

    #[test]
    fn empty_property_value_after_a_line_still_parses() {
        assert!(
            parse("---\ntags: []\nproperty: \n---\n正文").is_some(),
            "empty property line must not break frontmatter detection"
        );
    }

    #[test]
    fn empty_value_and_comments_are_tolerated() {
        let frontmatter = parse("---\n# comment\nkey:\n---\nbody").expect("frontmatter");
        assert_eq!(frontmatter.properties.len(), 1);
        assert_eq!(frontmatter.properties[0].key, "key");
        assert!(frontmatter.properties[0].value.is_empty());
    }

    /// ADR 0027 M1：中文/emoji 的 span 必须是 UTF-8 半开字节区间，逐字节切回原文。
    #[test]
    fn chinese_and_emoji_spans_are_exact_byte_ranges() {
        let source = "---\n标题: 笔记本😀\ntags: [中文, 🚀]\n---\n正文😀首行\n第二行";
        let frontmatter = parse(source).expect("frontmatter");

        let title = &frontmatter.properties[0];
        assert_eq!(title.key, "标题");
        assert_eq!(title.value, "笔记本😀");
        assert_eq!(
            &source[title.key_range.clone()],
            "标题",
            "中文 key 的字节区间必须精确"
        );
        assert_eq!(
            &source[title.value_range.clone()],
            "笔记本😀",
            "中文 + emoji value 的字节区间必须精确"
        );

        let tags = &frontmatter.properties[1];
        assert_eq!(tags.value, "[中文, 🚀]");
        assert_eq!(
            &source[tags.value_range.clone()],
            "[中文, 🚀]",
            "含空格/逗号/emoji 的原始写法按字节精确保留"
        );

        let body_at = source.find("正文😀首行").expect("正文起点");
        assert_eq!(
            frontmatter.body_start, body_at,
            "body_start 必须落在 UTF-8 边界的正文起点，不做 char 换算"
        );
        assert_eq!(&source[frontmatter.body_start..], "正文😀首行\n第二行");
        assert_eq!(&source[frontmatter.span.clone()], &source[..body_at]);
    }

    /// ADR 0027 M1：属性行前置中文/emoji 缩进时，key/value 起点按字节定位不漂移。
    #[test]
    fn leading_multibyte_whitespace_does_not_shift_key_range() {
        // 全角空格 U+3000（3 字节）不是 split_whitespace 之外的 ASCII trim 目标，
        // 这里用 ASCII 缩进 + 中文 key 验证字节偏移；全角字符只出现在 value。
        let source = "---\n  key: 值😀\n---\nbody";
        let frontmatter = parse(source).expect("frontmatter");
        let property = &frontmatter.properties[0];
        assert_eq!(&source[property.key_range.clone()], "key");
        assert_eq!(&source[property.value_range.clone()], "值😀");
        assert_eq!(&source[property.line.clone()], "  key: 值😀\n");
    }
    // ------------------------------------------------------------------
    // 属性类型：推断 / 解析 / 渲染（面板类型系统，ADR 0027 M2 之后）
    // ------------------------------------------------------------------

    #[test]
    fn infers_property_types_in_a_fixed_order() {
        assert_eq!(PropertyType::infer(""), PropertyType::Text, "空值 → Text");
        assert_eq!(PropertyType::infer("hello"), PropertyType::Text);
        assert_eq!(
            PropertyType::infer("\"123\""),
            PropertyType::Text,
            "引号文本永远是 Text（显式字符串不能被当成数字）"
        );
        assert_eq!(PropertyType::infer("'true'"), PropertyType::Text);
        assert_eq!(PropertyType::infer("123"), PropertyType::Number);
        assert_eq!(PropertyType::infer("-4.5"), PropertyType::Number);
        assert_eq!(PropertyType::infer("true"), PropertyType::Checkbox);
        assert_eq!(PropertyType::infer("FALSE"), PropertyType::Checkbox);
        assert_eq!(PropertyType::infer("2026-11-23"), PropertyType::Date);
        assert_eq!(
            PropertyType::infer("2026-02-30"),
            PropertyType::Text,
            "非法历法日期按 Text，不做半吊子 Date"
        );
        assert_eq!(PropertyType::infer("[a, b]"), PropertyType::List);
        assert_eq!(PropertyType::infer("[]"), PropertyType::List);
        assert_eq!(
            PropertyType::infer("[a, b"),
            PropertyType::Text,
            "不完整 flow sequence 不能当 List"
        );
        assert_eq!(
            infer_property_type("  hello  "),
            PropertyType::Text,
            "推断只看 trim 后的内容"
        );
    }

    #[test]
    fn parses_booleans_case_insensitively() {
        assert_eq!(parse_bool("true"), Some(true));
        assert_eq!(parse_bool(" TRUE "), Some(true));
        assert_eq!(parse_bool("False"), Some(false));
        for value in ["", "1", "0", "yes", "no", "null", "true false"] {
            assert_eq!(parse_bool(value), None, "{value:?} 不是布尔");
        }
    }

    #[test]
    fn number_literal_is_strict_decimal() {
        for value in ["0", "42", "-7", "+3", "3.14", "-0.5", " 42 "] {
            assert!(is_number_literal(value), "{value:?} 应是数字");
        }
        for value in [
            "", "+", "-", ".5", "5.", "1e3", "0x10", "NaN", "inf", "1_000", "1.2.3", "12 3",
        ] {
            assert!(!is_number_literal(value), "{value:?} 不是接受的数字写法");
        }
    }

    #[test]
    fn date_parser_validates_real_calendar() {
        assert_eq!(parse_date("2026-11-23"), Some((2026, 11, 23)));
        assert_eq!(
            parse_date("2024-02-29"),
            Some((2024, 2, 29)),
            "闰年 2 月 29 日"
        );
        assert_eq!(parse_date("2000-02-29"), Some((2000, 2, 29)), "400 年闰");
        for value in [
            "2023-02-29",
            "1900-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-04-31",
            "2026-11-00",
            "0000-01-01",
            "2026-1-1",
            "2026-11-23T00:00",
            "2026/11/23",
        ] {
            assert_eq!(parse_date(value), None, "{value:?} 不是合法日期");
        }
        // 与 parse_bool / is_number_literal 一致：函数内部先 trim，前导/尾随空白不算格式错误。
        assert_eq!(parse_date(" 2026-11-23 "), Some((2026, 11, 23)));
    }

    #[test]
    fn parses_flow_sequence_lists_with_quoted_items() {
        assert_eq!(parse_list("[]"), Some(Vec::new()));
        assert_eq!(
            parse_list("[a, b]"),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );
        assert_eq!(
            parse_list("[ rust , 中文 ]"),
            Some(vec!["rust".to_owned(), "中文".to_owned()]),
            "项首尾空白被 trim"
        );
        assert_eq!(
            parse_list(r#"["b, c", d]"#),
            Some(vec!["b, c".to_owned(), "d".to_owned()]),
            "双引号内的逗号不切分"
        );
        assert_eq!(
            parse_list(r#"["a\"b", "c\\d"]"#),
            Some(vec!["a\"b".to_owned(), "c\\d".to_owned()]),
            "双引号内的 \\\" 与 \\\\ 被还原"
        );
        for value in [
            "[a, b",
            "a, b]",
            "[a,,b]",
            "[a, ]",
            "[\"a]",
            "not a list",
            "",
        ] {
            assert_eq!(parse_list(value), None, "{value:?} 不是合法 flow sequence");
        }
    }

    #[test]
    fn renders_lists_canonically_and_round_trips() {
        assert_eq!(render_list(&[]), "[]");
        assert_eq!(
            render_list(&["a".to_owned(), "b".to_owned()]),
            "[a, b]",
            "普通项不加引号"
        );
        assert_eq!(
            render_list(&["b, c".to_owned()]),
            "[\"b, c\"]",
            "含逗号的项必须加引号"
        );
        assert_eq!(
            render_list(&["".to_owned()]),
            "[\"\"]",
            "空项加引号才能被 parse_list 还原"
        );
        let items = vec![
            "a".to_owned(),
            "b, c".to_owned(),
            "\"quoted\"".to_owned(),
            "back\\slash".to_owned(),
            " padded ".to_owned(),
            "换行\n项".to_owned(),
        ];
        let rendered = render_list(&items);
        assert_eq!(
            parse_list(&rendered),
            Some(items),
            "render_list → parse_list 必须逐项往返：{rendered}"
        );
    }

    #[test]
    fn unquotes_text_and_keeps_invalid_quotes_verbatim() {
        assert_eq!(unquote_text("\"123\""), "123");
        assert_eq!(unquote_text("'abc'"), "abc");
        assert_eq!(unquote_text(r#""a\"b""#), "a\"b");
        assert_eq!(unquote_text(r#""a\\b""#), "a\\b");
        assert_eq!(unquote_text("\"abc"), "\"abc", "非法引号原样返回");
        assert_eq!(unquote_text("abc\""), "abc\"");
        assert_eq!(unquote_text("hello"), "hello");
        assert_eq!(unquote_text(r#""a\nb""#), "a\nb");
    }

    #[test]
    fn quotes_text_only_when_needed() {
        assert_eq!(quote_text_if_needed("hello"), "hello");
        assert_eq!(quote_text_if_needed("中文 文本"), "中文 文本");
        assert_eq!(quote_text_if_needed(""), "", "空值保持空");
        assert_eq!(
            quote_text_if_needed("123"),
            "\"123\"",
            "数字要引号保持 Text"
        );
        assert_eq!(quote_text_if_needed("true"), "\"true\"");
        assert_eq!(quote_text_if_needed("2026-11-23"), "\"2026-11-23\"");
        assert_eq!(quote_text_if_needed("[a, b]"), "\"[a, b]\"");
        assert_eq!(quote_text_if_needed(" padded"), "\" padded\"");
        assert_eq!(quote_text_if_needed("a\nb"), "\"a\\nb\"");
        assert_eq!(
            quote_text_if_needed("\"already\""),
            r#""\"already\"""#,
            "文本本身带引号时必须转义，否则下次读取会丢引号"
        );
        assert_eq!(
            unquote_text(&quote_text_if_needed("a\nb")),
            "a\nb",
            "quote → unquote 往返"
        );
        assert_eq!(
            unquote_text(&quote_text_if_needed("\"quoted\"")),
            "\"quoted\"",
            "带引号文本往返不丢字符"
        );
    }
}
