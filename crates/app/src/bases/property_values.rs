//! Bases 筛选值编辑 / 属性值输入的**纯模型**（无 GPUI、无 IO，可单测）。
//!
//! 本模块回答三件事：
//!
//! 1. **类型推断**（[`PropertyValueKind`]）：从一篇或多篇笔记的 frontmatter 值
//!    （[`menghunote_bases_core::value::Value`]）推断属性值类型，决定 UI 用哪种
//!    编辑控件（文本 / 数字 / 日期 / 复选框 / 列表）；
//! 2. **输入规范化**：日期（[`normalize_date`]）、数字（[`parse_number`]）、
//!    复选框（[`parse_checkbox`]）、列表（[`split_list`] / [`join_list`]）与
//!    按类型统一校验（[`normalize_value`]）；
//! 3. **候选值聚合**（[`note_property_candidates`]）：把全库笔记里某个
//!    `note.*` 属性的已有值转成去重升序的候选，供值选择器展示。
//!
//! # 边界
//!
//! - **不解析 YAML**：输入要么是已经 typed 的 [`Value`]（由
//!   `menghunote_bases_query::raw_to_typed` 从 frontmatter 保守推断），要么是用户
//!   在控件里输入的纯文本；本模块不读源码、不生成写回区间、不碰 `.base` 文本。
//! - **`file.*` 不在这里**：文件名 / 路径 / 标签等候选仍由 `view.rs` 的
//!   `filter_value_choices` 负责；本模块的候选只处理 `note.*`（非 `note.*` 返回空）。
//! - 日历合法性复用 [`menghunote_markdown::frontmatter::parse_date`]（同一套闰年 /
//!   月份天数 / 年份范围口径），不重复实现 YAML 值解析器。
//!
//! # 依赖方向
//!
//! `view.rs` → `property_values` → `menghunote-bases-core` + `menghunote-markdown`
//! + `std`。不依赖 GPUI / storage / 文件系统；业务路径无 `unwrap`。

use std::collections::BTreeSet;
use std::fmt;

use menghunote_bases_core::context::NoteView;
use menghunote_bases_core::value::{format_number, Value};

/// 属性值在编辑控件里的类型（由已有值推断，不是持久化字段）。
///
/// 推断规则见 [`PropertyValueKind::from_values`]；`Unknown` 表示「无法用单一控件
/// 表达」（对象 / 错误态 / 混合类型），UI 应退回文本框。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropertyValueKind {
    /// 普通文本（含引号文本、空值、无法归类的写法）。
    Text,
    /// 十进制数字（可带正负号 / 小数点 / 指数）。
    Number,
    /// 日期（`Value::Date` / `Value::DateTime`），编辑后统一成 `YYYY-MM-DD`。
    Date,
    /// 复选框（`true` / `false`）。
    Checkbox,
    /// 列表（`Value::List`），编辑后统一成 `a, b, c`。
    List,
    /// 无法推断（对象 / 链接 / 错误态等，或混杂类型）。
    Unknown,
}

impl PropertyValueKind {
    /// 从一批已有值推断属性类型。
    ///
    /// 规则（**有意保守**，宁可退回文本框也不猜）：
    ///
    /// 1. `Value::Null` 视为「没有值」直接跳过（空属性默认 [`Text`](Self::Text)）；
    /// 2. 单个值的类型：字符串 → [`Text`](Self::Text)（引号文本保持文本，不把
    ///    `"123"` 猜成数字）；数字 → [`Number`](Self::Number)；布尔 →
    ///    [`Checkbox`](Self::Checkbox)；日期 / 时刻 → [`Date`](Self::Date)；
    ///    列表 → [`List`](Self::List)；其余（对象 / 链接 / 错误态等）→
    ///    [`Unknown`](Self::Unknown)；
    /// 3. 只要出现一个 [`Unknown`](Self::Unknown)，整体就是 `Unknown`；
    /// 4. 有效值的类型一致 → 该类型；**混杂**（如既有数字又有字符串）→
    ///    [`Text`](Self::Text)（文本输入是唯一不会写坏值的兜底）。
    #[must_use]
    pub fn from_values(values: &[Value]) -> Self {
        let mut inferred: Option<Self> = None;
        for value in values {
            if matches!(value, Value::Null) {
                continue;
            }
            let current = Self::from_value(value);
            if current == Self::Unknown {
                return Self::Unknown;
            }
            match inferred {
                None => inferred = Some(current),
                Some(previous) if previous != current => return Self::Text,
                Some(_) => {}
            }
        }
        inferred.unwrap_or(Self::Text)
    }

