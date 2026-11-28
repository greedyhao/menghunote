//! Bases「summaries（汇总公式）配置 UI」的**纯状态/校验层**（无 GPUI、无 IO，可单测）。
//!
//! 本模块只回答三件事：
//!
//! 1. **编辑态**（[`SummariesDraft`]）：一组**有序**的 [`SummaryEntry`]（属性表达式 → 汇总
//!    公式），支持新增 / 删除 / 改属性 / 改公式 / 循环内置函数；
//! 2. **校验结果**（[`SummariesDraft::validate`]）：把草稿归一化成写回层需要的
//!    `BTreeMap<String, String>`（空草稿 = 清空 `summaries` 字段），失败时给出带下标 /
//!    具体值的中文错误（[`SummariesError`]）；
//! 3. **改动判定**（[`SummariesDraft::is_dirty`]）：与视图当前 `summaries` 做**语义**比较
//!    （trim 后、与顺序无关），决定「保存」按钮是否可点 / 关闭时是否提示放弃。
//!
//! # 与 `view_manage::SummariesDraft` 的分工
//!
//! [`crate::bases::view_manage`] 里的 `SummariesDraft` 是**映射**形态（`BTreeMap`），服务于
//! 视图管理弹窗的「一次性配置」；本模块是**列表**形态（`Vec<SummaryEntry>`），服务于
//! 逐行编辑的配置 UI：行有稳定顺序（用户输入顺序）、允许重复属性（校验时才报错）、
//! 允许字段暂空（输入过程中不能强制合法）。两者都产出同一份归一化映射，写回时等价。
//!
//! # 边界
//!
//! 校验只产出**意图值**（`BTreeMap<String, String>`），**不拼 YAML、不生成文本编辑区间、
//! 不读写任何外部状态**；写回由 `menghunote-bases-query` 的 `ViewDocChange::SetSummaries`
//! 负责、由宿主（`shell.rs`）接线。
//!
//! # 依赖方向
//!
//! `summaries_ui → menghunote_bases_query::BaseView + std`。不依赖 GPUI / storage /
//! 文件系统，可在无窗口环境单测；业务路径无 `unwrap`（越界 / 空输入一律静默拒绝或返回
//! 错误，不 panic）。

use std::collections::BTreeMap;
use std::fmt;

use menghunote_bases_query::BaseView;

/// 内置汇总函数名（规范大小写，同时是 [`SummariesDraft::cycle_builtin`] 的循环顺序）。
///
/// 顺序即 UI 上「点一下切下一个」的顺序：`Count → Sum → Average → Min → Max → Range`。
/// 匹配大小写不敏感，写回时一律写成这里的规范大小写。
pub const BUILTINS: [&str; 6] = ["Count", "Sum", "Average", "Min", "Max", "Range"];

/// 单个字段（属性表达式 / 汇总公式）的长度上限，按 Unicode **字符数**计（不是字节数）。
pub const MAX_SUMMARY_FIELD_CHARS: usize = 200;

/// 汇总条目数上限。
pub const MAX_SUMMARIES: usize = 50;

/// 一条汇总配置：属性表达式 + 汇总公式（或内置名）。
///
/// 字段是 `pub` 的：UI 用输入框直接改时不必每次都走方法；但**提交前必须**经
/// [`SummariesDraft::validate`] 校验（空 / 重复 / 过长都在那里报错）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SummaryEntry {
    /// 属性表达式（Bases 属性名，如 `file.size`）；编辑态允许暂空。
    pub property: String,
    /// 汇总公式或内置名（如 `Sum`）；编辑态允许暂空。
    pub expression: String,
}

impl SummaryEntry {
    /// 构造一条汇总（不做校验，编辑态允许空字段）。
    pub fn new(property: impl Into<String>, expression: impl Into<String>) -> Self {
        Self {
            property: property.into(),
            expression: expression.into(),
        }
    }
}

/// `summaries` 配置的编辑态草稿（有序、可含重复 / 暂空字段）。
///
/// 顺序即 UI 展示顺序：`from_view` 按视图 `summaries` 的 key 排序读出（`BTreeMap` 天然
/// 有序），`add` 追加到末尾。写回时转成 `BTreeMap`（[`SummariesDraft::validate`]），
/// 因此顺序信息只影响 UI 展示，不影响语义。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SummariesDraft {
    /// 编辑态的汇总条目（允许非法输入，提交前校验）。
    entries: Vec<SummaryEntry>,
}

