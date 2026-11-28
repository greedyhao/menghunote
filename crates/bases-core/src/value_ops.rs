//! 类型规则：真值、等值、比较、排序（SPEC_LOCK §3 逐变体签字 + 保守错误态）。
//!
//! - Bool / Number / Str / Date / DateTime：按 §3 签字实现 `== !=` 与比较/排序。
//! - Link / File：按官方 SIGNED 规则（同文件或链接文本相同即等）。
//! - Null / Object / Url / Regex：等值/比较/排序未载明 → 保守错误态（含 `x == null`）。
//! - Html / Image / Icon：参与比较/排序 → U-03 错误态（构造/渲染本身可用）。
//! - Error 参与任何运算都直接传播，不猜。

use std::cmp::Ordering;

use crate::error::{EvalError, UnverifiedTag};
use crate::value::{FileRef, LinkRef, Value};

/// 值的类型名（用于错误详情与 `isType()`）。
#[must_use]
pub fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::Str(_) => "string",
        Value::Date(_) => "date",
        Value::DateTime(_) => "datetime",
        Value::Duration(_) => "duration",
        Value::List(_) => "list",
        Value::Object(_) => "object",
        Value::Link(_) => "link",
        Value::File(_) => "file",
        Value::Url(_) => "url",
        Value::Regex(_) => "regexp",
        Value::Html(_) => "html",
        Value::Image(_) => "image",
        Value::Icon(_) => "icon",
        Value::Unknown => "unknown",
        Value::Error(_) => "error",
    }
}

/// 真值判断（`isTruthy()` 与 `if()` / `filter` 条件共用）。
#[must_use]
pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null | Value::Unknown | Value::Error(_) => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => *number != 0.0 && !number.is_nan(),
        Value::Str(text) => !text.is_empty(),
        Value::List(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
        _ => true,
    }
}

/// 链接目标归一化（等值口径：去 `.md` / 首尾 `/` / 小写）。
fn normalized_target(target: &str) -> String {
    target
        .trim()
        .trim_end_matches(".md")
        .trim_matches('/')
        .to_lowercase()
}

/// Link / File 等值（官方 SIGNED：同文件或链接文本相同即等）。
fn link_file_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Link(a), Value::Link(b)) => {
            normalized_target(&a.target) == normalized_target(&b.target)
        }
        (Value::File(a), Value::File(b)) => a.note_id == b.note_id || a.path == b.path,
        (Value::Link(link), Value::File(file)) | (Value::File(file), Value::Link(link)) => {
            let target = normalized_target(&link.target);
            target == normalized_target(&file.path)
                || target == file.title.to_lowercase()
                || file.path.to_lowercase().ends_with(&format!("/{target}"))
        }
        _ => false,
    }
}

/// 该变体是否参与 U-03 冻结比较。
fn is_render_value(value: &Value) -> bool {
    matches!(value, Value::Html(_) | Value::Image(_) | Value::Icon(_))
}

/// 该变体的等值是否未载明（保守错误态）。
fn is_unspecified_equality(value: &Value) -> bool {
    matches!(
        value,
        Value::Null | Value::Object(_) | Value::Url(_) | Value::Regex(_) | Value::Duration(_)
    )
}

/// 等值 `==`（`!=` 由调用方取反）。
///
/// # Errors
/// Error 传播；Null/Object/Url/Regex/Duration 保守错误态；
/// Html/Image/Icon → U-03；跨标量类型返回 `false`（不报错）。
pub fn values_equal(left: &Value, right: &Value) -> Result<bool, EvalError> {
    if let Value::Error(err) = left {
        return Err(err.clone());
    }
    if let Value::Error(err) = right {
        return Err(err.clone());
    }
    if is_render_value(left) || is_render_value(right) {
        let type_label = if is_render_value(left) {
            type_name(left)
        } else {
            type_name(right)
        };
        return Err(EvalError::unverified(UnverifiedTag::render_comparison(
            type_label,
        )));
    }
    if is_unspecified_equality(left) || is_unspecified_equality(right) {
        return Err(EvalError::TypeError(format!(
            "{} 与 {} 的等值语义未载明，按错误态处理",
            type_name(left),
            type_name(right)
        )));
    }
    if matches!(left, Value::Link(_) | Value::File(_))
        && matches!(right, Value::Link(_) | Value::File(_))
    {
        return Ok(link_file_equal(left, right));
    }
    match (left, right) {
        (Value::Bool(a), Value::Bool(b)) => Ok(a == b),
        (Value::Number(a), Value::Number(b)) => Ok(a == b),
        (Value::Str(a), Value::Str(b)) => Ok(a == b),
        (Value::Date(a), Value::Date(b)) => Ok(a == b),
        (Value::DateTime(a), Value::DateTime(b)) => Ok(a == b),
        (Value::List(a), Value::List(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }
            for (x, y) in a.iter().zip(b.iter()) {
                if !values_equal(x, y)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Value::Unknown, _) | (_, Value::Unknown) => Err(EvalError::TypeError(
            "Unknown 参与等值按错误态处理".to_owned(),
        )),
        _ => Ok(false),
    }
}

/// 比较 `< <= > >=`（排序同口径，小→大）。
///
/// # Errors
/// Number NaN、Bool/Null/Object/Url/Regex/Duration/List/Unknown 比较未载明 → 错误态；
/// Html/Image/Icon → U-03；不同变体间比较 → 错误态。
pub fn values_compare(left: &Value, right: &Value) -> Result<Ordering, EvalError> {
    if let Value::Error(err) = left {
        return Err(err.clone());
    }
    if let Value::Error(err) = right {
        return Err(err.clone());
    }
    if is_render_value(left) || is_render_value(right) {
        let type_label = if is_render_value(left) {
            type_name(left)
        } else {
            type_name(right)
        };
        return Err(EvalError::unverified(UnverifiedTag::render_comparison(
            type_label,
        )));
    }
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => a
            .partial_cmp(b)
            .ok_or_else(|| EvalError::Numeric("NaN 不可参与比较".to_owned())),
        (Value::Str(a), Value::Str(b)) => Ok(a.cmp(b)),
        (Value::Date(a), Value::Date(b)) => Ok(a.cmp(b)),
        (Value::DateTime(a), Value::DateTime(b)) => Ok(a.cmp(b)),
        _ => Err(EvalError::TypeError(format!(
            "{} 与 {} 的比较/排序语义未载明，按错误态处理",
            type_name(left),
            type_name(right)
        ))),
    }
}

