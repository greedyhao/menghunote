//! QA 独立验证（严过关 / Edward）：frontmatter span 的 Unicode 边界精度。
//!
//! 在工程师已有的「中文 + emoji」测试之外，补一组「emoji + 组合字符（如 e\u{301}）」
//! 与「组合字符出现在 key 里」的用例，证明 value_range / key_range 落在 UTF-8 char
//! 边界，且按区间切回的子串与缓存原文逐字节一致（ADR 0027 §6.1-A / AC-1）。

use menghunote_markdown::frontmatter::parse;

/// emoji 与组合字符混排：value_range 必须落在 char 边界并精确切回原文。
#[test]
fn qa_value_range_with_emoji_and_combining_marks_is_char_aligned() {
    let source = "---\nname: cafe\u{301}😀\nnote: e\u{301} 组合 🚀\n---\n正文";
    let frontmatter = parse(source).expect("frontmatter 应解析");
    assert_eq!(frontmatter.properties.len(), 2);

    for (property, expected) in frontmatter
        .properties
        .iter()
        .zip(["cafe\u{301}😀", "e\u{301} 组合 🚀"])
    {
        assert_eq!(property.value, expected);
        assert!(
            source.is_char_boundary(property.value_range.start),
            "value_range.start 必须落在 char 边界：{:?}",
            property.value_range
        );
        assert!(
            source.is_char_boundary(property.value_range.end),
            "value_range.end 必须落在 char 边界：{:?}",
            property.value_range
        );
        let sliced = source
            .get(property.value_range.clone())
            .expect("value_range 必须可直接切片");
        assert_eq!(sliced, expected, "截取子串必须与缓存原文逐字节一致");
    }

    // 整块 span / body_start 同样不能被组合字符带偏。
    let body_at = source.find("正文").expect("正文起点");
    assert_eq!(frontmatter.body_start, body_at);
    assert_eq!(&source[frontmatter.span.clone()], &source[..body_at]);
}

/// 组合字符出现在 key 里：key_range 仍按字节精确定位，不把组合符吞进 value。
#[test]
fn qa_key_range_with_combining_mark_does_not_shift_value_range() {
    let source = "---\ncafe\u{301}: 值😀\n---\n正文";
    let frontmatter = parse(source).expect("frontmatter 应解析");
    assert_eq!(frontmatter.properties.len(), 1);
    let property = &frontmatter.properties[0];

    assert_eq!(property.key, "cafe\u{301}");
    assert!(
        source.is_char_boundary(property.key_range.start)
            && source.is_char_boundary(property.key_range.end)
    );
    assert_eq!(&source[property.key_range.clone()], "cafe\u{301}");
    assert_eq!(&source[property.value_range.clone()], "值😀");
    assert_eq!(property.value, "值😀");
}

/// 组合字符 + 引号 + 注释 + 未知字段：原文逐字节保留，未被解析器改写。
#[test]
fn qa_raw_value_preserves_quotes_comments_and_unknown_fields() {
    let source = "---\n# 注释\nname: \"cafe\u{301} 😀\"  \nunknown: [a, b]\nempty:\n---\n正文";
    let frontmatter = parse(source).expect("frontmatter 应解析");
    assert_eq!(frontmatter.properties.len(), 3, "注释行不算属性");

    assert_eq!(frontmatter.properties[0].key, "name");
    assert_eq!(
        &source[frontmatter.properties[0].value_range.clone()],
        "\"cafe\u{301} 😀\"",
        "引号与组合字符原样保留，尾部空格被 trim 但原文区间不含它"
    );
    assert_eq!(frontmatter.properties[1].key, "unknown");
    assert_eq!(
        &source[frontmatter.properties[1].value_range.clone()],
        "[a, b]",
        "未知字段原样保留"
    );
    assert_eq!(frontmatter.properties[2].key, "empty");
    assert!(
        frontmatter.properties[2].value_range.is_empty(),
        "空值区间为空"
    );

    // 整块原文逐字节一致。
    let body_at = source.find("正文").expect("正文起点");
    assert_eq!(&source[..frontmatter.body_start], &source[..body_at]);
}