impl SummariesDraft {
    /// 空草稿（提交即「清空 `summaries`」）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从视图当前 `summaries` 初始化草稿：按 key 排序读出为有序条目。
    ///
    /// 复制而非借用：编辑草稿不影响视图配置（只有保存才写回）。
    pub fn from_view(view: &BaseView) -> Self {
        let entries = view
            .summaries
            .iter()
            .map(|(property, expression)| SummaryEntry::new(property.clone(), expression.clone()))
            .collect();
        Self { entries }
    }

    /// 只读访问全部条目（顺序 = UI 展示顺序）。
    pub fn entries(&self) -> &[SummaryEntry] {
        &self.entries
    }

    /// 条目数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否没有任何条目（空草稿 = 清空 `summaries`）。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 追加一条汇总，公式默认为内置 [`BUILTINS`] 的第一项（`Count`）。
    ///
    /// 属性去首尾空白后为空则**不添加**并返回 `false`（避免产生一条永远非法的空条目）；
    /// 添加成功返回 `true`。暂不做重复 / 长度检查——那是 [`SummariesDraft::validate`] 的事。
    pub fn add(&mut self, property: impl Into<String>) -> bool {
        let property = property.into();
        let property = property.trim();
        if property.is_empty() {
            return false;
        }
        self.entries.push(SummaryEntry::new(property, BUILTINS[0]));
        true
    }

    /// 删除一条汇总；越界时什么都不做并返回 `false`。
    pub fn remove(&mut self, index: usize) -> bool {
        if index < self.entries.len() {
            self.entries.remove(index);
            true
        } else {
            false
        }
    }

    /// 改写某条汇总的属性表达式（去首尾空白后保存，允许暂空以便输入）；越界返回 `false`。
    pub fn set_property(&mut self, index: usize, property: impl Into<String>) -> bool {
        let property = property.into();
        match self.entries.get_mut(index) {
            Some(entry) => {
                entry.property = property.trim().to_owned();
                true
            }
            None => false,
        }
    }

    /// 改写某条汇总的公式（去首尾空白后保存，允许暂空以便输入）；越界返回 `false`。
    pub fn set_expression(&mut self, index: usize, expression: impl Into<String>) -> bool {
        let expression = expression.into();
        match self.entries.get_mut(index) {
            Some(entry) => {
                entry.expression = expression.trim().to_owned();
                true
            }
            None => false,
        }
    }

    /// 循环切换内置汇总函数：当前值命中 [`BUILTINS`]（大小写不敏感、忽略首尾空白）时切到
    /// 下一项（`Range` 回到 `Count`）；自定义公式（不在内置表里）从 `Count` 开始。
    ///
    /// 写回规范大小写；越界返回 `false`。
    pub fn cycle_builtin(&mut self, index: usize) -> bool {
        let Some(entry) = self.entries.get_mut(index) else {
            return false;
        };
        entry.expression = next_builtin(&entry.expression).to_owned();
        true
    }

    /// 校验并归一化为写回层需要的映射（属性 → 公式，键按 `BTreeMap` 排序）。
    ///
    /// 规则（与 YAML 配置语义一致）：
    ///
    /// - 属性 / 公式去首尾空白后必须非空；
    /// - 属性**区分大小写**（`File.Size` 与 `file.size` 是两条不同汇总），重复报错；
    /// - 属性名与公式各自不超过 [`MAX_SUMMARY_FIELD_CHARS`] 个字符；
    /// - 条目数不超过 [`MAX_SUMMARIES`]；
    /// - 空草稿返回空映射（= 清空字段，合法）。
    ///
    /// 错误带条目下标（从 0 开始）与具体值，便于 UI 定位到出错行。
    pub fn validate(&self) -> Result<BTreeMap<String, String>, SummariesError> {
        if self.entries.len() > MAX_SUMMARIES {
            return Err(SummariesError::TooManyEntries {
                count: self.entries.len(),
            });
        }
        let mut normalized = BTreeMap::new();
        for (index, entry) in self.entries.iter().enumerate() {
            let property = entry.property.trim();
            if property.is_empty() {
                return Err(SummariesError::EmptyProperty { index });
            }
            let expression = entry.expression.trim();
            if expression.is_empty() {
                return Err(SummariesError::EmptyExpression {
                    index,
                    property: property.to_owned(),
                });
            }
            let property_len = property.chars().count();
            if property_len > MAX_SUMMARY_FIELD_CHARS {
                return Err(SummariesError::PropertyTooLong {
                    index,
                    len: property_len,
                });
            }
            let expression_len = expression.chars().count();
            if expression_len > MAX_SUMMARY_FIELD_CHARS {
                return Err(SummariesError::ExpressionTooLong {
                    index,
                    len: expression_len,
                });
            }
            if normalized.contains_key(property) {
                return Err(SummariesError::DuplicateProperty {
                    index,
                    property: property.to_owned(),
                });
            }
            normalized.insert(property.to_owned(), expression.to_owned());
        }
        Ok(normalized)
    }

