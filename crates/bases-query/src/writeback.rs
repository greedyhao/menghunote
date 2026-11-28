//! 视图写回计划（ADR 0027 §6.3-B / §3.7 目标 1）：`.base` 视图字段的**最小文本区间替换**。
//!
//! # 职责
//!
//! 输入「已解析配置（[`BaseConfig`]，`config` 模块带 span）+ 正文源码 + 用户意图
//! [`ViewChange`]」，产出一份纯文本编辑计划 [`WriteBackPlan`]；[`apply_edit`] 把计划施加到
//! 正文，[`verify_round_trip`] 做写回门禁。本模块**不读写文件、不碰 storage、不依赖 UI**，
//! 全部函数都是确定性纯函数（不读时间、不用随机源），可直接单测。
//!
//! # 最小替换边界（§6.3-B）
//!
//! - **字段已存在**：只替换 `ViewFieldSpans` 的 `*_full` 区间（key 起点 → 值终点）。
//!   区间起点是 key 本身，因此字段所在行的**行首缩进也在区间外**、逐字节保留；注释 / 引号 /
//!   未知字段 / 空行 / 兄弟视图同样不受影响。
//! - **字段缺失**：只在 `view.span.end` 处插入 `\n{indent}key: ...`，不改动任何既有字节。
//! - **`Filters(None)` 且字段存在**：删除整行（行首缩进 + 值 + 行尾换行），删除后不留空行；
//!   多行 `filters` mapping 一并删除。
//! - **`Filters(None)` 且字段缺失**：空编辑（幂等，不产生 diff）。
//!
//! 序列化只覆盖视图级字段（`sort` / `filters` / `order`）；**完整配置可视化编辑不在 M3 范围**
//! （`formulas` / `properties` / `views` 结构等长尾继续源码模式手改，§6.3-B 第 4 条）。
//! flow style（`- {type: table, ...}`）视图不在写回范围：替换会产出块式文本，
//! 由 [`verify_round_trip`] 门禁拒绝（不静默写坏），删除则直接报错。
//!
//! # 并发与门禁
//!
//! `body_seq` 乐观校验、冲突后重算区间与重试上限、冲突提示由**调用方**负责（§3.7 目标 2 的
//! 同一条路径）；本模块只做纯文本计划，不持锁、不感知版本号，也不写文件。写回后必须调用
//! [`verify_round_trip`] 过门禁：重新解析成功 + 目标字段语义不变 + 区间外字节逐字节一致。
//! 该门禁与 §3.7 目标 2（单元格 → 目标笔记 frontmatter）形态相同，差异只在写入目标，
//! 因此本模块的 span 语义与门禁可直接复用到目标 2。

use crate::config::{
    parse_base_config, BaseConfig, BaseView, ByteSpan, ConfigWarning, FilterNode, SortSpec,
    MAX_CONFIG_LIST_LEN, MAX_YAML_DEPTH,
};
use thiserror::Error;

/// 视图级写回意图（§6.3-B：表头排序 / 筛选增删 / 列序）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewChange {
    /// `sort`：表头排序（空列表序列化为 `sort: []`）。
    Sort(Vec<SortSpec>),
    /// `filters`：视图筛选（`None` = 删除该字段）。
    Filters(Option<FilterNode>),
    /// `order`：列顺序（空列表序列化为 `order: []`）。
    Order(Vec<String>),
}

impl ViewChange {
    /// 对应的 YAML 字段名（错误信息 / 门禁提示用）。
    const fn key(&self) -> &'static str {
        match self {
            Self::Sort(_) => "sort",
            Self::Filters(_) => "filters",
            Self::Order(_) => "order",
        }
    }
}

/// 一次最小文本替换：把 `source[span]` 换成 `replacement`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    /// 被替换的半开字节区间（相对正文）。
    pub span: ByteSpan,
    /// 替换文本（空串 = 纯删除）。
    pub replacement: String,
}

/// 写回计划：一次文本编辑 + 非阻断警告。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteBackPlan {
    /// 待施加的文本编辑。
    pub edit: TextEdit,
    /// 非阻断警告。当前实现不产生（保留字段：写回前的语义检查若发现可降级问题在此报告）。
    pub warnings: Vec<ConfigWarning>,
}

/// 写回计划 / 施加 / 门禁错误。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct WriteBackError {
    /// 错误说明。
    pub message: String,
    /// 源码区间（能定位时给出）。
    pub span: Option<ByteSpan>,
}

impl WriteBackError {
    fn new(message: impl Into<String>, span: Option<ByteSpan>) -> Self {
        Self {
            message: message.into(),
            span,
        }
    }
}

