//! 派生标签抽取（ADR 0027 M1，§6.1-B 的 `file.tags` 行源）。
//!
//! `note_tags` 是 CRDT 权威表，B 事务**绝不写**这里。本模块只从正文与
//! frontmatter 保守抽取 inline/属性标签到 `note_tags_derived`，读接口再把
//! 两表按 `normalize_tag` 合并去重（见 `bases_read`）。
//!
//! 边界（保守，宁可少抽不可抽错）：
//! - 代码块 / 表格 / HTML 块 / 行内代码里的 `#x` 一律不算标签（用
//!   `ParsedMarkdown::opaque_spans()` 排除）；
//! - 转义的 `\#x` 不算；紧跟在字母/数字/下划线后的 `#` 不算（URL 锚点/标识符）；
//! - 嵌套标签 `#a/b` 保留原样，`file.hasTag("a")` 的 `/` 边界匹配留给读接口；
//! - 所有 span 都是相对 `notes.body_md` 的 UTF-8 半开字节区间 `[start,end)`，
//!   含 `#` 前缀（切片可逐字节还原原文），不做 char 换算。

use std::collections::HashSet;

use menghunote_markdown::frontmatter::Frontmatter;
use menghunote_markdown::{parse, Span};

use crate::structure::normalize_tag;

/// 标签来源（落 `note_tags_derived.source`，CHECK 只允许这两个值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum TagSource {
    /// 正文 inline `#tag`。
    Inline,
    /// frontmatter 的 `tags` 属性。
    Frontmatter,
}

impl TagSource {
    /// 写库的稳定字符串。
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Frontmatter => "frontmatter",
        }
    }
}

/// 一条派生标签（含原文 span，供写库与读接口还原）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DerivedTag {
    /// 归一化后的标签名（不含 `#`）。
    pub tag: String,
    /// 来源。
    pub source: TagSource,
    /// `#tag` 在 body_md 里的起始字节（含 `#`）。
    pub start_byte: u64,
    /// 结束字节（不含）。
    pub end_byte: u64,
}

/// 从正文与 frontmatter 抽取全部派生标签，按 (tag, source, start_byte) 去重并保持源码顺序。
pub(crate) fn extract_tags(source: &str, frontmatter: Option<&Frontmatter>) -> Vec<DerivedTag> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if let Some(frontmatter) = frontmatter {
        for property in &frontmatter.properties {
            if !property.key.eq_ignore_ascii_case("tags") {
                continue;
            }
            for (tag, start, end) in
                parse_frontmatter_tags(&property.value, property.value_range.start)
            {
                let key = (tag.clone(), TagSource::Frontmatter, start);
                if seen.insert(key) {
                    out.push(DerivedTag {
                        tag,
                        source: TagSource::Frontmatter,
                        start_byte: start,
                        end_byte: end,
                    });
                }
            }
        }
    }

    // inline 只扫正文区（有 frontmatter 时从 body_start 起），避免重复抽到属性行。
    let body_start = frontmatter.map_or(0, |frontmatter| frontmatter.body_start);
    for (tag, start, end) in scan_inline_tags(source, body_start) {
        let key = (tag.clone(), TagSource::Inline, start);
        if seen.insert(key) {
            out.push(DerivedTag {
                tag,
                source: TagSource::Inline,
                start_byte: start,
                end_byte: end,
            });
        }
    }
    out
}

/// 解析 frontmatter `tags` 的原始值：支持 `[a, b]` / `a, b` / 引号 / 可选 `#` 前缀。
///
/// 只做保守的逗号切分；YAML 复杂形态（块列表、锚点、嵌套）留给 M2 typed 解析。
/// 返回的 span 是 token 在**整篇源码**里的字节区间（含可能的 `#`，不含引号）。
fn parse_frontmatter_tags(raw: &str, value_start: usize) -> Vec<(String, u64, u64)> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(trimmed);
    let mut out = Vec::new();
    for part in inner.split(',') {
        let token = part.trim();
        let token = token.trim_matches(['"', '\'']).trim();
        let token = token.strip_prefix('#').unwrap_or(token).trim();
        if token.is_empty() {
            continue;
        }
        let normalized = normalize_tag(token);
        if normalized.is_empty() {
            continue;
        }
        // 在原始值里定位 token（去掉引号/# 后仍是连续子串）；定位失败就不暴露 span，
        // 宁可丢弃这个标签，也不猜一个可能落在多字节字符中间的偏移。
        let Some(offset) = trimmed.find(token) else {
            continue;
        };
        // token 与 value_start 都来自 `&str`，offset 与 token.len() 都是字节，
        // 因此起点/终点天然落在 UTF-8 char 边界，无需 char 换算。
        let start = value_start.saturating_add(offset);
        let end = start.saturating_add(token.len());
        out.push((normalized, start as u64, end as u64));
    }
    out
}