    /// 草稿与视图当前 `summaries` 是否有语义差异（两边都 trim 后比较，与顺序无关）。
    ///
    /// 非法草稿（暂空 / 重复 / 过长）一律算**有改动**：用户确实动了输入，不能当作
    /// 「未修改」把内容静默丢掉（与 `view_manage::ViewConfigDraft::is_dirty` 口径一致）。
    pub fn is_dirty(&self, view: &BaseView) -> bool {
        match self.validate() {
            Ok(summaries) => summaries != normalized_view_summaries(view),
            Err(_) => true,
        }
    }
}

/// 内置函数表里的下一项（大小写不敏感、忽略首尾空白；未命中从 `Count` 开始）。
fn next_builtin(current: &str) -> &'static str {
    let current = current.trim();
    match BUILTINS
        .iter()
        .position(|builtin| builtin.eq_ignore_ascii_case(current))
    {
        Some(position) => BUILTINS[(position + 1) % BUILTINS.len()],
        None => BUILTINS[0],
    }
}

/// 视图当前 `summaries` 的归一化快照（键值去首尾空白），用于 [`SummariesDraft::is_dirty`]。
fn normalized_view_summaries(view: &BaseView) -> BTreeMap<String, String> {
    view.summaries
        .iter()
        .map(|(property, expression)| (property.trim().to_owned(), expression.trim().to_owned()))
        .collect()
}

/// `summaries` 配置的校验错误。
///
/// 消息面向用户（中文），携带条目下标与出错的具体值，UI 可直接展示；实现
/// [`std::error::Error`]，宿主可 `?` 到 `anyhow`。（`app` crate 没有直接依赖
/// `thiserror`，这里手写 [`fmt::Display`]。）
///
/// 注意：结构体字段里的 `index` 是 **0 基**（与 `entries()` 一致，便于 UI 定位行）；
/// [`fmt::Display`] 面向用户按 **1 基**展示（「第 1 项」）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SummariesError {
    /// 属性表达式为空或纯空白（`index` 为 0 基条目下标）。
    EmptyProperty {
        /// 出错条目的下标（0 基）。
        index: usize,
    },
    /// 汇总公式为空或纯空白。
    EmptyExpression {
        /// 出错条目的下标（0 基）。
        index: usize,
        /// 该条目的属性表达式（已 trim）。
        property: String,
    },
    /// 属性重复（区分大小写）。
    DuplicateProperty {
        /// 出错条目的下标（0 基）。
        index: usize,
        /// 重复的属性表达式（已 trim）。
        property: String,
    },
    /// 属性表达式超过 [`MAX_SUMMARY_FIELD_CHARS`] 个字符。
    PropertyTooLong {
        /// 出错条目的下标（0 基）。
        index: usize,
        /// 实际字符数。
        len: usize,
    },
    /// 汇总公式超过 [`MAX_SUMMARY_FIELD_CHARS`] 个字符。
    ExpressionTooLong {
        /// 出错条目的下标（0 基）。
        index: usize,
        /// 实际字符数。
        len: usize,
    },
    /// 条目数超过 [`MAX_SUMMARIES`]。
    TooManyEntries {
        /// 实际条目数。
        count: usize,
    },
}