/// 计算一次视图字段写回计划（纯文本，不落盘）。
///
/// 字段已存在时替换 `*_full` 区间；字段缺失时在 `view.span.end` 处插入；`Filters(None)`
/// 走整行删除（含行首缩进与行尾换行，不留空行）。
///
/// # Errors
/// 视图下标越界；`config` 的 span 与 `source` 不一致（越界 / 非 UTF-8 字符边界 / 起点晚于
/// 终点 / 字段区间不在视图区间内）；序列化超出资源上限（列表长度 / 嵌套深度）；
/// `filters` 字段不在独立行（flow style，无法安全整行删除）时返回 [`WriteBackError`]。
pub fn plan_view_change(
    config: &BaseConfig,
    view_index: usize,
    change: &ViewChange,
    source: &str,
) -> Result<WriteBackPlan, WriteBackError> {
    let view = config.views.get(view_index).ok_or_else(|| {
        WriteBackError::new(
            format!(
                "视图下标越界：{view_index}（共 {} 个视图）",
                config.views.len()
            ),
            None,
        )
    })?;
    validate_span(source, view.span, "视图内容区间")?;

    let edit = match field_full_span(view, change) {
        Some(full) => {
            validate_span(source, full, "字段整段区间")?;
            if full.start < view.span.start || full.end > view.span.end {
                return Err(WriteBackError::new(
                    format!(
                        "{} 字段区间 {full:?} 不在视图内容区间 {:?} 内",
                        change.key(),
                        view.span
                    ),
                    Some(full),
                ));
            }
            if matches!(change, ViewChange::Filters(None)) {
                deletion_edit(source, full)?
            } else {
                TextEdit {
                    span: full,
                    replacement: serialize_field(view.indent, change)?,
                }
            }
        }
        None => {
            let at = ByteSpan::new(view.span.end, view.span.end);
            if matches!(change, ViewChange::Filters(None)) {
                // 字段本来就不存在：幂等空编辑（不产生 diff）。
                TextEdit {
                    span: at,
                    replacement: String::new(),
                }
            } else {
                TextEdit {
                    span: at,
                    replacement: format!(
                        "\n{}{}",
                        " ".repeat(view.indent),
                        serialize_field(view.indent, change)?
                    ),
                }
            }
        }
    };

    Ok(WriteBackPlan {
        edit,
        warnings: Vec::new(),
    })
}

/// 施加一次文本编辑（校验 char 边界与区间顺序）。
///
/// # Errors
/// 区间越界、起点晚于终点、端点不在 UTF-8 字符边界时返回 [`WriteBackError`]。
pub fn apply_edit(source: &str, edit: &TextEdit) -> Result<String, WriteBackError> {
    validate_span(source, edit.span, "编辑区间")?;
    let mut edited = String::with_capacity(source.len() - edit.span.len() + edit.replacement.len());
    edited.push_str(&source[..edit.span.start]);
    edited.push_str(&edit.replacement);
    edited.push_str(&source[edit.span.end..]);
    Ok(edited)
}

/// 写回门禁：`after` 必须是 `before` 施加 `edit` 后的结果，且目标字段语义等于 `expected`。
///
/// 校验项（§3.7 目标 1 / 目标 2 共用）：
/// 1. `after` 能重新解析（写回后 YAML 仍合法）；
/// 2. 视图数量不变、目标字段语义等于 `expected`（[`FilterNode`] 的 span 是源码定位，
///    不参与语义比较）；
/// 3. 编辑区间**之外**的字节逐字节一致（`before[..start] == after[..start]` 且
///    `before[end..] == after[start + replacement.len()..]`）。
///
/// # Errors
/// 上述任一项不满足、或 `edit.span` 在 `before` 上非法时返回带说明的 [`WriteBackError`]。
pub fn verify_round_trip(
    before: &str,
    after: &str,
    edit: &TextEdit,
    expected: &ViewChange,
) -> Result<(), WriteBackError> {
    validate_span(before, edit.span, "编辑区间")?;

    let expected_len = before.len() - edit.span.len() + edit.replacement.len();
    if after.len() != expected_len {
        return Err(WriteBackError::new(
            format!(
                "写回后正文 {} 字节，与预期 {expected_len} 字节不符（编辑区间外字节被改动）",
                after.len()
            ),
            Some(edit.span),
        ));
    }
    let tail = edit.span.start + edit.replacement.len();
    if before.as_bytes()[..edit.span.start] != after.as_bytes()[..edit.span.start] {
        return Err(WriteBackError::new(
            "写回改动了编辑区间之前的字节",
            Some(edit.span),
        ));
    }
    if before.as_bytes()[edit.span.end..] != after.as_bytes()[tail..] {
        return Err(WriteBackError::new(
            "写回改动了编辑区间之后的字节",
            Some(edit.span),
        ));
    }

    let before_config = parse_base_config(before).map_err(|error| {
        WriteBackError::new(
            format!("写回前正文无法解析：{error}"),
            error.span.or(Some(edit.span)),
        )
    })?;
    let after_config = parse_base_config(after).map_err(|error| {
        WriteBackError::new(
            format!("写回后正文无法重新解析：{error}"),
            error.span.or(Some(edit.span)),
        )
    })?;
    if before_config.config.views.len() != after_config.config.views.len() {
        return Err(WriteBackError::new(
            format!(
                "写回改变了视图数量：{} → {}",
                before_config.config.views.len(),
                after_config.config.views.len()
            ),
            Some(edit.span),
        ));
    }

    let view_index = locate_view(&before_config.config, edit, expected).ok_or_else(|| {
        WriteBackError::new(
            "无法在写回前配置中定位本次编辑对应的视图字段",
            Some(edit.span),
        )
    })?;
    let view = after_config.config.views.get(view_index).ok_or_else(|| {
        WriteBackError::new(format!("写回后缺少 views[{view_index}]"), Some(edit.span))
    })?;

    let same = match expected {
        ViewChange::Sort(specs) => view.sort == *specs,
        ViewChange::Order(order) => view.order == *order,
        ViewChange::Filters(None) => view.filters.is_none(),
        ViewChange::Filters(Some(node)) => view
            .filters
            .as_ref()
            .is_some_and(|actual| same_filter_semantics(actual, node)),
    };
    if !same {
        return Err(WriteBackError::new(
            format!(
                "写回后 views[{view_index}].{} 语义与预期不一致",
                expected.key()
            ),
            Some(edit.span),
        ));
    }
    Ok(())
}

