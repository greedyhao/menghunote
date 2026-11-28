//! filters 求值层（ADR 0027 §3.5 / §6.3-C，M3）。
//!
//! 职责：把 [`crate::config`] 解析出的 [`FilterNode`] 语法树求值成「这一行是否命中」的布尔值。
//! 本模块**只做布尔组合与错误收敛**，表达式语义（`file.hasTag()` / `note.x` 等）全部委托
//! `menghunote-bases-core` 的 `eval_cell`，因此不重复实现任何求值规则。
//!
//! # ADR 依据
//!
//! - **§3.5**：`filters` 允许「单条 string」或「递归 filter object（`and` / `or` / `not`，
//!   值为异构列表）」两形态；全局 `filters` 与 view `filters` 以 **AND 拼接**
//!   （官方原文 "will be concatenated with an `AND`"）；`not` 的语义是
//!   "None of the following are true"。
//! - **§6.3-C**：`and` / `or` / `not` 并存时**按 `and` → `or` → `not` 顺序取第一个**，
//!   其余键忽略并给警告。该宽松处理与警告**已在 config 层完成**（[`crate::config`] 的
//!   `U-08`），求值层看到的树已被 config 收窄成单个 variant，**不再做并存裁决**。
//!
//! # 短路语义
//!
//! 组合节点按「结果一旦确定就停止」求值，后续语句**不会被求值**（既不产生错误，
//! 也不消耗 `random()` 等有状态副作用）：
//!
//! | 节点 | 为真的条件 | 短路时机 |
//! | --- | --- | --- |
//! | `and` | 全部子条件为真 | 遇到第一个 `false` 立即返回 `false` |
//! | `or` | 任一子条件为真 | 遇到第一个 `true` 立即返回 `true` |
//! | `not` | 全部子条件为假 | 遇到第一个 `true` 立即返回 `false` |
//!
//! [`evaluate_combined`] 的全局 / 视图 AND 同样短路：全局为 `false` 时**不求值视图**。
//!
//! # 空列表语义
//!
//! 官方未载明空列表，本应用按「全称 / 存在量词的空真值」定义（与 `Iterator::all` /
//! `Iterator::any` 一致）：`and: []` = `true`、`or: []` = `false`、`not: []` = `true`。
//! 三者都不是错误态 —— 空 `and` 等价于「无筛选」，空 `or` 等价于「恒不命中」。
//!
//! # 错误传播
//!
//! 单条语句求值失败（语法错误 / 未知标识符 / 类型错误 / 资源超限等）由
//! [`EvalCellFilter`] 从 `Value::Error` 转成 [`FilterEvalError`]（带该语句的源码
//! [`ByteSpan`]），**立即向上传播**：不把错误当 `false` 静默吞掉，也不继续求值后续语句。
//! 调用方据此进「源码视图 + 错误提示」（§3.9），而不是渲染出错误的行集合。
//!
//! # 与 config 层的分工（U-07 / U-08）
//!
//! - **U-07（顶层裸列表）**：config 层已是**错误态**（`ConfigError`，`code = Some("U-07")`），
//!   根本不会产出 [`FilterNode`]，因此求值层没有对应分支；
//! - **U-08（`and` / `or` / `not` 并存）**：config 层按 §6.3-C **取 `and` → `or` → `not`
//!   第一个**并产生 `ConfigWarning`（`code = "U-08"`）；求值层只求 config 收窄后的那一支，
//!   **不会**把并存键合并成 `and`（合并是超出文档的假设）。
//!
//! 递归深度由 config 层的 `MAX_YAML_DEPTH`（64）兜底，本模块不再重复预算检查。

use menghunote_bases_core::context::EvalContext;
use menghunote_bases_core::eval_cell;
use menghunote_bases_core::value::Value;
use menghunote_bases_core::value_ops::is_truthy;
use thiserror::Error;

use crate::config::{ByteSpan, FilterNode};

/// 单条 filter 语句的求值错误（带源码区间，UI 据此进源码视图 + 定位提示）。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct FilterEvalError {
    /// 错误说明（来自 `menghunote-bases-core` 的 `EvalError` 文本）。
    pub message: String,
    /// 出错语句在 `.base` 正文中的字节区间。
    pub span: ByteSpan,
}