    /// 单个值的类型（[`from_values`](Self::from_values) 的单值版本）。
    ///
    /// 空值（`Value::Null`）按 [`Text`](Self::Text) 处理，与「空属性默认文本框」
    /// 一致；其余规则同 [`from_values`](Self::from_values)。
    #[must_use]
    pub fn from_value(value: &Value) -> Self {
        match value {
            Value::Null | Value::Str(_) => Self::Text,
            Value::Number(_) => Self::Number,
            Value::Bool(_) => Self::Checkbox,
            Value::Date(_) | Value::DateTime(_) => Self::Date,
            Value::List(_) => Self::List,
            _ => Self::Unknown,
        }
    }

    /// 稳定短名（诊断 / 测试 / 未来类型表用）；不随展示文案变化。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Date => "date",
            Self::Checkbox => "checkbox",
            Self::List => "list",
            Self::Unknown => "unknown",
        }
    }
}

/// 属性值规范化 / 校验错误。
///
/// 面向用户的中文消息，携带出错原文，便于 UI 直接展示；实现 [`std::error::Error`]，
/// 宿主可 `?` 到 `anyhow`。（`app` crate 没有直接依赖 `thiserror`，这里手写
/// [`fmt::Display`]。）
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyValueError {
    /// 该类型不接受空输入（数字 / 日期 / 复选框）；清空属性由调用方决定。
    Empty {
        /// 期望的类型。
        kind: PropertyValueKind,
    },
    /// 无法解析为数字（含 `NaN` / 无穷 / 非十进制写法）。
    InvalidNumber {
        /// 用户输入的原文。
        input: String,
    },
    /// 无法解析为合法日历日期。
    InvalidDate {
        /// 用户输入的原文。
        input: String,
    },
    /// 无法解析为复选框（只接受 true/false/yes/no/是/否/1/0）。
    InvalidCheckbox {
        /// 用户输入的原文。
        input: String,
    },
}

impl fmt::Display for PropertyValueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty { kind } => write!(formatter, "属性值不能为空（{}）", kind.as_str()),
            Self::InvalidNumber { input } => write!(formatter, "无法解析为数字：{input:?}"),
            Self::InvalidDate { input } => {
                write!(formatter, "无法解析为日期（YYYY-MM-DD）：{input:?}")
            }
            Self::InvalidCheckbox { input } => write!(
                formatter,
                "无法解析为复选框（true/false/yes/no/是/否/1/0）：{input:?}"
            ),
        }
    }
}

impl std::error::Error for PropertyValueError {}