// ==================== 内部：区间校验与定位 ====================

/// 校验区间在 `source` 上可安全切片（顺序 / 越界 / UTF-8 字符边界）。
fn validate_span(source: &str, span: ByteSpan, what: &str) -> Result<(), WriteBackError> {
    if span.start > span.end {
        return Err(WriteBackError::new(
            format!("{what}起点晚于终点：{span:?}"),
            Some(span),
        ));
    }
    if span.end > source.len() {
        return Err(WriteBackError::new(
            format!("{what}越界：{span:?}（正文 {} 字节）", source.len()),
            Some(span),
        ));
    }
    if !source.is_char_boundary(span.start) || !source.is_char_boundary(span.end) {
        return Err(WriteBackError::new(
            format!("{what}不在 UTF-8 字符边界：{span:?}"),
            Some(span),
        ));
    }
    Ok(())
}

/// 目标字段的整段区间（key 起点 → 值终点；字段缺失为 `None`）。
fn field_full_span(view: &BaseView, change: &ViewChange) -> Option<ByteSpan> {
    match change {
        ViewChange::Sort(_) => view.field_spans.sort_full,
        ViewChange::Filters(_) => view.field_spans.filters_full,
        ViewChange::Order(_) => view.field_spans.order_full,
    }
}

/// 在写回前配置里定位本次编辑命中的视图下标。
///
/// 字段已存在时 `*_full` 必被编辑区间覆盖（替换 = 相等，删除 = 包含）；字段缺失时编辑区间是
/// `view.span.end` 处的空区间。视图区间互不相交，因此定位唯一。
fn locate_view(config: &BaseConfig, edit: &TextEdit, expected: &ViewChange) -> Option<usize> {
    config
        .views
        .iter()
        .position(|view| match field_full_span(view, expected) {
            Some(full) => edit.span.start <= full.start && full.end <= edit.span.end,
            None => edit.span.is_empty() && view.span.end == edit.span.start,
        })
}

/// `FilterNode` 的**语义**相等（忽略源码 span；span 只用于警告定位）。
fn same_filter_semantics(left: &FilterNode, right: &FilterNode) -> bool {
    match (left, right) {
        (FilterNode::Stmt { source: a, .. }, FilterNode::Stmt { source: b, .. }) => a == b,
        (FilterNode::And { items: a, .. }, FilterNode::And { items: b, .. })
        | (FilterNode::Or { items: a, .. }, FilterNode::Or { items: b, .. })
        | (FilterNode::Not { items: a, .. }, FilterNode::Not { items: b, .. }) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_filter_semantics(x, y))
        }
        _ => false,
    }
}

// ==================== 内部：删除 ====================

/// `filters` 整行删除：区间扩到行首缩进与行尾换行（含 `\r\n`）。
///
/// 行尾若是注释则不吞注释（保留字节），只删到注释前的空白；这样既不留空行也不丢注释。
fn deletion_edit(source: &str, full: ByteSpan) -> Result<TextEdit, WriteBackError> {
    let bytes = source.as_bytes();
    let mut start = full.start;
    while start > 0 && bytes[start - 1] == b' ' {
        start -= 1;
    }
    if start > 0 && bytes[start - 1] != b'\n' {
        return Err(WriteBackError::new(
            "filters 字段不在独立行（行首存在其它内容），无法安全整行删除",
            Some(full),
        ));
    }

    let mut end = full.end;
    while end < bytes.len() && matches!(bytes[end], b' ' | b'\t') {
        end += 1;
    }
    if bytes[end..].starts_with(b"\r\n") {
        end += 2;
    } else if bytes[end..].starts_with(b"\n") {
        end += 1;
    }
    Ok(TextEdit {
        span: ByteSpan::new(start, end),
        replacement: String::new(),
    })
}

// ==================== 内部：序列化 ====================