/// filter 语句求值器：把一条语句源码求成布尔。
///
/// 实现方只负责「语句 → 布尔」的语义；`and` / `or` / `not` 的组合与短路由
/// [`evaluate`] / [`evaluate_combined`] 统一处理，实现方看不到语法树。
pub trait FilterEval {
    /// 求值单条语句；`span` 是该语句的源码区间，出错时原样带进 [`FilterEvalError`]。
    ///
    /// # Errors
    /// 语句语法错误、未知标识符、类型错误、资源超限等。
    fn eval_stmt(&mut self, source: &str, span: ByteSpan) -> Result<bool, FilterEvalError>;
}

/// 求值一棵 filter 语法树（§3.5）。
///
/// 组合语义见模块文档：`and` 全真、`or` 任一真、`not` 全假；空列表取空真值。
///
/// # Errors
/// 任一**被求值**的语句失败时立即返回该语句的 [`FilterEvalError`]；
/// 短路路径上的语句不会被求值，因此也不会产生错误。
pub fn evaluate(node: &FilterNode, eval: &mut dyn FilterEval) -> Result<bool, FilterEvalError> {
    match node {
        FilterNode::Stmt { source, span } => eval.eval_stmt(source, *span),
        FilterNode::And { items, .. } => {
            for item in items {
                if !evaluate(item, eval)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        FilterNode::Or { items, .. } => {
            for item in items {
                if evaluate(item, eval)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        FilterNode::Not { items, .. } => {
            for item in items {
                if evaluate(item, eval)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
    }
}

/// 全局 `filters` 与视图 `filters` 的 AND 拼接（§3.5 "concatenated with an `AND`"）。
///
/// `None` 视为 `true`（该层没有筛选）；全局为 `false` 时**短路不求值视图**。
///
/// # Errors
/// 同 [`evaluate`]：任一被求值的语句失败即向上传播。
pub fn evaluate_combined(
    global: Option<&FilterNode>,
    view: Option<&FilterNode>,
    eval: &mut dyn FilterEval,
) -> Result<bool, FilterEvalError> {
    if let Some(global) = global {
        if !evaluate(global, eval)? {
            return Ok(false);
        }
    }
    match view {
        Some(view) => evaluate(view, eval),
        None => Ok(true),
    }
}

/// 基于 `menghunote-bases-core` 单格求值器的 [`FilterEval`] 实现。
///
/// 一条 filter 语句 = 一个表达式；`eval_cell` 把一切错误收敛成 `Value::Error`，
/// 这里再转成 [`FilterEvalError`]（错误不静默当 `false`），其余值走
/// [`is_truthy`]（与表达式引擎的真值口径一致，不另立一套）。
pub struct EvalCellFilter<'a, 'b> {
    /// 本行求值上下文（`note` / `file` / `this` / `formula` 绑定由调用方注入）。
    ctx: &'b mut EvalContext<'a>,
}

impl<'a, 'b> EvalCellFilter<'a, 'b> {
    /// 借用求值上下文；同一上下文可连续求值多条语句（`random()` 等状态连续推进）。
    #[must_use]
    pub fn new(ctx: &'b mut EvalContext<'a>) -> Self {
        Self { ctx }
    }
}

impl FilterEval for EvalCellFilter<'_, '_> {
    fn eval_stmt(&mut self, source: &str, span: ByteSpan) -> Result<bool, FilterEvalError> {
        match eval_cell(source, self.ctx) {
            Value::Error(error) => Err(FilterEvalError {
                message: error.to_string(),
                span,
            }),
            value => Ok(is_truthy(&value)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use menghunote_bases_core::context::{FixedClock, NoteLookup, NoteView, ThisRef};
    use menghunote_bases_core::value::Value;

    use super::{evaluate, evaluate_combined, EvalCellFilter, FilterEval, FilterEvalError};
    use crate::bindings::row_bindings;
    use crate::config::{parse_base_config, ByteSpan, FilterNode};
    use crate::context_assembly::{assemble, fresh_rng, Assembly};

    /// 固定时钟（测试不依赖系统时间）。
    const CLOCK: &str = "2026-11-23T08:00:00+08:00";
    /// 固定日期（同上）。
    const TODAY: &str = "2026-11-23";

    /// 用 `HashMap<语句, 真值>` 驱动的测试求值器；未登记的语句返回错误。
    ///
    /// `calls` 记录**实际被求值**的语句顺序，用于断言短路（后续语句不求值）。
    struct MapFilter {
        /// 语句 → 真值。
        values: HashMap<String, bool>,
        /// 被求值的语句（按顺序）。
        calls: Vec<String>,
    }

    impl MapFilter {
        /// 用 `(语句, 真值)` 列表构造。
        fn new(pairs: &[(&str, bool)]) -> Self {
            Self {
                values: pairs
                    .iter()
                    .map(|(source, value)| ((*source).to_owned(), *value))
                    .collect(),
                calls: Vec::new(),
            }
        }
    }

    impl FilterEval for MapFilter {
        fn eval_stmt(&mut self, source: &str, span: ByteSpan) -> Result<bool, FilterEvalError> {
            self.calls.push(source.to_owned());
            self.values
                .get(source)
                .copied()
                .ok_or_else(|| FilterEvalError {
                    message: format!("未登记的语句：{source}"),
                    span,
                })
        }
    }

    /// 构造单条语句节点（span 覆盖整段源码）。
    fn stmt(source: &str) -> FilterNode {
        FilterNode::Stmt {
            source: source.to_owned(),
            span: ByteSpan::new(0, source.len()),
        }
    }

    /// 构造 `and` 节点（合成节点 span 用默认值）。
    fn and(items: Vec<FilterNode>) -> FilterNode {
        FilterNode::And {
            items,
            span: ByteSpan::default(),
        }
    }

    /// 构造 `or` 节点。
    fn or(items: Vec<FilterNode>) -> FilterNode {
        FilterNode::Or {
            items,
            span: ByteSpan::default(),
        }
    }

    /// 构造 `not` 节点。
    fn not(items: Vec<FilterNode>) -> FilterNode {
        FilterNode::Not {
            items,
            span: ByteSpan::default(),
        }
    }

    /// 读取 `spec/fixtures/filters/` 下的夹具。
    fn fixture(name: &str) -> String {
        let path = format!(
            "{}/../../spec/fixtures/filters/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("读取 {path} 失败：{error}"))
    }

    // ==================== 真值表 / 空列表 / 短路 ====================

    #[test]
    fn and_is_true_only_when_all_true() {
        for (left, right, expected) in [
            (true, true, true),
            (true, false, false),
            (false, true, false),
            (false, false, false),
        ] {
            let mut filter = MapFilter::new(&[("a", left), ("b", right)]);
            let node = and(vec![stmt("a"), stmt("b")]);
            assert_eq!(
                evaluate(&node, &mut filter).expect("and 求值"),
                expected,
                "and({left}, {right})"
            );
        }
    }

    #[test]
    fn or_is_true_when_any_true() {
        for (left, right, expected) in [
            (true, true, true),
            (true, false, true),
            (false, true, true),
            (false, false, false),
        ] {
            let mut filter = MapFilter::new(&[("a", left), ("b", right)]);
            let node = or(vec![stmt("a"), stmt("b")]);
            assert_eq!(
                evaluate(&node, &mut filter).expect("or 求值"),
                expected,
                "or({left}, {right})"
            );
        }
    }

    #[test]
    fn not_is_true_only_when_all_false() {
        for (left, right, expected) in [
            (true, true, false),
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let mut filter = MapFilter::new(&[("a", left), ("b", right)]);
            let node = not(vec![stmt("a"), stmt("b")]);
            assert_eq!(
                evaluate(&node, &mut filter).expect("not 求值"),
                expected,
                "not({left}, {right})"
            );
        }
    }

    #[test]
    fn empty_lists_follow_vacuous_truth() {
        let mut filter = MapFilter::new(&[]);
        assert!(
            evaluate(&and(Vec::new()), &mut filter).expect("空 and"),
            "and: [] = true（无筛选）"
        );
        assert!(
            !evaluate(&or(Vec::new()), &mut filter).expect("空 or"),
            "or: [] = false（恒不命中）"
        );
        assert!(
            evaluate(&not(Vec::new()), &mut filter).expect("空 not"),
            "not: [] = true"
        );
        assert!(
            filter.calls.is_empty(),
            "空列表不产生任何语句求值，实际 {:?}",
            filter.calls
        );
    }

    #[test]
    fn nested_nodes_combine_recursively() {
        // and( or(a=false, b=true), not(c=false) ) → true
        let mut filter = MapFilter::new(&[("a", false), ("b", true), ("c", false)]);
        let node = and(vec![or(vec![stmt("a"), stmt("b")]), not(vec![stmt("c")])]);
        assert!(evaluate(&node, &mut filter).expect("嵌套求值"));
        assert_eq!(filter.calls, ["a", "b", "c"]);
    }

    #[test]
    fn and_short_circuits_on_first_false() {
        let mut filter = MapFilter::new(&[("a", true), ("b", false), ("c", true)]);
        let node = and(vec![stmt("a"), stmt("b"), stmt("c")]);
        assert!(!evaluate(&node, &mut filter).expect("and 求值"));
        assert_eq!(filter.calls, ["a", "b"], "遇到 false 后不再求值后续语句");
    }

    #[test]
    fn or_short_circuits_on_first_true() {
        let mut filter = MapFilter::new(&[("a", false), ("b", true), ("c", false)]);
        let node = or(vec![stmt("a"), stmt("b"), stmt("c")]);
        assert!(evaluate(&node, &mut filter).expect("or 求值"));
        assert_eq!(filter.calls, ["a", "b"], "遇到 true 后不再求值后续语句");
    }

    #[test]
    fn not_short_circuits_on_first_true() {
        let mut filter = MapFilter::new(&[("a", false), ("b", true), ("c", false)]);
        let node = not(vec![stmt("a"), stmt("b"), stmt("c")]);
        assert!(!evaluate(&node, &mut filter).expect("not 求值"));
        assert_eq!(filter.calls, ["a", "b"], "遇到 true 后不再求值后续语句");
    }

    // ==================== 错误传播 ====================

    #[test]
    fn statement_error_propagates_with_span() {
        let node = and(vec![
            stmt("a"),
            FilterNode::Stmt {
                source: "boom".to_owned(),
                span: ByteSpan::new(10, 14),
            },
            stmt("c"),
        ]);
        let mut filter = MapFilter::new(&[("a", true), ("c", true)]);
        let error = evaluate(&node, &mut filter).expect_err("未登记语句必须报错");
        assert_eq!(error.span, ByteSpan::new(10, 14), "错误必须带语句源码区间");
        assert!(
            error.message.contains("boom"),
            "错误文案应含语句原文：{}",
            error.message
        );
        assert_eq!(
            filter.calls,
            ["a", "boom"],
            "错误向上传播后不再求值后续语句"
        );
    }

    #[test]
    fn statement_error_is_not_swallowed_by_combinators() {
        // or：第一个子条件为 false 时必须继续求值并撞上错误（不能把错误当 false）
        let mut filter = MapFilter::new(&[("a", false)]);
        let error = evaluate(&or(vec![stmt("a"), stmt("missing")]), &mut filter)
            .expect_err("or 必须传播错误");
        assert_eq!(filter.calls, ["a", "missing"]);
        assert_eq!(error.span, ByteSpan::new(0, "missing".len()));

        // and：第一个子条件为 true 时必须继续求值并撞上错误
        let mut filter = MapFilter::new(&[("a", true)]);
        let error = evaluate(&and(vec![stmt("a"), stmt("missing")]), &mut filter)
            .expect_err("and 必须传播错误");
        assert_eq!(filter.calls, ["a", "missing"]);
        assert!(error.message.contains("missing"));

        // not：第一个子条件为 false 时必须继续求值并撞上错误
        let mut filter = MapFilter::new(&[("a", false)]);
        let error = evaluate(&not(vec![stmt("a"), stmt("missing")]), &mut filter)
            .expect_err("not 必须传播错误");
        assert_eq!(filter.calls, ["a", "missing"]);
        assert!(error.message.contains("missing"));
    }

    #[test]
    fn filter_eval_error_implements_display_and_error() {
        let error = FilterEvalError {
            message: "boom".to_owned(),
            span: ByteSpan::new(1, 2),
        };
        assert_eq!(error.to_string(), "boom");
        let as_error: &dyn std::error::Error = &error;
        assert_eq!(as_error.to_string(), "boom");
    }

    // ==================== 全局 + 视图 AND ====================

    #[test]
    fn combined_treats_none_as_true() {
        let mut filter = MapFilter::new(&[]);
        assert!(
            evaluate_combined(None, None, &mut filter).expect("两层都缺省"),
            "None 视为 true"
        );
        assert!(filter.calls.is_empty(), "缺省层不产生求值");

        let mut filter = MapFilter::new(&[("g", true)]);
        assert!(evaluate_combined(Some(&stmt("g")), None, &mut filter).expect("仅全局"));
        assert_eq!(filter.calls, ["g"]);

        let mut filter = MapFilter::new(&[("v", false)]);
        assert!(!evaluate_combined(None, Some(&stmt("v")), &mut filter).expect("仅视图"));
        assert_eq!(filter.calls, ["v"]);
    }

    #[test]
    fn combined_is_and_and_short_circuits_on_global_false() {
        let global = and(vec![stmt("g")]);
        let view = and(vec![stmt("v")]);

        let mut filter = MapFilter::new(&[("g", false), ("v", true)]);
        assert!(!evaluate_combined(Some(&global), Some(&view), &mut filter).expect("全局假"));
        assert_eq!(filter.calls, ["g"], "全局为 false 时不求值视图 filters");

        let mut filter = MapFilter::new(&[("g", true), ("v", false)]);
        assert!(!evaluate_combined(Some(&global), Some(&view), &mut filter).expect("视图假"));
        assert_eq!(filter.calls, ["g", "v"]);

        let mut filter = MapFilter::new(&[("g", true), ("v", true)]);
        assert!(evaluate_combined(Some(&global), Some(&view), &mut filter).expect("都为真"));
    }

    #[test]
    fn combined_propagates_global_error_without_evaluating_view() {
        let mut filter = MapFilter::new(&[]);
        let error = evaluate_combined(Some(&stmt("missing")), Some(&stmt("v")), &mut filter)
            .expect_err("全局错误必须传播");
        assert_eq!(filter.calls, ["missing"], "全局出错后不求值视图");
        assert!(error.message.contains("missing"));
    }

    // ==================== 夹具（spec/fixtures/filters） ====================

    #[test]
    fn and_fixture_requires_every_statement() {
        let parsed = parse_base_config(&fixture("and.yaml")).expect("and.yaml 应可解析");
        let node = parsed.config.filters.expect("全局 filters");
        assert!(matches!(node, FilterNode::And { .. }), "and.yaml 应为 And");

        let mut filter =
            MapFilter::new(&[("file.hasTag(\"book\")", true), ("note.price > 2.1", true)]);
        assert!(evaluate(&node, &mut filter).expect("全真"));
        assert_eq!(filter.calls.len(), 2);

        let mut filter =
            MapFilter::new(&[("file.hasTag(\"book\")", true), ("note.price > 2.1", false)]);
        assert!(!evaluate(&node, &mut filter).expect("有一假"));
    }

    #[test]
    fn or_fixture_requires_any_statement() {
        let parsed = parse_base_config(&fixture("or.yaml")).expect("or.yaml 应可解析");
        let node = parsed.config.filters.expect("全局 filters");
        assert!(matches!(node, FilterNode::Or { .. }), "or.yaml 应为 Or");

        let mut filter = MapFilter::new(&[
            ("file.hasTag(\"tag\")", false),
            ("file.inFolder(\"Required Reading\")", false),
        ]);
        assert!(!evaluate(&node, &mut filter).expect("全假"));

        let mut filter = MapFilter::new(&[
            ("file.hasTag(\"tag\")", true),
            ("file.inFolder(\"Required Reading\")", false),
        ]);
        assert!(evaluate(&node, &mut filter).expect("有一真"));
        assert_eq!(filter.calls, ["file.hasTag(\"tag\")"], "or 命中后短路");
    }

    #[test]
    fn not_fixture_requires_every_statement_false() {
        let parsed = parse_base_config(&fixture("not.yaml")).expect("not.yaml 应可解析");
        let node = parsed.config.filters.expect("全局 filters");
        assert!(matches!(node, FilterNode::Not { .. }), "not.yaml 应为 Not");

        let mut filter = MapFilter::new(&[
            ("file.hasTag(\"book\")", false),
            ("file.inFolder(\"Required Reading\")", false),
        ]);
        assert!(
            evaluate(&node, &mut filter).expect("全假 → not 为真"),
            "not 要求全部子条件为假"
        );

        let mut filter = MapFilter::new(&[
            ("file.hasTag(\"book\")", false),
            ("file.inFolder(\"Required Reading\")", true),
        ]);
        assert!(!evaluate(&node, &mut filter).expect("有一真 → not 为假"));
        assert_eq!(filter.calls.len(), 2);
    }

    #[test]
    fn single_string_fixture_is_one_statement() {
        let parsed =
            parse_base_config(&fixture("single-string.yaml")).expect("single-string.yaml 应可解析");
        let node = parsed.config.filters.expect("全局 filters");
        assert!(
            matches!(node, FilterNode::Stmt { .. }),
            "单 string 形态应是 Stmt"
        );

        let mut filter = MapFilter::new(&[("file.hasTag(\"a\")", true)]);
        assert!(evaluate(&node, &mut filter).expect("真"));
        let mut filter = MapFilter::new(&[("file.hasTag(\"a\")", false)]);
        assert!(!evaluate(&node, &mut filter).expect("假"));
    }

    #[test]
    fn global_plus_view_fixture_combines_with_and() {
        let parsed = parse_base_config(&fixture("global-plus-view.yaml"))
            .expect("global-plus-view 应可解析");
        let global = parsed.config.filters.expect("全局 filters");
        let view = parsed.config.views[0]
            .filters
            .as_ref()
            .expect("视图 filters");

        // 全局真 + 视图 and 真 + 视图 or 命中第一个 → 命中
        let mut filter = MapFilter::new(&[
            ("file.hasTag(\"book\")", true),
            ("status != \"done\"", true),
            ("formula.ppu > 5", true),
            ("price > 2.1", true),
        ]);
        assert!(
            evaluate_combined(Some(&global), Some(view), &mut filter).expect("命中"),
            "全局与视图 filters 必须 AND 拼接"
        );
        assert_eq!(
            filter.calls,
            [
                "file.hasTag(\"book\")",
                "status != \"done\"",
                "formula.ppu > 5"
            ],
            "视图 or 命中后不再求值第二个子条件"
        );

        // 全局假 → 视图不求值
        let mut filter = MapFilter::new(&[("file.hasTag(\"book\")", false)]);
        assert!(!evaluate_combined(Some(&global), Some(view), &mut filter).expect("全局假"));
        assert_eq!(filter.calls, ["file.hasTag(\"book\")"]);

        // 视图 and 的第二个子条件（or）全假 → 整体假
        let mut filter = MapFilter::new(&[
            ("file.hasTag(\"book\")", true),
            ("status != \"done\"", true),
            ("formula.ppu > 5", false),
            ("price > 2.1", false),
        ]);
        assert!(!evaluate_combined(Some(&global), Some(view), &mut filter).expect("视图假"));
        assert_eq!(filter.calls.len(), 4, "or 的两个子条件都要被求值");
    }

    #[test]
    fn coexist_fixture_takes_and_branch_only() {
        let parsed = parse_base_config(&fixture("coexist.yaml")).expect("coexist.yaml 应可解析");
        // U-08 的并存警告在 config 层产生（求值层不重复裁决）
        assert_eq!(parsed.warnings.len(), 1, "并存必须产生一条警告");
        assert_eq!(parsed.warnings[0].code, "U-08");

        let node = parsed.config.filters.expect("全局 filters");
        let FilterNode::And { items, .. } = &node else {
            panic!("并存时按 and → or → not 取第一个，应为 And：{node:?}");
        };
        assert_eq!(items.len(), 1, "只保留 and 分支");

        let mut filter = MapFilter::new(&[("file.hasTag(\"book\")", true)]);
        assert!(evaluate(&node, &mut filter).expect("and 分支"));
        assert_eq!(
            filter.calls,
            ["file.hasTag(\"book\")"],
            "or / not 分支被 config 忽略，求值层不应求值"
        );
    }

    // ==================== EvalCellFilter 集成（真实表达式引擎） ====================

    /// 构造测试行：frontmatter `x: "y"`，标签 `a` / `a/b`。
    fn row_note() -> NoteView {
        let mut row = NoteView::new("row-1", "Row", "notes/row");
        row.properties
            .insert("x".to_owned(), Value::Str("y".to_owned()));
        row.tags = vec!["a".to_owned(), "a/b".to_owned()];
        row
    }

    /// 最小 `NoteLookup`（只读内存夹具，不碰 storage）。
    struct TestNotes(Vec<NoteView>);

    impl NoteLookup for TestNotes {
        fn note_by_id(&self, note_id: &str) -> Option<NoteView> {
            self.0.iter().find(|note| note.note_id == note_id).cloned()
        }

        fn note_by_path(&self, path: &str) -> Option<NoteView> {
            self.0.iter().find(|note| note.path == path).cloned()
        }

        fn resolve_link(&self, target: &str) -> Option<String> {
            self.0
                .iter()
                .find(|note| note.path == target)
                .map(|note| note.note_id.clone())
        }
    }

    /// 装配一行上下文（FixedClock + FixedRng + row_bindings），返回可求值的上下文。
    fn row_context<'a>(
        row: &NoteView,
        clock: &'a FixedClock,
        rng: &'a mut dyn menghunote_bases_core::context::Rng,
        notes: &'a dyn NoteLookup,
    ) -> menghunote_bases_core::context::EvalContext<'a> {
        let bindings = row_bindings(row, None, &BTreeMap::new());
        assemble(Assembly {
            this: ThisRef::MainView,
            clock,
            rng,
            notes: Some(notes),
            bindings,
        })
    }

    /// 用真实 `eval_cell` 求值一条语句。
    fn eval_stmt_with_cell(
        source: &str,
        row: &NoteView,
        notes: &dyn NoteLookup,
    ) -> Result<bool, FilterEvalError> {
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = fresh_rng(42);
        let mut ctx = row_context(row, &clock, &mut rng, notes);
        let mut filter = EvalCellFilter::new(&mut ctx);
        evaluate(&stmt(source), &mut filter)
    }

    #[test]
    fn eval_cell_filter_reads_note_and_file_bindings() {
        let row = row_note();
        let notes = TestNotes(vec![row.clone()]);

        assert!(
            eval_stmt_with_cell("note.x == \"y\"", &row, &notes).expect("note.x 求值"),
            "note.x 应读到 frontmatter 值"
        );
        assert!(
            eval_stmt_with_cell("file.hasTag(\"a\")", &row, &notes).expect("file.hasTag 求值"),
            "file.hasTag 应命中标签 a"
        );
        assert!(
            !eval_stmt_with_cell("file.hasTag(\"zzz\")", &row, &notes).expect("未命中标签"),
            "未命中的标签是 false，不是错误"
        );
        assert!(
            !eval_stmt_with_cell("note.x == \"nope\"", &row, &notes).expect("假语句"),
            "假语句是 Ok(false)"
        );
        assert!(
            eval_stmt_with_cell("note.x == \"y\" && file.hasTag(\"a/b\")", &row, &notes)
                .expect("组合表达式"),
            "组合表达式走同一求值路径"
        );
    }

    #[test]
    fn eval_cell_filter_maps_error_value_to_filter_error() {
        let row = row_note();
        let notes = TestNotes(vec![row.clone()]);

        let error = eval_stmt_with_cell("unknown.thing", &row, &notes)
            .expect_err("未知标识符必须是错误态（不静默当 false）");
        assert!(
            error.message.contains("未知标识符"),
            "错误文案：{}",
            error.message
        );
        assert_eq!(
            error.span,
            ByteSpan::new(0, "unknown.thing".len()),
            "错误必须带语句源码区间"
        );

        // 语法错误同样收敛为错误态（不 panic）
        let error = eval_stmt_with_cell("note.x ==", &row, &notes).expect_err("语法错误");
        assert!(!error.message.is_empty(), "语法错误必须有可读文案");
    }

    #[test]
    fn eval_cell_filter_combined_global_and_view() {
        let row = row_note();
        let notes = TestNotes(vec![row.clone()]);
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = fresh_rng(42);
        let mut ctx = row_context(&row, &clock, &mut rng, &notes);
        let mut filter = EvalCellFilter::new(&mut ctx);

        let global = stmt("note.x == \"y\"");
        let view = stmt("file.hasTag(\"a\")");
        assert!(
            evaluate_combined(Some(&global), Some(&view), &mut filter).expect("全局 + 视图都命中"),
            "两层 filters 都为真时命中"
        );

        // 全局不命中 → 整体不命中（视图是否求值由 MapFilter 的短路测试覆盖）
        let global = stmt("note.x == \"nope\"");
        assert!(
            !evaluate_combined(Some(&global), Some(&view), &mut filter).expect("全局不命中"),
            "全局为假时整体为假"
        );
    }
}