impl fmt::Display for SummariesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProperty { index } => {
                write!(formatter, "第 {} 项汇总的属性名不能为空", index + 1)
            }
            Self::EmptyExpression { index, property } => write!(
                formatter,
                "第 {} 项汇总（属性「{property}」）的公式不能为空",
                index + 1
            ),
            Self::DuplicateProperty { index, property } => write!(
                formatter,
                "第 {} 项汇总的属性「{property}」重复（属性名区分大小写）",
                index + 1
            ),
            Self::PropertyTooLong { index, len } => write!(
                formatter,
                "第 {} 项汇总的属性名过长：{len} 个字符（最多 {MAX_SUMMARY_FIELD_CHARS} 个）",
                index + 1
            ),
            Self::ExpressionTooLong { index, len } => write!(
                formatter,
                "第 {} 项汇总的公式过长：{len} 个字符（最多 {MAX_SUMMARY_FIELD_CHARS} 个）",
                index + 1
            ),
            Self::TooManyEntries { count } => write!(
                formatter,
                "汇总条目过多：{count} 项（最多 {MAX_SUMMARIES} 项）"
            ),
        }
    }
}

impl std::error::Error for SummariesError {}

#[cfg(test)]
mod tests {
    use super::{
        SummariesDraft, SummariesError, SummaryEntry, BUILTINS, MAX_SUMMARIES,
        MAX_SUMMARY_FIELD_CHARS,
    };
    use menghunote_bases_query::{BaseView, ByteSpan, ViewFieldSpans, ViewType};
    use std::collections::BTreeMap;

    /// 构造一个只填 `summaries` 的最小视图（其余字段用默认值；仅测试用）。
    fn view_with(summaries: &[(&str, &str)]) -> BaseView {
        BaseView {
            view_type: ViewType::Table,
            name: Some("汇总".to_owned()),
            limit: None,
            group_by: None,
            group_order: Vec::new(),
            order: vec!["file.name".to_owned()],
            sort: Vec::new(),
            summaries: summaries
                .iter()
                .map(|(property, expression)| ((*property).to_owned(), (*expression).to_owned()))
                .collect(),
            filters: None,
            span: ByteSpan::default(),
            item_span: ByteSpan::default(),
            indent: 0,
            field_spans: ViewFieldSpans::default(),
        }
    }

    /// 条目属性名列表（便于整体断言顺序）。
    fn properties(draft: &SummariesDraft) -> Vec<&str> {
        draft
            .entries()
            .iter()
            .map(|entry| entry.property.as_str())
            .collect()
    }

    /// 条目公式列表（便于整体断言顺序）。
    fn expressions(draft: &SummariesDraft) -> Vec<&str> {
        draft
            .entries()
            .iter()
            .map(|entry| entry.expression.as_str())
            .collect()
    }

    // ---- from_view / 基础访问 ----

    /// 空视图读出空草稿；空草稿校验为空映射（= 清空字段）、不算改动。
    #[test]
    fn draft_from_empty_view_is_empty_and_clean() {
        let view = view_with(&[]);
        let draft = SummariesDraft::from_view(&view);
        assert!(draft.is_empty());
        assert_eq!(draft.len(), 0);
        assert!(draft.entries().is_empty());
        assert_eq!(draft.validate(), Ok(BTreeMap::new()));
        assert!(!draft.is_dirty(&view));
    }

    /// 有值视图按 key 排序读出（与 `BTreeMap` 插入顺序无关），公式原样保留。
    #[test]
    fn draft_from_view_reads_summaries_in_key_order() {
        let view = view_with(&[
            ("note.z", "Max"),
            ("file.size", "Sum"),
            ("file.name", "Count"),
        ]);
        let draft = SummariesDraft::from_view(&view);
        assert_eq!(draft.len(), 3);
        assert_eq!(properties(&draft), ["file.name", "file.size", "note.z"]);
        assert_eq!(expressions(&draft), ["Count", "Sum", "Max"]);
        assert!(!draft.is_dirty(&view));
    }

    // ---- add / remove ----

    /// 新增默认公式是 Count；空 / 纯空白属性不添加；属性写入时 trim。
    #[test]
    fn draft_add_uses_count_and_ignores_blank_property() {
        let mut draft = SummariesDraft::new();
        assert!(draft.add("file.size"));
        assert_eq!(
            draft.entries(),
            [SummaryEntry::new("file.size", "Count")].as_slice()
        );
        // 空 / 纯空白属性不添加（避免产生永远非法的条目）。
        assert!(!draft.add(""));
        assert!(!draft.add("   "));
        assert_eq!(draft.len(), 1);
        // 前后空白在写入时归一化，与 set_property 口径一致。
        assert!(draft.add("  note.title  "));
        assert_eq!(draft.entries()[1].property, "note.title");
    }