/// 序列化字段正文：**首行不带缩进**（区间起点是 key 本身，行首缩进在区间外、逐字节保留），
/// 后续行使用 `indent + 2` / `indent + 4` 的**绝对**缩进。
fn serialize_field(indent: usize, change: &ViewChange) -> Result<String, WriteBackError> {
    match change {
        ViewChange::Sort(specs) => serialize_sort(indent, specs),
        ViewChange::Order(order) => serialize_order(indent, order),
        ViewChange::Filters(Some(node)) => serialize_filters(indent, node),
        ViewChange::Filters(None) => Err(WriteBackError::new(
            "删除 filters 走整行删除，不参与序列化",
            None,
        )),
    }
}

/// `sort:` 块（空列表写合法 flow 空序列 `sort: []`）。
fn serialize_sort(indent: usize, specs: &[SortSpec]) -> Result<String, WriteBackError> {
    if specs.len() > MAX_CONFIG_LIST_LEN {
        return Err(WriteBackError::new(
            format!("sort 超过 {MAX_CONFIG_LIST_LEN} 项上限"),
            None,
        ));
    }
    if specs.is_empty() {
        return Ok("sort: []".to_owned());
    }
    let item_indent = indent + 2;
    let mut out = String::from("sort:");
    for spec in specs {
        out.push('\n');
        out.push_str(&" ".repeat(item_indent));
        out.push_str("- property: ");
        out.push_str(&quote_scalar(&spec.property));
        out.push('\n');
        out.push_str(&" ".repeat(item_indent + 2));
        out.push_str("direction: ");
        out.push_str(spec.direction.as_str());
    }
    Ok(out)
}

/// `order:` 块（空列表写合法 flow 空序列 `order: []`）。
fn serialize_order(indent: usize, order: &[String]) -> Result<String, WriteBackError> {
    if order.len() > MAX_CONFIG_LIST_LEN {
        return Err(WriteBackError::new(
            format!("order 超过 {MAX_CONFIG_LIST_LEN} 项上限"),
            None,
        ));
    }
    if order.is_empty() {
        return Ok("order: []".to_owned());
    }
    let item_indent = indent + 2;
    let mut out = String::from("order:");
    for item in order {
        out.push('\n');
        out.push_str(&" ".repeat(item_indent));
        out.push_str("- ");
        out.push_str(&quote_scalar(item));
    }
    Ok(out)
}

/// `filters:` 块：单条语句写单行标量，`and` / `or` / `not` 写块式 mapping。
fn serialize_filters(indent: usize, node: &FilterNode) -> Result<String, WriteBackError> {
    let mut out = String::from("filters:");
    match node {
        FilterNode::Stmt { source, .. } => {
            out.push(' ');
            out.push_str(&quote_scalar(source));
        }
        _ => {
            out.push('\n');
            out.push_str(&" ".repeat(indent + 2));
            out.push_str(&serialize_filter_mapping(node, indent + 2, 1)?);
        }
    }
    Ok(out)
}

/// `and` / `or` / `not` 的块式 mapping 序列化。
///
/// `key_indent` 是该键的列号；首行不带缩进（由调用方放在 `- ` 之后或行首），后续行使用
/// 绝对缩进。列表项为语句时写单引号字符串，为嵌套 mapping 时从 `- ` 后继续。
fn serialize_filter_mapping(
    node: &FilterNode,
    key_indent: usize,
    depth: usize,
) -> Result<String, WriteBackError> {
    if depth > MAX_YAML_DEPTH {
        return Err(WriteBackError::new(
            format!("filters 嵌套超过 {MAX_YAML_DEPTH} 层上限"),
            None,
        ));
    }
    let (key, items) = match node {
        FilterNode::And { items, .. } => ("and", items),
        FilterNode::Or { items, .. } => ("or", items),
        FilterNode::Not { items, .. } => ("not", items),
        FilterNode::Stmt { .. } => {
            return Err(WriteBackError::new(
                "filters 语句不能作为 mapping 序列化",
                None,
            ));
        }
    };
    if items.len() > MAX_CONFIG_LIST_LEN {
        return Err(WriteBackError::new(
            format!("filters 列表超过 {MAX_CONFIG_LIST_LEN} 项上限"),
            None,
        ));
    }

    let mut out = String::from(key);
    out.push(':');
    if items.is_empty() {
        out.push_str(" []");
        return Ok(out);
    }
    let item_indent = key_indent + 2;
    for item in items {
        out.push('\n');
        out.push_str(&" ".repeat(item_indent));
        out.push_str("- ");
        match item {
            FilterNode::Stmt { source, .. } => out.push_str(&quote_scalar(source)),
            _ => out.push_str(&serialize_filter_mapping(item, item_indent + 2, depth + 1)?),
        }
    }
    Ok(out)
}