/// 扫描正文 inline `#tag`，排除原子块与转义。
fn scan_inline_tags(source: &str, body_start: usize) -> Vec<(String, u64, u64)> {
    let parsed = parse(source);
    let mut excluded: Vec<Span> = parsed.opaque_spans().collect();
    excluded.extend(
        parsed
            .constructs
            .iter()
            .filter(|construct| construct.kind == menghunote_markdown::ConstructKind::InlineCode)
            .map(|construct| construct.span),
    );

    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut index = body_start.min(bytes.len());
    while index < bytes.len() {
        if bytes[index] != b'#' {
            index += 1;
            continue;
        }
        // 前置字符是标识符一部分（URL 锚点 / 变量名）时不算标签。
        if index > 0 && (bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_') {
            index += 1;
            continue;
        }
        // 奇数个前导反斜杠 = 转义。
        let mut slashes = 0usize;
        let mut cursor = index;
        while cursor > 0 && bytes[cursor - 1] == b'\\' {
            slashes += 1;
            cursor -= 1;
        }
        if slashes % 2 == 1 {
            index += 1;
            continue;
        }

        let mut end = index + 1;
        if end >= bytes.len() || !is_tag_start(bytes[end]) {
            index += 1;
            continue;
        }
        while end < bytes.len() && is_tag_char(bytes[end]) {
            end += 1;
        }
        // 不能只由分隔符组成（如 `#///`）。
        let name = &source[index + 1..end];
        let normalized = normalize_tag(name);
        if normalized.is_empty()
            || !name
                .bytes()
                .any(|byte| byte.is_ascii_alphanumeric() || byte >= 0x80)
        {
            index += 1;
            continue;
        }
        let span = Span::new(index, end);
        if !excluded
            .iter()
            .any(|atomic| atomic.start <= span.start && span.end <= atomic.end)
            && source.is_char_boundary(index)
            && source.is_char_boundary(end)
        {
            out.push((normalized, index as u64, end as u64));
        }
        index = end;
    }
    out
}

/// 标签首字符：ASCII 字母/数字/下划线，或任意多字节字符起始字节。
fn is_tag_start(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

/// 标签后续字符：在首字符基础上允许 `-` 和 `/`（嵌套标签边界）。
fn is_tag_char(byte: u8) -> bool {
    is_tag_start(byte) || byte == b'-' || byte == b'/'
}

#[cfg(test)]
mod tests {
    use super::{extract_tags, TagSource};

    #[test]
    fn inline_tags_exclude_code_tables_and_escapes() {
        let source = "#a/b #中文 😀#emoji\n`#code`\n\\#escaped\n```\n#fence\n```\n| #cell |\n| --- |\n| x |\n";
        let tags = extract_tags(source, None);
        let inline: Vec<&str> = tags
            .iter()
            .filter(|tag| tag.source == TagSource::Inline)
            .map(|tag| tag.tag.as_str())
            .collect();
        assert!(inline.contains(&"a/b"), "嵌套标签保留原样：{inline:?}");
        assert!(inline.contains(&"中文"), "中文 inline 标签：{inline:?}");
        assert!(inline.contains(&"emoji"), "emoji 前缀后的标签：{inline:?}");
        assert!(!inline.contains(&"code"), "行内代码不算");
        assert!(!inline.contains(&"escaped"), "转义不算");
        assert!(!inline.contains(&"fence"), "代码块不算");
        assert!(!inline.contains(&"cell"), "表格不算");
    }

    #[test]
    fn nested_tag_keeps_slash_and_byte_span_is_exact() {
        let source = "前言 #项目/子项 后文";
        let tags = extract_tags(source, None);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].tag, "项目/子项");
        assert_eq!(tags[0].start_byte, source.find("#项目").unwrap() as u64);
        assert_eq!(
            &source[tags[0].start_byte as usize..tags[0].end_byte as usize],
            "#项目/子项"
        );
    }

    #[test]
    fn frontmatter_tags_are_extracted_with_source_marker() {
        let source = "---\ntags: [工作, #嵌套/标签]\n---\n正文 #inline";
        let frontmatter = menghunote_markdown::frontmatter::parse(source).expect("frontmatter");
        let tags = extract_tags(source, Some(&frontmatter));
        let fm: Vec<&str> = tags
            .iter()
            .filter(|tag| tag.source == TagSource::Frontmatter)
            .map(|tag| tag.tag.as_str())
            .collect();
        assert_eq!(fm, vec!["工作", "嵌套/标签"]);
        for tag in tags
            .iter()
            .filter(|tag| tag.source == TagSource::Frontmatter)
        {
            let slice = &source[tag.start_byte as usize..tag.end_byte as usize];
            assert!(
                slice == "工作" || slice == "嵌套/标签",
                "span 要能切回原文：{slice}"
            );
        }
    }
}
