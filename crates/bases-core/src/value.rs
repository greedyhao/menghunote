//! Bases 值类型（ADR 0027 §3.3 / SPEC_LOCK §3：17 变体 + Error）。
//!
//! `Html` / `Image` / `Icon` 的构造可用，但参与比较/排序走 U-03 错误态
//! （由 [`crate::value_ops`] 实现，本模块只负责表示与正则编译边界）。

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{DateTime, FixedOffset, NaiveDate};
use regex::{Regex, RegexBuilder};

use crate::error::{EvalError, ResourceLimitKind};
use crate::limits::{
    MAX_LIST_LEN, MAX_REGEX_PATTERN_BYTES, MAX_REGEX_SUBJECT_BYTES, REGEX_DFA_SIZE_LIMIT,
    REGEX_SIZE_LIMIT,
};

/// 时长值：以毫秒为规范单位，`text` 保留构造原文便于 `toString()`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurationValue {
    /// 规范毫秒数（duration 必须在标量运算左侧）。
    pub millis: i64,
    /// 原始文本（如 `5h`）。
    pub text: String,
}

impl DurationValue {
    /// 用毫秒与原文构造。
    #[must_use]
    pub fn new(millis: i64, text: impl Into<String>) -> Self {
        Self {
            millis,
            text: text.into(),
        }
    }

    /// 乘以标量（duration 在左）。
    #[must_use]
    pub fn scaled(self, factor: f64) -> Option<Self> {
        let millis = (self.millis as f64 * factor).round();
        if !millis.is_finite() || millis < i64::MIN as f64 || millis > i64::MAX as f64 {
            return None;
        }
        Some(Self::new(millis as i64, self.text))
    }
}

/// 链接引用：目标原文与可选显示文本。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LinkRef {
    /// 链接目标（去 `#heading` / `|alias` 后）。
    pub target: String,
    /// 显示文本。
    pub display: Option<String>,
}

impl LinkRef {
    /// 构造链接。
    #[must_use]
    pub fn new(target: impl Into<String>, display: Option<String>) -> Self {
        Self {
            target: target.into(),
            display,
        }
    }
}

/// 文件引用（M1 `FileRefView` 的 core 镜像，不带 storage 依赖）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileRef {
    /// 笔记 ID。
    pub note_id: String,
    /// 当前标题。
    pub title: String,
    /// 相对库根的树路径。
    pub path: String,
}

impl FileRef {
    /// 构造文件引用。
    #[must_use]
    pub fn new(
        note_id: impl Into<String>,
        title: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            note_id: note_id.into(),
            title: title.into(),
            path: path.into(),
        }
    }
}

/// URL 引用（可用全部 String 函数、不可用 Link 函数）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UrlRef {
    /// URL 原文。
    pub url: String,
}

impl UrlRef {
    /// 构造 URL。
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self { url: url.into() }
    }
}

/// 正则值：`/abc/g`。正则体交 `regex::Regex` 编译，词法只做定界与转义。
///
/// 不支持 backref / lookaround：编译失败即错误态（U-09 已知差异），不猜语义。
#[derive(Debug, Clone)]
pub struct RegexValue {
    /// pattern 原文。
    pub pattern: String,
    /// flags 原文（支持 `g` / `i` / `m` / `s`）。
    pub flags: String,
    /// 编译后的 RE2 自动机（Arc 便于 Value 克隆）。
    compiled: Arc<Regex>,
}

impl PartialEq for RegexValue {
    fn eq(&self, other: &Self) -> bool {
        self.pattern == other.pattern && self.flags == other.flags
    }
}

impl Eq for RegexValue {}