/// 序列化标量：安全字符（字母数字与 `._-`，且不以 `-` 开头）裸写，否则单引号；
/// 含控制字符（换行 / 制表等）时改用双引号转义，避免多行单引号标量的折行语义改变取值。
fn quote_scalar(value: &str) -> String {
    if is_plain_safe(value) {
        return value.to_owned();
    }
    if value.chars().any(char::is_control) {
        return quote_double(value);
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for ch in value.chars() {
        if ch == '\'' {
            out.push('\'');
        }
        out.push(ch);
    }
    out.push('\'');
    out
}

/// 是否可以裸写（YAML plain scalar）：首字符是字母数字 / `_` / `.`，其余字符是字母数字或
/// `._-`；排除 `---` / `...` 文档标记。
fn is_plain_safe(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphanumeric() || matches!(first, '_' | '.')) {
        return false;
    }
    if matches!(value, "---" | "...") {
        return false;
    }
    value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

/// 双引号转义（仅用于含控制字符的标量）。
fn quote_double(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other if other.is_control() => out.push_str(&format!("\\x{:02x}", other as u32)),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::TextEdit;
    use super::{
        apply_edit, plan_view_change, same_filter_semantics, verify_round_trip, ViewChange,
        WriteBackError,
    };
    use crate::config::{
        parse_base_config, BaseConfig, ByteSpan, FilterNode, SortDirection, SortSpec,
    };

    fn fixture(name: &str) -> String {
        let path = format!("{}/../../spec/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("读取 {path} 失败：{error}"))
    }

    fn parse(source: &str) -> BaseConfig {
        parse_base_config(source)
            .unwrap_or_else(|error| panic!("测试源码应可解析：{error}（span={:?}）", error.span))
            .config
    }

    fn spec(property: &str, direction: SortDirection) -> SortSpec {
        SortSpec {
            property: property.to_owned(),
            direction,
        }
    }

    fn stmt(source: &str) -> FilterNode {
        FilterNode::Stmt {
            source: source.to_owned(),
            span: ByteSpan::default(),
        }
    }

    /// 断言编辑区间外字节逐字节一致，返回施加后的正文。
    fn apply_and_check_bytes(before: &str, edit: &TextEdit) -> String {
        let after = apply_edit(before, edit).expect("施加编辑");
        assert_eq!(
            &before[..edit.span.start],
            &after[..edit.span.start],
            "编辑区间之前的字节必须一致"
        );
        let tail = edit.span.start + edit.replacement.len();
        assert_eq!(
            &before[edit.span.end..],
            &after[tail..],
            "编辑区间之后的字节必须一致"
        );
        after
    }

    #[test]
    fn adds_sort_after_empty_flow_list() {
        // 清空排序会写 `sort: []`；再次点击必须整段替换，不能留下 `]`。
        let source = "views:\n  - type: table\n    sort: []\n";
        let config = parse(source);
        let change = ViewChange::Sort(vec![spec("file.name", SortDirection::Asc)]);
        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        let after = apply_edit(source, &plan.edit).expect("应用编辑");
        assert!(
            !after.contains("ASC]"),
            "不能残留 flow 序列的右括号：{after:?}"
        );
        let reparsed = parse(&after);
        assert_eq!(
            reparsed.views[0].sort,
            vec![spec("file.name", SortDirection::Asc)]
        );
    }

    #[test]
    fn replaces_existing_sort_only_target_bytes() {
        let source = concat!(
            "# 顶部注释：逐字节保留\n",
            "views:\n",
            "  - type: table\n",
            "    name: \"Books\"\n",
            "    limit: 10\n",
            "    sort:\n",
            "      - property: note.price\n",
            "        direction: ASC\n",
            "    order:\n",
            "      - file.name\n",
            "    summaries:\n",
            "      formula.ppu: Average\n",
        );
        let config = parse(source);
        let specs = vec![
            spec("file.name", SortDirection::Desc),
            spec("note.price", SortDirection::Asc),
        ];
        let change = ViewChange::Sort(specs.clone());

        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        assert!(plan.warnings.is_empty());
        let full = config.views[0]
            .field_spans
            .sort_full
            .expect("已存在的 sort 必须有整段区间");
        assert_eq!(plan.edit.span, full, "替换必须命中 *_full 区间");
        assert_eq!(
            full.slice(source),
            Some("sort:\n      - property: note.price\n        direction: ASC")
        );

        let after = apply_and_check_bytes(source, &plan.edit);
        // 注释 / 引号 / 其它字段逐字节保留
        assert!(after.contains("# 顶部注释：逐字节保留"));
        assert!(after.contains("name: \"Books\""));
        assert!(after.contains("formula.ppu: Average"));

        let reparsed = parse(&after);
        assert_eq!(reparsed.views[0].sort, specs);
        assert_eq!(reparsed.views[0].order, config.views[0].order);
        assert_eq!(reparsed.views[0].summaries, config.views[0].summaries);
        assert_eq!(reparsed.views[0].limit, Some(10));
        verify_round_trip(source, &after, &plan.edit, &change).expect("round-trip 门禁");
    }

    #[test]
    fn appends_missing_sort_before_next_view() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: First\n",
            "  - type: table\n",
            "    name: Second\n",
            "    sort:\n",
            "      - property: file.name\n",
            "        direction: ASC\n",
        );
        let config = parse(source);
        assert!(config.views[0].field_spans.sort_full.is_none());
        let specs = vec![spec("note.price", SortDirection::Desc)];
        let change = ViewChange::Sort(specs.clone());

        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        assert_eq!(
            plan.edit.span,
            ByteSpan::new(config.views[0].span.end, config.views[0].span.end),
            "缺失字段必须在 view.span.end 处插入"
        );
        assert!(
            plan.edit
                .replacement
                .starts_with("\n    sort:\n      - property: note.price\n        direction: DESC"),
            "插入文本首行必须补 view.indent：{:?}",
            plan.edit.replacement
        );

        let after = apply_and_check_bytes(source, &plan.edit);
        assert!(
            after.contains(
                "    name: First\n    sort:\n      - property: note.price\n        direction: DESC\n  - type: table"
            ),
            "追加位置/缩进不对：\n{after}"
        );
        let reparsed = parse(&after);
        assert_eq!(reparsed.views.len(), 2);
        assert_eq!(reparsed.views[0].sort, specs);
        assert_eq!(reparsed.views[1].sort, config.views[1].sort);
        assert_eq!(reparsed.views[1].name.as_deref(), Some("Second"));
        verify_round_trip(source, &after, &plan.edit, &change).expect("round-trip 门禁");
    }

    #[test]
    fn deletes_single_line_filters_without_blank_line() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: Filtered\n",
            "    filters: 'note.price > 10'\n",
            "    limit: 5\n",
        );
        let config = parse(source);
        let change = ViewChange::Filters(None);

        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        assert_eq!(plan.edit.replacement, "");
        let full = config.views[0]
            .field_spans
            .filters_full
            .expect("已存在的 filters 必须有整段区间");
        assert!(
            plan.edit.span.start < full.start,
            "删除必须包含行首缩进：{:?} vs {full:?}",
            plan.edit.span
        );

        let after = apply_and_check_bytes(source, &plan.edit);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    name: Filtered\n",
                "    limit: 5\n",
            ),
            "删除后不得留空行"
        );
        assert!(!after.contains("\n\n"));
        assert!(parse(&after).views[0].filters.is_none());
        verify_round_trip(source, &after, &plan.edit, &change).expect("round-trip 门禁");
    }

    #[test]
    fn deletes_multi_line_filters_mapping_without_blank_line() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: Filtered\n",
            "    filters:\n",
            "      and:\n",
            "        - 'note.price > 10'\n",
            "        - 'file.ext == \"md\"'\n",
            "    order:\n",
            "      - file.name\n",
        );
        let config = parse(source);
        let change = ViewChange::Filters(None);

        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        let after = apply_and_check_bytes(source, &plan.edit);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    name: Filtered\n",
                "    order:\n",
                "      - file.name\n",
            ),
            "多行 filters 必须整段删除且不留空行"
        );
        assert!(!after.contains("\n\n"));
        let reparsed = parse(&after);
        assert!(reparsed.views[0].filters.is_none());
        assert_eq!(reparsed.views[0].order, vec!["file.name".to_owned()]);
        verify_round_trip(source, &after, &plan.edit, &change).expect("round-trip 门禁");
    }

    #[test]
    fn writes_empty_sort_and_order_as_flow_sequences() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    sort:\n",
            "      - property: note.price\n",
            "        direction: DESC\n",
            "    order:\n",
            "      - file.name\n",
        );
        let config = parse(source);

        let sort_change = ViewChange::Sort(Vec::new());
        let sort_plan = plan_view_change(&config, 0, &sort_change, source).expect("计划");
        assert_eq!(sort_plan.edit.replacement, "sort: []");
        let after_sort = apply_and_check_bytes(source, &sort_plan.edit);
        assert!(parse(&after_sort).views[0].sort.is_empty());
        verify_round_trip(source, &after_sort, &sort_plan.edit, &sort_change)
            .expect("空 sort round-trip 门禁");

        let config_after = parse(&after_sort);
        let order_change = ViewChange::Order(Vec::new());
        let order_plan =
            plan_view_change(&config_after, 0, &order_change, &after_sort).expect("计划");
        assert_eq!(order_plan.edit.replacement, "order: []");
        let after_order = apply_and_check_bytes(&after_sort, &order_plan.edit);
        assert!(parse(&after_order).views[0].order.is_empty());
        verify_round_trip(&after_sort, &after_order, &order_plan.edit, &order_change)
            .expect("空 order round-trip 门禁");
    }

    #[test]
    fn replaces_order_list() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    order:\n",
            "      - file.name\n",
            "    limit: 3\n",
        );
        let config = parse(source);
        let change = ViewChange::Order(vec!["note.price".to_owned(), "file.name".to_owned()]);
        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        let after = apply_and_check_bytes(source, &plan.edit);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    order:\n",
                "      - note.price\n",
                "      - file.name\n",
                "    limit: 3\n",
            )
        );
        verify_round_trip(source, &after, &plan.edit, &change).expect("round-trip 门禁");
    }

    #[test]
    fn serializes_filters_mapping_with_nested_groups_and_quotes() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    filters: 'note.price > 10'\n",
            "    limit: 3\n",
        );
        let config = parse(source);
        let expected = FilterNode::And {
            items: vec![
                stmt("it's"),
                FilterNode::Or {
                    items: vec![
                        stmt("note.price > 10"),
                        FilterNode::Not {
                            items: vec![stmt("file.ext == \"md\"")],
                            span: ByteSpan::default(),
                        },
                    ],
                    span: ByteSpan::default(),
                },
            ],
            span: ByteSpan::default(),
        };
        let change = ViewChange::Filters(Some(expected.clone()));

        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        assert!(
            plan.edit.replacement.contains("'it''s'"),
            "单引号必须转义为两个单引号：{:?}",
            plan.edit.replacement
        );
        let after = apply_and_check_bytes(source, &plan.edit);
        let reparsed = parse(&after);
        let filters = reparsed.views[0].filters.as_ref().expect("filters");
        assert!(
            same_filter_semantics(filters, &expected),
            "序列化后语义必须一致：{filters:?}"
        );
        // 嵌套结构：and → [stmt, or → [stmt, not → [stmt]]]
        let FilterNode::And { items, .. } = filters else {
            panic!("顶层必须是 and：{filters:?}");
        };
        assert_eq!(items.len(), 2);
        let FilterNode::Or {
            items: or_items, ..
        } = &items[1]
        else {
            panic!("第二项必须是 or：{:?}", items[1]);
        };
        assert_eq!(or_items.len(), 2);
        assert!(matches!(or_items[1], FilterNode::Not { .. }));
        verify_round_trip(source, &after, &plan.edit, &change).expect("round-trip 门禁");
    }

    #[test]
    fn deletes_missing_filters_is_noop() {
        let source = "views:\n  - type: table\n    name: X\n";
        let config = parse(source);
        let change = ViewChange::Filters(None);
        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        assert!(plan.edit.span.is_empty());
        assert_eq!(plan.edit.replacement, "");
        assert_eq!(apply_edit(source, &plan.edit).expect("施加"), source);
        verify_round_trip(source, source, &plan.edit, &change).expect("幂等 round-trip 门禁");
    }

    #[test]
    fn chinese_and_emoji_offsets_are_char_boundary_safe() {
        let source = concat!(
            "# 中文注释 😀\n",
            "views:\n",
            "  - type: table\n",
            "    name: \"盘点 📚\"\n",
            "    filters: 'note.标题 == \"中文\"'\n",
        );
        let config = parse(source);
        let change = ViewChange::Sort(vec![spec("note.标题", SortDirection::Desc)]);
        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        let after = apply_and_check_bytes(source, &plan.edit);
        assert!(after.contains("😀"));
        assert!(after.contains("📚"));
        assert!(after.contains("中文"));
        let reparsed = parse(&after);
        assert_eq!(reparsed.views[0].sort[0].property, "note.标题");
        verify_round_trip(source, &after, &plan.edit, &change).expect("round-trip 门禁");

        // 偏移落在 emoji 中间（非 char 边界）必须拒绝
        let emoji_byte = source.find('😀').expect("emoji") + 1;
        let bad = TextEdit {
            span: ByteSpan::new(emoji_byte, emoji_byte),
            replacement: "x".to_owned(),
        };
        let error = apply_edit(source, &bad).expect_err("非字符边界必须报错");
        assert!(error.message.contains("字符边界"), "{}", error.message);
    }

    #[test]
    fn view_index_out_of_range_is_error() {
        let source = "views:\n  - type: table\n";
        let config = parse(source);
        let error = plan_view_change(&config, 3, &ViewChange::Sort(Vec::new()), source)
            .expect_err("越界必须报错");
        assert!(error.message.contains("越界"), "{}", error.message);
        assert!(error.span.is_none());
    }

    #[test]
    fn invalid_spans_are_rejected() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    sort:\n",
            "      - property: a\n",
            "        direction: ASC\n",
        );
        let mut config = parse(source);
        let full = config.views[0].field_spans.sort_full.expect("sort_full");
        let change = ViewChange::Sort(Vec::new());

        // 越界
        config.views[0].field_spans.sort_full = Some(ByteSpan::new(full.start, source.len() + 10));
        let error = plan_view_change(&config, 0, &change, source).expect_err("越界必须报错");
        assert!(error.message.contains("越界"), "{}", error.message);

        // 起点晚于终点
        config.views[0].field_spans.sort_full = Some(ByteSpan::new(full.end, full.start));
        let error = plan_view_change(&config, 0, &change, source).expect_err("反向必须报错");
        assert!(error.message.contains("晚于终点"), "{}", error.message);

        // 字段区间不在视图区间内
        config.views[0].field_spans.sort_full = Some(ByteSpan::new(0, 3));
        let error = plan_view_change(&config, 0, &change, source).expect_err("越出视图必须报错");
        assert!(error.message.contains("视图内容区间"), "{}", error.message);

        // 非 UTF-8 字符边界（中文源码取中间字节）
        let source_cn = "views:\n  - type: table\n    name: 中文\n";
        let mut config_cn = parse(source_cn);
        let name_start = source_cn.find("中文").expect("中文");
        config_cn.views[0].field_spans.sort_full =
            Some(ByteSpan::new(name_start + 1, name_start + 1));
        let error =
            plan_view_change(&config_cn, 0, &change, source_cn).expect_err("非字符边界必须报错");
        assert!(error.message.contains("字符边界"), "{}", error.message);

        // apply_edit 自身的区间校验
        let bad = TextEdit {
            span: ByteSpan::new(0, source.len() + 1),
            replacement: String::new(),
        };
        assert!(apply_edit(source, &bad).is_err());
        let reversed = TextEdit {
            span: ByteSpan::new(2, 1),
            replacement: String::new(),
        };
        assert!(apply_edit(source, &reversed).is_err());
    }

    #[test]
    fn round_trip_rejects_wrong_semantics() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    sort:\n",
            "      - property: a\n",
            "        direction: ASC\n",
        );
        let config = parse(source);
        let change = ViewChange::Sort(vec![spec("b", SortDirection::Desc)]);
        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        let after = apply_edit(source, &plan.edit).expect("施加");
        verify_round_trip(source, &after, &plan.edit, &change).expect("正确计划应通过门禁");

        let wrong = ViewChange::Sort(vec![spec("c", SortDirection::Asc)]);
        let error =
            verify_round_trip(source, &after, &plan.edit, &wrong).expect_err("语义不符必须报错");
        assert!(error.message.contains("语义"), "{}", error.message);
    }

    #[test]
    fn round_trip_rejects_changed_bytes_outside_span() {
        let source = concat!(
            "# 前缀注释\n",
            "views:\n",
            "  - type: table\n",
            "    sort:\n",
            "      - property: a\n",
            "        direction: ASC\n",
        );
        let config = parse(source);
        let change = ViewChange::Sort(vec![spec("b", SortDirection::Desc)]);
        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        let after = apply_edit(source, &plan.edit).expect("施加");

        // 长度变化
        let mut longer = after.clone();
        longer.push('x');
        let error =
            verify_round_trip(source, &longer, &plan.edit, &change).expect_err("长度不符必须报错");
        assert!(error.message.contains("字节"), "{}", error.message);

        // 前缀被改（长度不变）
        let mut prefix_changed = after.clone();
        prefix_changed.replace_range(0..1, "X");
        let error = verify_round_trip(source, &prefix_changed, &plan.edit, &change)
            .expect_err("前缀改动必须报错");
        assert!(error.message.contains("之前"), "{}", error.message);

        // 尾部被改（长度不变）
        let mut suffix_changed = after.clone();
        let last = suffix_changed.pop().expect("末尾换行");
        assert_eq!(last, '\n');
        suffix_changed.push('x');
        let error = verify_round_trip(source, &suffix_changed, &plan.edit, &change)
            .expect_err("尾部改动必须报错");
        assert!(error.message.contains("之后"), "{}", error.message);
    }

    #[test]
    fn round_trip_rejects_unparsable_after() {
        let source =
            "views:\n  - type: table\n    sort:\n      - property: a\n        direction: ASC\n";
        let config = parse(source);
        let change = ViewChange::Sort(vec![spec("b", SortDirection::Desc)]);
        let plan = plan_view_change(&config, 0, &change, source).expect("计划");
        let bad_edit = TextEdit {
            span: plan.edit.span,
            replacement: "sort: [".to_owned(),
        };
        let after = apply_edit(source, &bad_edit).expect("施加");
        let error =
            verify_round_trip(source, &after, &bad_edit, &change).expect_err("解析失败必须报错");
        assert!(error.message.contains("解析"), "{}", error.message);
    }

    #[test]
    fn table_fixture_sort_round_trip() {
        let source = fixture("views/table.base.yaml");
        let config = parse(&source);
        assert!(config.views[0].field_spans.sort_full.is_none());
        let specs = vec![
            spec("note.price", SortDirection::Desc),
            spec("file.name", SortDirection::Asc),
        ];
        let change = ViewChange::Sort(specs.clone());

        let plan = plan_view_change(&config, 0, &change, &source).expect("计划");
        let after = apply_and_check_bytes(&source, &plan.edit);
        assert!(after.contains("# fixture: table 视图"));
        assert!(after.contains("formula.ppu: Average"));
        assert!(after.contains("name: \"Books\""));

        let reparsed = parse(&after);
        assert_eq!(reparsed.views[0].sort, specs);
        assert_eq!(reparsed.views[0].order, config.views[0].order);
        verify_round_trip(&source, &after, &plan.edit, &change).expect("fixture round-trip 门禁");
    }

    #[test]
    fn error_display_uses_message() {
        let error = WriteBackError::new("示例错误", Some(ByteSpan::new(1, 2)));
        assert_eq!(error.to_string(), "示例错误");
        assert_eq!(error.span, Some(ByteSpan::new(1, 2)));
    }
}