    /// 删除会左移后续条目；越界（含极大下标）不 panic、不改变草稿。
    #[test]
    fn draft_remove_shifts_entries_and_ignores_out_of_range() {
        let mut draft = SummariesDraft::new();
        draft.add("a");
        draft.add("b");
        draft.add("c");
        assert!(draft.remove(1));
        assert_eq!(properties(&draft), ["a", "c"]);
        assert!(!draft.remove(2));
        assert!(!draft.remove(usize::MAX));
        assert_eq!(draft.len(), 2);
    }

    // ---- set_property / set_expression ----

    /// 改属性会 trim；允许暂空（校验阶段才报错）；越界不生效。
    #[test]
    fn draft_set_property_trims_and_allows_temporary_blank() {
        let mut draft = SummariesDraft::new();
        draft.add("file.size");
        assert!(draft.set_property(0, "  note.title  "));
        assert_eq!(draft.entries()[0].property, "note.title");
        // 输入过程中允许暂时清空，不能在这层拒绝。
        assert!(draft.set_property(0, "   "));
        assert_eq!(draft.entries()[0].property, "");
        assert_eq!(
            draft.validate(),
            Err(SummariesError::EmptyProperty { index: 0 })
        );
        assert!(!draft.set_property(5, "x"));
    }

    /// 改公式会 trim；允许暂空；越界不生效。
    #[test]
    fn draft_set_expression_trims_and_allows_temporary_blank() {
        let mut draft = SummariesDraft::from_view(&view_with(&[("file.size", "Sum")]));
        assert!(draft.set_expression(0, "  Average  "));
        assert_eq!(draft.entries()[0].expression, "Average");
        assert!(draft.set_expression(0, " "));
        assert_eq!(draft.entries()[0].expression, "");
        assert_eq!(
            draft.validate(),
            Err(SummariesError::EmptyExpression {
                index: 0,
                property: "file.size".to_owned(),
            })
        );
        assert!(!draft.set_expression(1, "Sum"));
    }

    // ---- cycle_builtin ----

    /// 从 Count 起循环一周后回到 Count（顺序与 BUILTINS 一致）。
    #[test]
    fn draft_cycle_builtin_walks_all_builtins_and_wraps() {
        let mut draft = SummariesDraft::from_view(&view_with(&[("file.size", "Count")]));
        let mut seen = Vec::new();
        for _ in 0..BUILTINS.len() {
            assert!(draft.cycle_builtin(0));
            seen.push(draft.entries()[0].expression.clone());
        }
        assert_eq!(
            seen,
            vec![
                "Sum".to_owned(),
                "Average".to_owned(),
                "Min".to_owned(),
                "Max".to_owned(),
                "Range".to_owned(),
                "Count".to_owned(),
            ]
        );
    }

    /// 自定义公式（不在内置表里）从 Count 开始。
    #[test]
    fn draft_cycle_builtin_custom_formula_restarts_at_count() {
        let mut draft =
            SummariesDraft::from_view(&view_with(&[("file.size", "median(file.size)")]));
        assert!(draft.cycle_builtin(0));
        assert_eq!(draft.entries()[0].expression, "Count");
    }

    /// 匹配大小写不敏感、忽略首尾空白，写回规范大小写。
    #[test]
    fn draft_cycle_builtin_is_case_insensitive_and_writes_canonical_case() {
        let mut draft =
            SummariesDraft::from_view(&view_with(&[("a", "sum"), ("b", "SUM"), ("c", " count ")]));
        assert!(draft.cycle_builtin(0));
        assert!(draft.cycle_builtin(1));
        assert!(draft.cycle_builtin(2));
        assert_eq!(expressions(&draft), ["Average", "Average", "Sum"]);
    }

    /// 越界循环是空操作（不 panic、不改任何条目）。
    #[test]
    fn draft_cycle_builtin_out_of_range_is_noop() {
        let mut draft = SummariesDraft::new();
        assert!(!draft.cycle_builtin(0));
        draft.add("file.size");
        assert!(!draft.cycle_builtin(3));
        assert_eq!(draft.entries()[0].expression, "Count");
    }

    // ---- validate ----