impl RegexValue {
    /// 编译正则字面量：pattern ≤ 512B、size/dfa ≤ 1 MiB、flags 仅 g/i/m/s。
    ///
    /// # Errors
    /// pattern 超长返回 `ResourceLimit(RegexPatternLen)`；未知 flag、backref、
    /// lookaround 或编译超限返回 `UnsupportedRegex`。
    pub fn compile(pattern: &str, flags: &str) -> Result<Self, EvalError> {
        if pattern.len() > MAX_REGEX_PATTERN_BYTES {
            return Err(EvalError::resource(ResourceLimitKind::RegexPatternLen));
        }
        let mut case_insensitive = false;
        let mut multi_line = false;
        let mut dot_matches_new_line = false;
        let mut seen_g = false;
        for flag in flags.chars() {
            match flag {
                'g' if !seen_g => seen_g = true,
                'i' => case_insensitive = true,
                'm' => multi_line = true,
                's' => dot_matches_new_line = true,
                other => {
                    return Err(EvalError::UnsupportedRegex(format!(
                        "不支持的正则 flag：{other}（仅 g/i/m/s；backref/lookaround 亦不支持）"
                    )));
                }
            }
        }
        let compiled = RegexBuilder::new(pattern)
            .size_limit(REGEX_SIZE_LIMIT)
            .dfa_size_limit(REGEX_DFA_SIZE_LIMIT)
            .case_insensitive(case_insensitive)
            .multi_line(multi_line)
            .dot_matches_new_line(dot_matches_new_line)
            .build()
            .map_err(|err| {
                EvalError::UnsupportedRegex(format!(
                    "正则编译失败（不支持 backref/lookaround 或超出 size limit）：{err}"
                ))
            })?;
        Ok(Self {
            pattern: pattern.to_owned(),
            flags: flags.to_owned(),
            compiled: Arc::new(compiled),
        })
    }

    /// 是否全局匹配（`g` flag）。
    #[must_use]
    pub fn is_global(&self) -> bool {
        self.flags.contains('g')
    }

    /// 底层编译后的正则。
    #[must_use]
    pub fn regex(&self) -> &Regex {
        &self.compiled
    }

    /// `matches()`：subject ≤ 1 MiB，否则错误态。
    ///
    /// # Errors
    /// subject 超限返回 `ResourceLimit(RegexSubjectLen)`。
    pub fn check_subject(&self, subject: &str) -> Result<(), EvalError> {
        if subject.len() > MAX_REGEX_SUBJECT_BYTES {
            return Err(EvalError::resource(ResourceLimitKind::RegexSubjectLen));
        }
        Ok(())
    }
}

/// 渲染 HTML 值（比较语义 U-03 冻结）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HtmlValue {
    /// HTML 原文。
    pub html: String,
}

impl HtmlValue {
    /// 构造 HTML 值。
    #[must_use]
    pub fn new(html: impl Into<String>) -> Self {
        Self { html: html.into() }
    }
}

/// 图片引用（比较语义 U-03 冻结）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImageRef {
    /// 图片路径。
    pub path: String,
}

impl ImageRef {
    /// 构造图片引用。
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }
}

/// 图标引用（比较语义 U-03 冻结）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IconRef {
    /// Lucide 图标名。
    pub name: String,
}

impl IconRef {
    /// 构造图标引用。
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Bases 求值值（17 变体 + `Error` 错误态载体）。
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// 空值（比较规则未载明，一律错误态）。
    Null,
    /// 布尔。
    Bool(bool),
    /// 双精度数。
    Number(f64),
    /// 字符串。
    Str(String),
    /// 日期。
    Date(NaiveDate),
    /// 带时区时刻。
    DateTime(DateTime<FixedOffset>),
    /// 时长。
    Duration(DurationValue),
    /// 列表（长度受 `MAX_LIST_LEN` 约束）。
    List(Vec<Value>),
    /// 对象（`obj["k"]` / `obj.k` / `file.properties`）。
    Object(BTreeMap<String, Value>),
    /// 链接。
    Link(LinkRef),
    /// 文件。
    File(FileRef),
    /// URL。
    Url(UrlRef),
    /// 正则。
    Regex(RegexValue),
    /// 渲染 HTML（U-03 冻结比较）。
    Html(HtmlValue),
    /// 渲染图片（U-03 冻结比较）。
    Image(ImageRef),
    /// 渲染图标（U-03 冻结比较）。
    Icon(IconRef),
    /// 一切未核实/未知类型的兜底错误态。
    Unknown,
    /// 求值错误（单格隔离：不冒泡整表崩溃）。
    Error(EvalError),
}

impl Value {
    /// 构造受限列表：超过 `MAX_LIST_LEN` 返回错误态而非 panic。
    #[must_use]
    pub fn checked_list(values: Vec<Value>) -> Self {
        if values.len() > MAX_LIST_LEN {
            Self::Error(EvalError::resource(ResourceLimitKind::ListLen))
        } else {
            Self::List(values)
        }
    }