/// 把用户输入规范成该类型的**展示文本**；不合法返回 [`PropertyValueError`]。
///
/// - [`Text`](PropertyValueKind::Text) / [`Unknown`](PropertyValueKind::Unknown)：
///   原样返回（`Unknown` 是「无法推断」，UI 用文本框，按文本兜底）；
/// - [`Number`](PropertyValueKind::Number)：解析后按 JS 风格输出（`3.0 → "3"`）；
/// - [`Date`](PropertyValueKind::Date)：归一化成零填充 `YYYY-MM-DD`；
/// - [`Checkbox`](PropertyValueKind::Checkbox)：输出 `true` / `false`；
/// - [`List`](PropertyValueKind::List)：按 [`split_list`] 拆分后 [`join_list`] 重排。
///
/// 数字 / 日期 / 复选框的**空输入**返回 [`PropertyValueError::Empty`]；文本 / 列表
/// 的空输入是合法的「清空」值（返回空串）。
///
/// # Errors
///
/// 输入无法按 `kind` 解析时返回 [`PropertyValueError`]（见各变体）。
pub fn normalize_value(kind: PropertyValueKind, input: &str) -> Result<String, PropertyValueError> {
    match kind {
        PropertyValueKind::Text | PropertyValueKind::Unknown => Ok(input.to_owned()),
        PropertyValueKind::Number => {
            if input.trim().is_empty() {
                return Err(PropertyValueError::Empty { kind });
            }
            let number = parse_number(input).ok_or_else(|| PropertyValueError::InvalidNumber {
                input: input.to_owned(),
            })?;
            format_number(number).map_err(|_| PropertyValueError::InvalidNumber {
                input: input.to_owned(),
            })
        }
        PropertyValueKind::Date => {
            if input.trim().is_empty() {
                return Err(PropertyValueError::Empty { kind });
            }
            normalize_date(input).ok_or_else(|| PropertyValueError::InvalidDate {
                input: input.to_owned(),
            })
        }
        PropertyValueKind::Checkbox => {
            if input.trim().is_empty() {
                return Err(PropertyValueError::Empty { kind });
            }
            parse_checkbox(input)
                .map(|flag| flag.to_string())
                .ok_or_else(|| PropertyValueError::InvalidCheckbox {
                    input: input.to_owned(),
                })
        }
        PropertyValueKind::List => Ok(join_list(&split_list(input))),
    }
}

/// 归一化日期：接受 `YYYY-MM-DD` / `YYYY/MM/DD` / `YYYY.MM.DD`，输出零填充
/// `YYYY-MM-DD`；非法日历日期（含闰年规则）返回 `None`。
///
/// 规则：
/// - 首尾空白忽略；分隔符必须是 `-` / `/` / `.` 之一，且三段**同一分隔符**
///   （`2024-01/05` 这类混用直接拒绝，不猜）；
/// - 年必须 4 位数字，月 / 日 1–2 位数字（`2024/1/5` → `2024-01-05`）；
/// - 只接受 ASCII 数字（全角数字 / 正负号 / 内部空白一律拒绝）；
/// - 年 1..=9999、月 1..=12、日按当月实际天数（闰年 2 月 29 天）校验。
#[must_use]
pub fn normalize_date(input: &str) -> Option<String> {
    let text = input.trim();
    // 第一个非数字字符就是分隔符；没有分隔符（纯数字）或不是三种分隔符之一都拒绝。
    let separator = text.chars().find(|ch| !ch.is_ascii_digit())?;
    if !matches!(separator, '-' | '/' | '.') {
        return None;
    }
    let mut parts = text.split(separator);
    let year = parts.next()?;
    let month = parts.next()?;
    let day = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if year.len() != 4 || !is_ascii_digits(year) {
        return None;
    }
    if !is_short_ascii_digits(month) || !is_short_ascii_digits(day) {
        return None;
    }
    let year: i32 = year.parse().ok()?;
    let month: u32 = month.parse().ok()?;
    let day: u32 = day.parse().ok()?;
    let normalized = format!("{year:04}-{month:02}-{day:02}");
    // 日历合法性（闰年 / 月份天数 / 年份范围）复用 markdown 的同一套口径。
    menghunote_markdown::frontmatter::parse_date(&normalized).map(|_| normalized)
}

/// 解析十进制数字；空串 / 非数字 / `NaN` / 无穷返回 `None`。
///
/// 接受 Rust `f64` 字面量：可选正负号、小数点、指数（`1e3`）；拒绝十六进制
/// （`0x10`）、下划线（`1_000`）、千分位（`1,000`）等非十进制写法。
#[must_use]
pub fn parse_number(input: &str) -> Option<f64> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    let number: f64 = text.parse().ok()?;
    number.is_finite().then_some(number)
}

/// 解析复选框：`true` / `false` / `yes` / `no` / `是` / `否` / `1` / `0`。
///
/// 首尾空白忽略；英文大小写不敏感（`TRUE` / `No` 均可）；其它写法返回 `None`。
#[must_use]
pub fn parse_checkbox(input: &str) -> Option<bool> {
    let text = input.trim();
    if text.eq_ignore_ascii_case("true")
        || text.eq_ignore_ascii_case("yes")
        || text == "是"
        || text == "1"
    {
        Some(true)
    } else if text.eq_ignore_ascii_case("false")
        || text.eq_ignore_ascii_case("no")
        || text == "否"
        || text == "0"
    {
        Some(false)
    } else {
        None
    }
}