/// 对象键路径读取（`obj.k` / `obj["k"]` / `file.properties.status`）。
///
/// # Errors
/// 非 Object 接收者返回类型错误；缺失键返回 `Value::Null`（属性可缺省）。
pub fn member_of(receiver: &Value, key: &str) -> Result<Value, EvalError> {
    match receiver {
        Value::Object(map) => Ok(map.get(key).cloned().unwrap_or(Value::Null)),
        Value::Error(err) => Err(err.clone()),
        other => Err(EvalError::TypeError(format!(
            "{} 不支持属性 `{key}`",
            type_name(other)
        ))),
    }
}

/// 索引读取（List / Object / Str 字符）。
///
/// # Errors
/// 越界、非整数索引、非可索引类型返回错误态。
pub fn index_of(receiver: &Value, index: &Value) -> Result<Value, EvalError> {
    match receiver {
        Value::List(items) => {
            let position = index_as_usize(index)?;
            items.get(position).cloned().ok_or_else(|| {
                EvalError::IndexOutOfBounds(format!("列表长度 {}，索引 {position}", items.len()))
            })
        }
        Value::Object(map) => {
            let key = match index {
                Value::Str(text) => text.clone(),
                _ => {
                    return Err(EvalError::TypeError("对象索引须为字符串".to_owned()));
                }
            };
            Ok(map.get(&key).cloned().unwrap_or(Value::Null))
        }
        Value::Str(text) => {
            let position = index_as_usize(index)?;
            text.chars()
                .nth(position)
                .map(|ch| Value::Str(ch.to_string()))
                .ok_or_else(|| {
                    EvalError::IndexOutOfBounds(format!(
                        "字符串 {} 字符，索引 {position}",
                        text.chars().count()
                    ))
                })
        }
        Value::Error(err) => Err(err.clone()),
        other => Err(EvalError::TypeError(format!(
            "{} 不支持索引",
            type_name(other)
        ))),
    }
}

/// 索引值转 `usize`：负数与 NaN 一律错误态。
fn index_as_usize(index: &Value) -> Result<usize, EvalError> {
    match index {
        Value::Number(number) if number.is_finite() && *number >= 0.0 && number.fract() == 0.0 => {
            Ok(*number as usize)
        }
        other => Err(EvalError::TypeError(format!(
            "索引须为非负整数，实际为 {}",
            type_name(other)
        ))),
    }
}

/// 供 `contains` 系列复用：等值错误态直接冒泡。
#[must_use]
pub fn file_target(file: &FileRef) -> String {
    file.path.clone()
}

/// 供 `linksTo` 复用：链接目标原文。
#[must_use]
pub fn link_target(link: &LinkRef) -> String {
    link.target.clone()
}

#[cfg(test)]
mod tests {
    use super::{is_truthy, values_compare, values_equal};
    use crate::error::EvalError;
    use crate::value::{HtmlValue, Value};

    #[test]
    fn signed_scalar_equality_and_ordering() {
        assert_eq!(
            values_equal(&Value::Number(1.0), &Value::Number(1.0)),
            Ok(true)
        );
        assert_eq!(
            values_equal(&Value::Str("a".into()), &Value::Str("b".into())),
            Ok(false)
        );
        assert!(values_compare(&Value::Number(1.0), &Value::Number(2.0))
            .unwrap()
            .is_lt());
    }

    #[test]
    fn null_object_url_regex_are_error_states() {
        assert!(matches!(
            values_equal(&Value::Number(1.0), &Value::Null),
            Err(EvalError::TypeError(_))
        ));
        assert!(values_equal(&Value::Null, &Value::Null).is_err());
        assert!(values_equal(
            &Value::Url(crate::value::UrlRef::new("https://x")),
            &Value::Url(crate::value::UrlRef::new("https://x"))
        )
        .is_err());
    }

    #[test]
    fn render_comparison_is_frozen_u03() {
        let err = values_equal(
            &Value::Html(HtmlValue::new("<b>x</b>")),
            &Value::Html(HtmlValue::new("<b>x</b>")),
        )
        .unwrap_err();
        assert_eq!(
            err,
            EvalError::unverified(crate::error::UnverifiedTag::render_comparison("html"))
        );
    }

    #[test]
    fn truthiness_matches_spec() {
        assert!(!is_truthy(&Value::Null));
        assert!(!is_truthy(&Value::Number(0.0)));
        assert!(is_truthy(&Value::Number(1.0)));
        assert!(!is_truthy(&Value::Str(String::new())));
    }
}