    /// 空草稿 = 清空 summaries（合法，返回空映射）。
    #[test]
    fn draft_validate_empty_entries_means_clear() {
        assert_eq!(SummariesDraft::new().validate(), Ok(BTreeMap::new()));
    }

    /// 校验返回归一化映射：键值 trim、键有序；视图侧带空白也能归一化。
    #[test]
    fn draft_validate_trims_keys_and_values() {
        let view = view_with(&[(" file.size ", " Sum "), ("note.title", "Count")]);
        let draft = SummariesDraft::from_view(&view);
        assert_eq!(
            draft.validate(),
            Ok(BTreeMap::from([
                ("file.size".to_owned(), "Sum".to_owned()),
                ("note.title".to_owned(), "Count".to_owned()),
            ]))
        );
        // trim 后语义相同 → 未编辑不算改动。
        assert!(!draft.is_dirty(&view));
    }

    /// 空属性报错并带 0 基下标；展示消息按 1 基计。
    #[test]
    fn draft_validate_reports_empty_property_with_index() {
        let mut draft = SummariesDraft::new();
        draft.add("file.size");
        draft.set_property(0, "");
        assert_eq!(
            draft.validate(),
            Err(SummariesError::EmptyProperty { index: 0 })
        );
        assert!(SummariesError::EmptyProperty { index: 0 }
            .to_string()
            .contains("第 1 项"));
    }

    /// 空公式报错，消息里带属性名。
    #[test]
    fn draft_validate_reports_empty_expression_with_property() {
        let mut draft = SummariesDraft::from_view(&view_with(&[("file.size", "Sum")]));
        draft.set_expression(0, "  ");
        assert_eq!(
            draft.validate(),
            Err(SummariesError::EmptyExpression {
                index: 0,
                property: "file.size".to_owned(),
            })
        );
    }

    /// 重复属性报错（trim 后比较）；大小写不同视为不同属性。
    #[test]
    fn draft_validate_rejects_duplicate_property_case_sensitively() {
        let mut draft = SummariesDraft::new();
        draft.add("file.size");
        draft.add("file.size");
        assert_eq!(
            draft.validate(),
            Err(SummariesError::DuplicateProperty {
                index: 1,
                property: "file.size".to_owned(),
            })
        );
        // 大小写不同是两条不同汇总（与 YAML / Bases 属性名语义一致）。
        let mut draft = SummariesDraft::new();
        draft.add("File.Size");
        draft.add("file.size");
        assert_eq!(draft.validate().map(|map| map.len()), Ok(2));
    }

    /// 字段过长报错：按字符数（不是字节数），边界值 200 合法。
    #[test]
    fn draft_validate_rejects_too_long_fields() {
        let mut draft = SummariesDraft::new();
        draft.add("a".repeat(MAX_SUMMARY_FIELD_CHARS + 1));
        assert_eq!(
            draft.validate(),
            Err(SummariesError::PropertyTooLong {
                index: 0,
                len: MAX_SUMMARY_FIELD_CHARS + 1,
            })
        );
        assert!(SummariesError::PropertyTooLong {
            index: 0,
            len: MAX_SUMMARY_FIELD_CHARS + 1,
        }
        .to_string()
        .contains("过长"));

        let mut draft = SummariesDraft::new();
        draft.add("file.size");
        draft.set_expression(0, "x".repeat(MAX_SUMMARY_FIELD_CHARS + 1));
        assert_eq!(
            draft.validate(),
            Err(SummariesError::ExpressionTooLong {
                index: 0,
                len: MAX_SUMMARY_FIELD_CHARS + 1,
            })
        );

        // 边界：恰 200 个**字符**（多字节）合法。
        let mut draft = SummariesDraft::new();
        draft.add("文".repeat(MAX_SUMMARY_FIELD_CHARS));
        assert!(draft.validate().is_ok());
    }

    /// 条目过多报错：50 条合法，51 条报错。
    #[test]
    fn draft_validate_rejects_too_many_entries() {
        let mut draft = SummariesDraft::new();
        for index in 0..MAX_SUMMARIES {
            draft.add(format!("prop.{index}"));
        }
        assert!(draft.validate().is_ok());
        draft.add("prop.extra");
        assert_eq!(
            draft.validate(),
            Err(SummariesError::TooManyEntries {
                count: MAX_SUMMARIES + 1,
            })
        );
    }

