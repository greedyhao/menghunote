//! raw→typed 保守文本推断（ADR 0027 §6.1-A / §3.5 读取宽松）。
//!
//! M1 只存「原始文本 + 字节 span」，这里按文本形态保守推断：
//! - 引号 → Str；裸数字 → Number；true/false → Bool；
//! - `YYYY-MM-DD` → Date；`[a,b]` → List；flow mapping `{a: b}` → Object；
//! - 其余 → Str。
//!
//! **U-10 不读 types.json**：`pages: "123"` 推断为 Str（已知差异，照留）。
//! 读取宽松（flow-style 也尝试 typed），写回收窄属 M4，不在本层。

use std::collections::BTreeMap;

use chrono::NaiveDate;
use menghunote_bases_core::error::EvalError;
use menghunote_bases_core::value::Value;
use menghunote_storage::{RawProperty, UnverifiedTag};

/// 把一条 raw 属性的文本保守推断为 typed Value。
///
/// 不读任何类型注册表（U-10），纯文本形态判断；不写回、不改 M1 span。
#[must_use]
pub fn infer_raw_value(raw: &str) -> Value {
    let text = raw.trim();
    if text.is_empty() {
        return Value::Null;
    }
    // 引号字符串（单/双），保留内部内容，不解 YAML 转义（保守）。
    if (text.starts_with('"') && text.ends_with('"') && text.len() >= 2)
        || (text.starts_with('\'') && text.ends_with('\'') && text.len() >= 2)
    {
        return Value::Str(text[1..text.len() - 1].to_owned());
    }
    // 布尔（小写优先，同时容忍首字母大写 YAML 形态）。
    match text.to_ascii_lowercase().as_str() {
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        "null" | "~" => return Value::Null,
        _ => {}
    }
    // 裸数字（含负号与小数）。
    if let Ok(number) = text.parse::<f64>() {
        if text.chars().any(|ch| ch.is_ascii_digit()) {
            return Value::Number(number);
        }
    }
    // 日期 YYYY-MM-DD。
    if let Ok(date) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        return Value::Date(date);
    }
    // 列表 [a, b, c]（flow-style）。
    if text.starts_with('[') && text.ends_with(']') {
        let inner = &text[1..text.len() - 1];
        let items = split_flow(inner)
            .into_iter()
            .map(|item| infer_raw_value(item.trim()))
            .collect();
        return Value::checked_list(items);
    }
    // 对象 {a: b, c: d}（flow mapping）。
    if text.starts_with('{') && text.ends_with('}') {
        let inner = &text[1..text.len() - 1];
        let mut map = BTreeMap::new();
        for entry in split_flow(inner) {
            if let Some((key, value)) = entry.split_once(':') {
                let key = key.trim().trim_matches(|c| c == '"' || c == '\'');
                if !key.is_empty() {
                    map.insert(key.to_owned(), infer_raw_value(value.trim()));
                }
            }
        }
        return Value::Object(map);
    }
    // 其余按字符串（含 U-10 的 "123" 引号数字）。
    Value::Str(text.to_owned())
}

/// 按顶层逗号切分 flow 集合（忽略嵌套 `[ ] { }` 与引号内的逗号）。
fn split_flow(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth_square = 0usize;
    let mut depth_curly = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0usize;
    for (index, ch) in text.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '[' => depth_square += 1,
            ']' => depth_square = depth_square.saturating_sub(1),
            '{' => depth_curly += 1,
            '}' => depth_curly = depth_curly.saturating_sub(1),
            ',' if depth_square == 0 && depth_curly == 0 => {
                parts.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// 把 M1 raw 属性列表转成 typed Object（file.properties）。
#[must_use]
pub fn properties_to_object(properties: &[RawProperty]) -> BTreeMap<String, Value> {
    properties
        .iter()
        .map(|prop| (prop.key.clone(), infer_raw_value(&prop.raw_value)))
        .collect()
}

/// 错误态映射示例：core UnverifiedTag → storage UnverifiedTag（U-xx 同值）。
#[must_use]
pub fn map_unverified(tag: &menghunote_bases_core::UnverifiedTag) -> UnverifiedTag {
    UnverifiedTag {
        code: tag.code,
        detail: tag.detail.clone(),
    }
}

/// 把 core 求值错误转成存储侧未核实标签（仅 Unverified 变体；其余返回 None）。
#[must_use]
pub fn unverified_from_error(error: &EvalError) -> Option<UnverifiedTag> {
    match error {
        EvalError::Unverified { code, detail } => Some(UnverifiedTag {
            code,
            detail: detail.clone(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{infer_raw_value, properties_to_object, split_flow};
    use menghunote_bases_core::value::Value;

    #[test]
    fn infers_scalar_kinds() {
        assert_eq!(
            infer_raw_value("\"123\""),
            Value::Str("123".to_owned()),
            "U-10 引号数字→Str"
        );
        assert_eq!(infer_raw_value("123"), Value::Number(123.0));
        assert_eq!(infer_raw_value("-3.5"), Value::Number(-3.5));
        assert_eq!(infer_raw_value("true"), Value::Bool(true));
        assert_eq!(
            infer_raw_value("2026-11-23"),
            Value::Date(chrono::NaiveDate::from_ymd_opt(2026, 11, 23).unwrap())
        );
        assert_eq!(
            infer_raw_value("普通文本"),
            Value::Str("普通文本".to_owned())
        );
    }

    #[test]
    fn infers_flow_list_and_mapping() {
        assert_eq!(
            infer_raw_value("[1, 2, 3]"),
            Value::checked_list(vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0)
            ])
        );
        let object = infer_raw_value("{a: 1, b: \"x\"}");
        match object {
            Value::Object(map) => {
                assert_eq!(map.get("a"), Some(&Value::Number(1.0)));
                assert_eq!(map.get("b"), Some(&Value::Str("x".to_owned())));
            }
            other => panic!("期望 Object，实际 {other:?}"),
        }
    }

    #[test]
    fn split_flow_respects_nesting_and_quotes() {
        let parts = split_flow("a, [1, 2], \"x,y\", {k: v}");
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[1].trim(), "[1, 2]");
        assert_eq!(parts[2].trim(), "\"x,y\"");
    }

    #[test]
    fn empty_properties_to_empty_object() {
        let object = properties_to_object(&[]);
        assert!(object.is_empty());
    }
}