/// 拆分列表输入：按英文逗号 `,`、中文逗号 `，`、换行 `\n` / `\r` 切分。
///
/// 每项 `trim` 后丢弃空项（`"a, , b"` → `["a", "b"]`）；**不去重**（保留用户
/// 重复项，去重由候选聚合负责）。项内不转义：列表是纯文本输入，不是 YAML。
#[must_use]
pub fn split_list(input: &str) -> Vec<String> {
    input
        .split([',', '，', '\n', '\r'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// 合并列表：每项 `trim`、丢弃空项后用 `", "` 连接（[`split_list`] 的逆运算）。
///
/// 项内若含分隔符（逗号 / 换行）不会被转义——本函数只生成**展示文本**，写回
/// YAML 列表由写回层负责。
#[must_use]
pub fn join_list<S: AsRef<str>>(items: &[S]) -> String {
    let mut out = String::new();
    for item in items {
        let item = item.as_ref().trim();
        if item.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(item);
    }
    out
}

/// 把一个 typed 值转成**展示字符串**（候选值 / 输入框回填用）。
///
/// 只处理能表达成单行文本的值：字符串、数字（JS 风格，`3.0 → "3"`）、布尔
/// （`true` / `false`）、日期（`YYYY-MM-DD`）、时刻（RFC 3339）、列表（逐项展示
/// 后 `, ` 连接）、链接（显示文本优先，否则目标）与 URL。空值 / 对象 / 错误态等
/// 无法表达成单个值的返回 `None`（候选里跳过，不写 `null` 占位）。
#[must_use]
pub fn value_display(value: &Value) -> Option<String> {
    match value {
        Value::Str(text) => Some(text.clone()),
        Value::Number(number) => format_number(*number).ok(),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Date(date) => Some(date.to_string()),
        Value::DateTime(datetime) => Some(datetime.to_rfc3339()),
        Value::List(items) => {
            let texts: Vec<String> = items.iter().filter_map(value_display).collect();
            Some(join_list(&texts))
        }
        Value::Link(link) => Some(link.display.clone().unwrap_or_else(|| link.target.clone())),
        Value::Url(url) => Some(url.url.clone()),
        _ => None,
    }
}

/// 按属性表达式聚合**已有候选值**（只处理 `note.*`）。
///
/// 对每篇笔记取 `properties[key]`（`note.` 前缀已去掉，扁平 key 精确匹配），转
/// 成展示字符串（[`value_display`]）后去重、升序（字节序，与 `view.rs` 的
/// `filter_value_choices` 一致）。空串、空值、对象等不可展示的值跳过。
///
/// **非 `note.*`**（`file.*` / `formula.*` / 裸标识符 / 空串）一律返回空：文件属性
/// 候选仍由 `view.rs` 负责，本模块不重复其口径。
///
/// 参数是 `IntoIterator<Item = &NoteView>`，可直接传 `&[NoteView]` 或
/// `document.notes().iter()`，避免为了一个切片克隆全库笔记。
#[must_use]
pub fn note_property_candidates<'a, I>(property: &str, notes: I) -> Vec<String>
where
    I: IntoIterator<Item = &'a NoteView>,
{
    let Some(key) = property.trim().strip_prefix("note.") else {
        return Vec::new();
    };
    if key.is_empty() {
        return Vec::new();
    }
    let mut candidates: BTreeSet<String> = BTreeSet::new();
    for note in notes {
        let Some(text) = note.properties.get(key).and_then(value_display) else {
            continue;
        };
        if !text.is_empty() {
            candidates.insert(text);
        }
    }
    candidates.into_iter().collect()
}

/// 是否非空且全为 ASCII 数字。
fn is_ascii_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// 是否 1–2 位 ASCII 数字（月 / 日的输入形态）。
fn is_short_ascii_digits(text: &str) -> bool {
    text.len() <= 2 && is_ascii_digits(text)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use chrono::{FixedOffset, NaiveDate, TimeZone};
    use menghunote_bases_core::context::NoteView;
    use menghunote_bases_core::value::{LinkRef, UrlRef, Value};

    use super::{
        join_list, normalize_date, normalize_value, note_property_candidates, parse_checkbox,
        parse_number, split_list, value_display, PropertyValueError, PropertyValueKind,
    };

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("测试日期必须是合法日历日期")
    }

    fn note_with(properties: &[(&str, Value)]) -> NoteView {
        let mut note = NoteView::new("note-1", "标题", "标题.md");
        for (key, value) in properties {
            note.properties.insert((*key).to_owned(), value.clone());
        }
        note
    }

    // ------------------------------------------------------------------
    // 类型推断
    // ------------------------------------------------------------------

    #[test]
    fn kind_from_values_empty_defaults_to_text() {
        assert_eq!(PropertyValueKind::from_values(&[]), PropertyValueKind::Text);
        assert_eq!(
            PropertyValueKind::from_values(&[Value::Null, Value::Null]),
            PropertyValueKind::Text
        );
    }

    #[test]
    fn kind_from_value_null_and_text_are_text() {
        assert_eq!(
            PropertyValueKind::from_value(&Value::Null),
            PropertyValueKind::Text
        );
        assert_eq!(
            PropertyValueKind::from_value(&Value::Str("2024-01-05".to_owned())),
            PropertyValueKind::Text
        );
    }

    #[test]
    fn kind_from_values_number() {
        assert_eq!(
            PropertyValueKind::from_values(&[Value::Number(1.0), Value::Number(2.5)]),
            PropertyValueKind::Number
        );
    }

    #[test]
    fn kind_from_values_checkbox() {
        assert_eq!(
            PropertyValueKind::from_values(&[Value::Bool(true), Value::Bool(false)]),
            PropertyValueKind::Checkbox
        );
    }

    #[test]
    fn kind_from_values_date_and_datetime() {
        let datetime = FixedOffset::east_opt(8 * 3600)
            .expect("合法时区偏移")
            .with_ymd_and_hms(2024, 1, 5, 12, 30, 0)
            .single()
            .expect("合法时刻");
        assert_eq!(
            PropertyValueKind::from_values(&[Value::Date(date(2024, 1, 5))]),
            PropertyValueKind::Date
        );
        assert_eq!(
            PropertyValueKind::from_values(&[Value::DateTime(datetime)]),
            PropertyValueKind::Date
        );
    }

    #[test]
    fn kind_from_values_list() {
        assert_eq!(
            PropertyValueKind::from_values(&[Value::List(vec![
                Value::Str("a".to_owned()),
                Value::Str("b".to_owned()),
            ])]),
            PropertyValueKind::List
        );
    }

    #[test]
    fn kind_from_values_mixed_concrete_types_fall_back_to_text() {
        assert_eq!(
            PropertyValueKind::from_values(&[Value::Number(1.0), Value::Str("一".to_owned()),]),
            PropertyValueKind::Text
        );
        assert_eq!(
            PropertyValueKind::from_values(&[Value::Bool(true), Value::List(Vec::new())]),
            PropertyValueKind::Text
        );
    }

    #[test]
    fn kind_from_values_unknown_wins() {
        assert_eq!(
            PropertyValueKind::from_values(&[Value::Object(BTreeMap::new())]),
            PropertyValueKind::Unknown
        );
        assert_eq!(
            PropertyValueKind::from_values(&[Value::Number(1.0), Value::Unknown]),
            PropertyValueKind::Unknown
        );
    }

    #[test]
    fn kind_as_str_is_stable() {
        let cases = [
            (PropertyValueKind::Text, "text"),
            (PropertyValueKind::Number, "number"),
            (PropertyValueKind::Date, "date"),
            (PropertyValueKind::Checkbox, "checkbox"),
            (PropertyValueKind::List, "list"),
            (PropertyValueKind::Unknown, "unknown"),
        ];
        for (kind, expected) in cases {
            assert_eq!(kind.as_str(), expected);
        }
    }

    // ------------------------------------------------------------------
    // 日期
    // ------------------------------------------------------------------

    #[test]
    fn normalize_date_accepts_three_separators_and_pads() {
        assert_eq!(normalize_date("2024-01-05"), Some("2024-01-05".to_owned()));
        assert_eq!(normalize_date("2024/1/5"), Some("2024-01-05".to_owned()));
        assert_eq!(normalize_date("2024.12.31"), Some("2024-12-31".to_owned()));
        assert_eq!(
            normalize_date("  2024/01/05  "),
            Some("2024-01-05".to_owned())
        );
    }

    #[test]
    fn normalize_date_rejects_malformed() {
        for input in [
            "",
            "   ",
            "2024",
            "2024-1",
            "2024-01-05-06",
            "2024-01/05",
            "2024/01-05",
            "24-01-05",
            "2024-001-05",
            "2024-01-005",
            "abcd-01-05",
            "2024-01-05T00:00:00",
            "2024 01 05",
            "2024-01- 05",
            "２０２４-０１-０５",
        ] {
            assert_eq!(normalize_date(input), None, "应拒绝：{input:?}");
        }
    }

    #[test]
    fn normalize_date_rejects_impossible_calendar_dates() {
        for input in [
            "2024-00-10",
            "2024-13-01",
            "2024-01-00",
            "2024-01-32",
            "2024-04-31",
            "2023-02-29",
            "0000-01-05",
        ] {
            assert_eq!(normalize_date(input), None, "应拒绝：{input:?}");
        }
    }

    #[test]
    fn normalize_date_handles_leap_years() {
        assert_eq!(normalize_date("2024-02-29"), Some("2024-02-29".to_owned()));
        assert_eq!(normalize_date("2000-02-29"), Some("2000-02-29".to_owned()));
        assert_eq!(normalize_date("1900-02-29"), None);
        assert_eq!(normalize_date("2100-02-29"), None);
        assert_eq!(normalize_date("2023-02-28"), Some("2023-02-28".to_owned()));
    }

    // ------------------------------------------------------------------
    // 数字 / 复选框
    // ------------------------------------------------------------------

    #[test]
    fn parse_number_accepts_decimal_forms() {
        assert_eq!(parse_number("3"), Some(3.0));
        assert_eq!(parse_number(" -2.5 "), Some(-2.5));
        assert_eq!(parse_number("+1"), Some(1.0));
        assert_eq!(parse_number("1e3"), Some(1000.0));
        assert_eq!(parse_number("0"), Some(0.0));
    }

    #[test]
    fn parse_number_rejects_non_finite_and_garbage() {
        for input in [
            "", "  ", "abc", "NaN", "inf", "-inf", "1,000", "0x10", "1_000", "一",
        ] {
            assert_eq!(parse_number(input), None, "应拒绝：{input:?}");
        }
    }

    #[test]
    fn parse_checkbox_accepts_english_and_chinese() {
        for input in ["true", "TRUE", "yes", "Yes", "1", "是", " 是 "] {
            assert_eq!(parse_checkbox(input), Some(true), "应为 true：{input:?}");
        }
        for input in ["false", "False", "no", "NO", "0", "否", " 否 "] {
            assert_eq!(parse_checkbox(input), Some(false), "应为 false：{input:?}");
        }
    }

    #[test]
    fn parse_checkbox_rejects_unknown() {
        for input in ["", "  ", "maybe", "2", "-1", "是 否", "y", "n"] {
            assert_eq!(parse_checkbox(input), None, "应拒绝：{input:?}");
        }
    }

    // ------------------------------------------------------------------
    // 列表
    // ------------------------------------------------------------------

    #[test]
    fn split_list_splits_commas_and_newlines() {
        assert_eq!(
            split_list("a, b，c\nd\r\n e "),
            vec![
                "a".to_owned(),
                "b".to_owned(),
                "c".to_owned(),
                "d".to_owned(),
                "e".to_owned(),
            ]
        );
        // 项内逗号不转义：纯文本列表，不是 YAML。
        assert_eq!(split_list("a b, c"), vec!["a b".to_owned(), "c".to_owned()]);
    }

    #[test]
    fn split_list_ignores_empty_items() {
        assert!(split_list("").is_empty());
        assert!(split_list(" , ，\n\r\n ").is_empty());
        assert_eq!(split_list("a,,b"), vec!["a".to_owned(), "b".to_owned()]);
    }

    #[test]
    fn join_list_trims_and_skips_empty() {
        assert_eq!(
            join_list(&[" a ".to_owned(), String::new(), "b".to_owned()]),
            "a, b"
        );
        assert_eq!(join_list::<String>(&[]), "");
        assert_eq!(join_list(&["  ".to_owned()]), "");
    }

    #[test]
    fn join_list_round_trips_split_list() {
        let items = split_list(" 甲, 乙 ，丙\n丁 ");
        let joined = join_list(&items);
        assert_eq!(joined, "甲, 乙, 丙, 丁");
        assert_eq!(split_list(&joined), items);
    }

    // ------------------------------------------------------------------
    // 展示字符串
    // ------------------------------------------------------------------

    #[test]
    fn value_display_handles_scalar_and_text_like_values() {
        assert_eq!(
            value_display(&Value::Str("文本".to_owned())),
            Some("文本".to_owned())
        );
        assert_eq!(value_display(&Value::Number(3.0)), Some("3".to_owned()));
        assert_eq!(value_display(&Value::Number(2.75)), Some("2.75".to_owned()));
        assert_eq!(value_display(&Value::Bool(true)), Some("true".to_owned()));
        assert_eq!(
            value_display(&Value::Date(date(2024, 1, 5))),
            Some("2024-01-05".to_owned())
        );
        assert_eq!(
            value_display(&Value::List(vec![
                Value::Str("a".to_owned()),
                Value::Number(2.0),
            ])),
            Some("a, 2".to_owned())
        );
        assert_eq!(
            value_display(&Value::Link(LinkRef::new(
                "目标".to_owned(),
                Some("显示".to_owned())
            ))),
            Some("显示".to_owned())
        );
        assert_eq!(
            value_display(&Value::Link(LinkRef::new("目标".to_owned(), None))),
            Some("目标".to_owned())
        );
        assert_eq!(
            value_display(&Value::Url(UrlRef::new("https://example.com"))),
            Some("https://example.com".to_owned())
        );
    }

    #[test]
    fn value_display_skips_unprintable_values() {
        assert_eq!(value_display(&Value::Null), None);
        assert_eq!(value_display(&Value::Unknown), None);
        assert_eq!(value_display(&Value::Object(BTreeMap::new())), None);
    }

    // ------------------------------------------------------------------
    // 候选值聚合
    // ------------------------------------------------------------------

    #[test]
    fn note_property_candidates_dedupes_and_sorts() {
        let notes = vec![
            note_with(&[("status", Value::Str("进行中".to_owned()))]),
            note_with(&[("status", Value::Str("已完成".to_owned()))]),
            note_with(&[("status", Value::Str("进行中".to_owned()))]),
        ];
        assert_eq!(
            note_property_candidates("note.status", &notes),
            vec!["已完成".to_owned(), "进行中".to_owned()]
        );
    }

    #[test]
    fn note_property_candidates_renders_each_kind() {
        let notes = vec![
            note_with(&[("状态", Value::Str("进行中".to_owned()))]),
            note_with(&[("状态", Value::Number(3.0))]),
            note_with(&[("状态", Value::Bool(true))]),
            note_with(&[("状态", Value::Date(date(2024, 1, 5)))]),
            note_with(&[(
                "状态",
                Value::List(vec![Value::Str("a".to_owned()), Value::Str("b".to_owned())]),
            )]),
        ];
        assert_eq!(
            note_property_candidates("note.状态", &notes),
            vec![
                "2024-01-05".to_owned(),
                "3".to_owned(),
                "a, b".to_owned(),
                "true".to_owned(),
                "进行中".to_owned(),
            ]
        );
    }

    #[test]
    fn note_property_candidates_skips_missing_and_unprintable() {
        let notes = vec![
            note_with(&[("status", Value::Null)]),
            note_with(&[("status", Value::Object(BTreeMap::new()))]),
            note_with(&[("other", Value::Str("x".to_owned()))]),
            note_with(&[("status", Value::Str(String::new()))]),
            note_with(&[("status", Value::Str("ok".to_owned()))]),
        ];
        assert_eq!(
            note_property_candidates("note.status", &notes),
            vec!["ok".to_owned()]
        );
    }

    #[test]
    fn note_property_candidates_returns_empty_for_non_note_property() {
        let notes = vec![note_with(&[("status", Value::Str("a".to_owned()))])];
        for property in ["file.name", "formula.total", "status", "", "note.", "note"] {
            assert!(
                note_property_candidates(property, &notes).is_empty(),
                "非 note.* 应为空：{property:?}"
            );
        }
    }

    #[test]
    fn note_property_candidates_accepts_an_iterator() {
        let notes = [
            note_with(&[("status", Value::Str("b".to_owned()))]),
            note_with(&[("status", Value::Str("a".to_owned()))]),
        ];
        assert_eq!(
            note_property_candidates("note.status", notes.iter()),
            vec!["a".to_owned(), "b".to_owned()]
        );
    }

    #[test]
    fn note_property_candidates_trims_property_expression() {
        let notes = vec![note_with(&[("status", Value::Str("a".to_owned()))])];
        assert_eq!(
            note_property_candidates("  note.status  ", &notes),
            vec!["a".to_owned()]
        );
    }

    // ------------------------------------------------------------------
    // 统一规范化
    // ------------------------------------------------------------------

    #[test]
    fn normalize_value_canonicalizes_each_kind() {
        assert_eq!(
            normalize_value(PropertyValueKind::Text, "  保留 空白 "),
            Ok("  保留 空白 ".to_owned())
        );
        assert_eq!(
            normalize_value(PropertyValueKind::Unknown, "任意"),
            Ok("任意".to_owned())
        );
        assert_eq!(
            normalize_value(PropertyValueKind::Number, " 3.0 "),
            Ok("3".to_owned())
        );
        assert_eq!(
            normalize_value(PropertyValueKind::Date, "2024/1/5"),
            Ok("2024-01-05".to_owned())
        );
        assert_eq!(
            normalize_value(PropertyValueKind::Checkbox, "是"),
            Ok("true".to_owned())
        );
        assert_eq!(
            normalize_value(PropertyValueKind::List, "a，b\n c"),
            Ok("a, b, c".to_owned())
        );
        assert_eq!(
            normalize_value(PropertyValueKind::List, ""),
            Ok(String::new())
        );
    }

    #[test]
    fn normalize_value_reports_empty_and_invalid() {
        assert_eq!(
            normalize_value(PropertyValueKind::Number, "  "),
            Err(PropertyValueError::Empty {
                kind: PropertyValueKind::Number
            })
        );
        assert_eq!(
            normalize_value(PropertyValueKind::Date, ""),
            Err(PropertyValueError::Empty {
                kind: PropertyValueKind::Date
            })
        );
        assert_eq!(
            normalize_value(PropertyValueKind::Checkbox, ""),
            Err(PropertyValueError::Empty {
                kind: PropertyValueKind::Checkbox
            })
        );
        assert_eq!(
            normalize_value(PropertyValueKind::Number, "abc"),
            Err(PropertyValueError::InvalidNumber {
                input: "abc".to_owned()
            })
        );
        assert_eq!(
            normalize_value(PropertyValueKind::Date, "2024-02-30"),
            Err(PropertyValueError::InvalidDate {
                input: "2024-02-30".to_owned()
            })
        );
        assert_eq!(
            normalize_value(PropertyValueKind::Checkbox, "maybe"),
            Err(PropertyValueError::InvalidCheckbox {
                input: "maybe".to_owned()
            })
        );
    }

    #[test]
    fn property_value_error_display_mentions_input() {
        let message = PropertyValueError::InvalidDate {
            input: "2024-02-30".to_owned(),
        }
        .to_string();
        assert!(message.contains("2024-02-30"), "实际消息：{message}");

        let empty = PropertyValueError::Empty {
            kind: PropertyValueKind::Number,
        }
        .to_string();
        assert!(empty.contains("number"), "实际消息：{empty}");

        let checkbox = PropertyValueError::InvalidCheckbox {
            input: "maybe".to_owned(),
        }
        .to_string();
        assert!(checkbox.contains("maybe"), "实际消息：{checkbox}");
    }
}