    /// 是否为错误态。
    #[must_use]
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error(_))
    }

    /// 提取错误态（非错误返回 `None`）。
    #[must_use]
    pub fn as_error(&self) -> Option<&EvalError> {
        match self {
            Self::Error(err) => Some(err),
            _ => None,
        }
    }

    /// 把任意错误收敛为值错误态（顶层 `eval_cell` 使用）。
    #[must_use]
    pub fn from_result(result: Result<Self, EvalError>) -> Self {
        result.unwrap_or_else(Self::Error)
    }
}

/// 数字转 JS 风格字符串：`3.0 → "3"`，`3.14 → "3.14"`，非有限数 → 错误态。
///
/// # Errors
/// NaN / 无穷返回 `EvalError::Numeric`。
pub fn format_number(number: f64) -> Result<String, EvalError> {
    if !number.is_finite() {
        return Err(EvalError::Numeric("非有限数不可转字符串".to_owned()));
    }
    if number == 0.0 {
        return Ok("0".to_owned());
    }
    let text = number.to_string();
    if let Some(stripped) = text.strip_suffix(".0") {
        Ok(stripped.to_owned())
    } else {
        Ok(text)
    }
}

/// 解析时长文本：`5h` / `30m` / `2d` / `1500ms` / `1.5h`。
///
/// # Errors
/// 无法解析或溢出返回 `EvalError::Numeric`。
pub fn parse_duration(text: &str) -> Result<DurationValue, EvalError> {
    let trimmed = text.trim();
    let split_at = trimmed
        .char_indices()
        .find(|(_, ch)| ch.is_alphabetic())
        .map_or(trimmed.len(), |(index, _)| index);
    let (amount_text, unit) = trimmed.split_at(split_at);
    let amount: f64 = amount_text.parse().map_err(|_| {
        EvalError::Numeric(format!(
            "无法解析时长数值：{amount_text:?}（原文 {text:?}）"
        ))
    })?;
    let factor_ms: f64 = match unit.to_ascii_lowercase().as_str() {
        "ms" => 1.0,
        "s" | "sec" => 1_000.0,
        "m" | "min" => 60_000.0,
        "h" | "hr" => 3_600_000.0,
        "d" | "day" => 86_400_000.0,
        other => {
            return Err(EvalError::Numeric(format!(
                "不支持的时长单位：{other:?}（原文 {text:?}）"
            )));
        }
    };
    let millis = (amount * factor_ms).round();
    if !millis.is_finite() || millis < i64::MIN as f64 || millis > i64::MAX as f64 {
        return Err(EvalError::Numeric(format!("时长溢出：{text:?}")));
    }
    Ok(DurationValue::new(millis as i64, trimmed.to_owned()))
}

/// 比较辅助：把 `Ordering` 反转为从大到小（排序只用小→大，保留供扩展）。
#[allow(dead_code)]
pub(crate) fn reverse_ordering(ordering: Ordering) -> Ordering {
    match ordering {
        Ordering::Less => Ordering::Greater,
        Ordering::Equal => Ordering::Equal,
        Ordering::Greater => Ordering::Less,
    }
}

#[cfg(test)]
mod tests {
    use super::{format_number, parse_duration, RegexValue, Value};
    use crate::error::ResourceLimitKind;

    #[test]
    fn regex_value_compiles_and_reports_limits() {
        let regex = RegexValue::compile("^a(b+)$", "gi").expect("简单正则应可编译");
        assert!(regex.is_global());
        assert!(regex.regex().is_match("abbb"));
        assert!(
            RegexValue::compile("(a)\\1", "").is_err(),
            "backref 须错误态"
        );
        assert!(RegexValue::compile("a", "z").is_err(), "未知 flag 须错误态");
        let long = "a".repeat(600);
        assert_eq!(
            RegexValue::compile(&long, "").unwrap_err(),
            crate::error::EvalError::resource(ResourceLimitKind::RegexPatternLen)
        );
    }

    #[test]
    fn value_helpers_cover_basics() {
        assert_eq!(format_number(3.0).unwrap(), "3");
        assert_eq!(format_number(3.14159).unwrap(), "3.14159");
        assert!(format_number(f64::NAN).is_err());
        assert_eq!(parse_duration("5h").unwrap().millis, 18_000_000);
        assert!(parse_duration("3光年").is_err());
        assert!(Value::checked_list(vec![]).is_error().not());
    }

    // bool::not 让断言读起来更直观，避免引入额外依赖。
    trait Not {
        fn not(self) -> bool;
    }
    impl Not for bool {
        fn not(self) -> bool {
            !self
        }
    }
}