    // ---- is_dirty ----

    /// 未编辑的草稿（含空视图）不是 dirty。
    #[test]
    fn draft_is_dirty_false_for_unchanged_view() {
        let view = view_with(&[("file.size", "Sum"), ("note.title", "Count")]);
        let draft = SummariesDraft::from_view(&view);
        assert!(!draft.is_dirty(&view));

        let empty = view_with(&[]);
        assert!(!SummariesDraft::from_view(&empty).is_dirty(&empty));
    }

    /// 改公式 / 加条目算改动；改回原值恢复干净。
    #[test]
    fn draft_is_dirty_detects_value_change_and_revert() {
        let view = view_with(&[("file.size", "Sum")]);
        let mut draft = SummariesDraft::from_view(&view);
        assert!(draft.set_expression(0, "Average"));
        assert!(draft.is_dirty(&view));
        assert!(draft.set_expression(0, "Sum"));
        assert!(!draft.is_dirty(&view));

        assert!(draft.add("note.title"));
        assert!(draft.is_dirty(&view));
    }

    /// 清空已有汇总判为有改动（空草稿 ≠ 视图当前的若干条）。
    #[test]
    fn draft_is_dirty_detects_clearing_all_summaries() {
        let view = view_with(&[("file.size", "Sum"), ("note.title", "Count")]);
        let mut draft = SummariesDraft::from_view(&view);
        while draft.remove(0) {}
        assert!(draft.is_empty());
        assert!(draft.is_dirty(&view));
    }

    /// 顺序无关、空白无关：语义相同即不算改动。
    #[test]
    fn draft_is_dirty_is_order_and_whitespace_independent() {
        let view = view_with(&[("file.size", "Sum"), ("note.title", "Count")]);
        // 手工按相反顺序构造：内容一致 → 不算改动。
        let mut draft = SummariesDraft::new();
        draft.add("note.title");
        draft.set_expression(0, " Count ");
        draft.add("file.size");
        draft.set_expression(1, "Sum");
        assert!(!draft.is_dirty(&view));

        // 视图侧字段带空白（手工编辑 `.base` 的情况）也按 trim 后比较。
        let padded = view_with(&[(" file.size ", " Sum ")]);
        assert!(!SummariesDraft::from_view(&padded).is_dirty(&padded));
    }

    /// 非法草稿（暂空）算有改动，不能被当成「未修改」静默丢弃。
    #[test]
    fn draft_is_dirty_true_when_invalid() {
        let view = view_with(&[("file.size", "Sum")]);
        let mut draft = SummariesDraft::from_view(&view);
        assert!(draft.set_expression(0, "   "));
        assert!(draft.is_dirty(&view));
    }

    // ---- 顺序与错误展示 ----

    /// 手工添加的条目保持插入顺序（UI 展示顺序；from_view 才是按 key 排序）。
    #[test]
    fn draft_entries_keep_insertion_order() {
        let mut draft = SummariesDraft::new();
        draft.add("z.prop");
        draft.add("a.prop");
        draft.add("m.prop");
        assert_eq!(properties(&draft), ["z.prop", "a.prop", "m.prop"]);
    }

    /// 错误消息是中文、带具体值，且实现 std::error::Error。
    #[test]
    fn summary_errors_read_chinese_and_implement_error() {
        let cases = [
            SummariesError::EmptyProperty { index: 0 },
            SummariesError::EmptyExpression {
                index: 1,
                property: "file.size".to_owned(),
            },
            SummariesError::DuplicateProperty {
                index: 2,
                property: "file.size".to_owned(),
            },
            SummariesError::PropertyTooLong { index: 0, len: 201 },
            SummariesError::ExpressionTooLong { index: 3, len: 201 },
            SummariesError::TooManyEntries { count: 51 },
        ];
        for error in &cases {
            let message = error.to_string();
            assert!(
                message
                    .chars()
                    .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
                "错误消息应为中文：{message}"
            );
            // 实现 std::error::Error（宿主可 ? 到 anyhow）。
            let as_std: &dyn std::error::Error = error;
            assert!(!as_std.to_string().is_empty());
        }
        // 重复错误带出错值。
        assert!(SummariesError::DuplicateProperty {
            index: 2,
            property: "file.size".to_owned(),
        }
        .to_string()
        .contains("file.size"));
    }
}
