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
//! # 视图文档级写回（M4 视图管理 / 视图配置）
//!
//! [`ViewDocChange`] + [`plan_view_doc_change`] 覆盖 `views` 数组本身（`Add` / `Duplicate` /
//! `Remove`）与视图配置字段（`Rename` / `SetType` / `SetGroupBy` / `SetSummaries` / `SetLimit`），
//! 仍是**目标字段最小文本区间替换**：字段存在替换 `*_full`、缺失在 `view.span.end` 插入、
//! 空值整行删除、增删复制按 `BaseView::item_span` 整段操作；其余字节（注释 / 引号 / 未知字段 /
//! 兄弟视图）逐字节保留。flow-style 视图（`- {`）的结构性操作与字段插入/删除明确报错，
//! 不静默写坏。门禁 [`verify_view_doc_round_trip`] 校验区间外字节、重新解析、视图数量与
//! 目标视图语义。
//!
//! # 并发与门禁
//!
//! `body_seq` 乐观校验、冲突后重算区间与重试上限、冲突提示由**调用方**负责（§3.7 目标 2 的
//! 同一条路径）；本模块只做纯文本计划，不持锁、不感知版本号，也不写文件。写回后必须调用
//! [`verify_round_trip`] 过门禁：重新解析成功 + 目标字段语义不变 + 区间外字节逐字节一致。
//! 该门禁与 §3.7 目标 2（单元格 → 目标笔记 frontmatter）形态相同，差异只在写入目标，
//! 因此本模块的 span 语义与门禁可直接复用到目标 2。

use std::collections::BTreeMap;

use crate::config::{
    parse_base_config, BaseConfig, BaseView, ByteSpan, ConfigWarning, FilterNode, GroupBy,
    SortSpec, ViewType, MAX_CONFIG_LIST_LEN, MAX_CONFIG_STRING_BYTES, MAX_YAML_DEPTH,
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
                deletion_edit(source, full, change.key())?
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

// ==================== 视图文档级写回（M4 视图管理 / 视图配置） ====================

/// 视图文档级写回意图（M4 视图管理 + 视图配置 UI，ADR 0027 §6.3-D / §3.9）。
///
/// 与 [`ViewChange`] 的分工：`ViewChange` 只改**当前视图**的 `sort` / `filters` / `order`；
/// 本枚举覆盖 `views` 数组本身（增删复制）与视图配置字段（`type` / `name` / `groupBy` /
/// `summaries` / `limit`）。所有变体都走目标字段最小文本区间替换：只改目标区间，其余字节
/// （注释 / 引号 / 未知字段 / 兄弟视图）逐字节保留。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewDocChange {
    /// 追加一个新视图（`views` 末尾；无 `views` 键时新建 `views:` 段）。
    Add {
        /// 视图名（`None` = 不写 `name`）。
        name: Option<String>,
        /// 视图类型（`table` / `cards` / `list` / `kanban` 等）。
        view_type: ViewType,
        /// 分组配置（`None` = 不写 `groupBy`）。
        group_by: Option<GroupBy>,
    },
    /// 复制第 `index` 个视图（复制原文追加，保留格式 / 未知字段，不重新序列化）。
    Duplicate {
        /// 源视图下标。
        index: usize,
    },
    /// 删除第 `index` 个视图（含行尾换行，不留空行；删到 0 个时把 `views` 值写成 `[]`）。
    Remove {
        /// 目标视图下标。
        index: usize,
    },
    /// 重命名第 `index` 个视图（YAML 安全引号）。
    Rename {
        /// 目标视图下标。
        index: usize,
        /// 新视图名。
        name: String,
    },
    /// 设置第 `index` 个视图的 `type`。
    SetType {
        /// 目标视图下标。
        index: usize,
        /// 新视图类型。
        view_type: ViewType,
    },
    /// 设置 / 删除第 `index` 个视图的 `groupBy`（`None` = 删除该字段）。
    SetGroupBy {
        /// 目标视图下标。
        index: usize,
        /// 新分组配置。
        group_by: Option<GroupBy>,
    },
    /// 设置 / 删除第 `index` 个视图的 `summaries`（空 map = 删除该字段）。
    SetSummaries {
        /// 目标视图下标。
        index: usize,
        /// 属性 → 汇总表达式。
        summaries: BTreeMap<String, String>,
    },
    /// 设置 / 删除第 `index` 个视图的 `limit`（`None` = 删除该字段）。
    SetLimit {
        /// 目标视图下标。
        index: usize,
        /// 行数上限。
        limit: Option<usize>,
    },
}

impl ViewDocChange {
    /// 目标字段的 YAML 键名（错误信息 / 门禁提示用）。
    const fn key(&self) -> &'static str {
        match self {
            Self::Add { .. } | Self::Duplicate { .. } | Self::Remove { .. } => "views",
            Self::Rename { .. } => "name",
            Self::SetType { .. } => "type",
            Self::SetGroupBy { .. } => "groupBy",
            Self::SetSummaries { .. } => "summaries",
            Self::SetLimit { .. } => "limit",
        }
    }

    /// 目标视图下标（`Add` 没有目标）。
    const fn target_index(&self) -> Option<usize> {
        match self {
            Self::Add { .. } => None,
            Self::Duplicate { index }
            | Self::Remove { index }
            | Self::Rename { index, .. }
            | Self::SetType { index, .. }
            | Self::SetGroupBy { index, .. }
            | Self::SetSummaries { index, .. }
            | Self::SetLimit { index, .. } => Some(*index),
        }
    }
}

/// 单个视图字段的写回意图（[`ViewDocChange`] 字段型变体的内部表示）。
enum DocField<'a> {
    /// `name`。
    Name(&'a str),
    /// `type`。
    Type(&'a ViewType),
    /// `groupBy`（`None` = 删除）。
    GroupBy(Option<&'a GroupBy>),
    /// `summaries`（空 map = 删除）。
    Summaries(&'a BTreeMap<String, String>),
    /// `limit`（`None` = 删除）。
    Limit(Option<usize>),
}

impl DocField<'_> {
    /// 字段的 YAML 键名。
    const fn key(&self) -> &'static str {
        match self {
            Self::Name(_) => "name",
            Self::Type(_) => "type",
            Self::GroupBy(_) => "groupBy",
            Self::Summaries(_) => "summaries",
            Self::Limit(_) => "limit",
        }
    }

    /// 是否删除字段（空值：`groupBy: None` / 空 `summaries` / `limit: None`）。
    fn is_deletion(&self) -> bool {
        match self {
            Self::GroupBy(group_by) => group_by.is_none(),
            Self::Summaries(summaries) => summaries.is_empty(),
            Self::Limit(limit) => limit.is_none(),
            Self::Name(_) | Self::Type(_) => false,
        }
    }

    /// 是否以块式 mapping 序列化（flow-style 视图里无法安全写回）。
    const fn is_block_mapping(&self) -> bool {
        matches!(self, Self::GroupBy(Some(_)) | Self::Summaries(_))
    }

    /// 字段整段区间（key 起点 → 值终点；字段缺失为 `None`）。
    fn full_span(&self, view: &BaseView) -> Option<ByteSpan> {
        match self {
            Self::Name(_) => view.field_spans.name_full,
            Self::Type(_) => view.field_spans.type_full,
            Self::GroupBy(_) => view.field_spans.group_by_full,
            Self::Summaries(_) => view.field_spans.summaries_full,
            Self::Limit(_) => view.field_spans.limit_full,
        }
    }
}

/// 计算一次视图文档级写回计划（纯文本，不落盘）。
///
/// 语义（ADR 0027 §3.7 目标 1 / §6.3-B）：
/// - **字段型**（`Rename` / `SetType` / `SetGroupBy` / `SetSummaries` / `SetLimit`）：
///   字段存在时替换 `*_full` 区间；缺失时在 `view.span.end` 插入 `\n{indent}key: ...`；
///   空值（`groupBy: None` / 空 `summaries` / `limit: None`）删除整行，字段本来缺失时空编辑；
/// - **`Add`**：`views` 非空时在最后一项 `item_span.end` 追加序列化块（沿用 `- ` 前缀与缩进）；
///   无 `views` 键时在 `config.span.end` 追加 `views:` 段；源码已有空 `views:` 键时明确报错；
/// - **`Duplicate`**：复制 `source[item_span]` 原文追加（保留格式 / 未知字段）；
/// - **`Remove`**：删除 `item_span`（含行尾换行，不留空行）；删到 0 个时把 `views` 值写成 `[]`。
///
/// flow-style 视图（`- {`）的结构性操作与字段插入/删除明确报错（不静默写坏）；标量字段替换
/// （`name` / `type` / `limit`）在 flow-style 视图内仍安全，允许写回。
///
/// # Errors
/// 视图下标越界；span 与 `source` 不一致（越界 / 非 UTF-8 字符边界 / 起点晚于终点 / 字段区间
/// 不在视图区间内 / 视图项区间未覆盖视图内容）；flow-style 视图的结构性操作；序列化超出资源
/// 上限时返回 [`WriteBackError`]。
pub fn plan_view_doc_change(
    config: &BaseConfig,
    change: &ViewDocChange,
    source: &str,
) -> Result<WriteBackPlan, WriteBackError> {
    let edit = match change {
        ViewDocChange::Add {
            name,
            view_type,
            group_by,
        } => plan_add_view(
            config,
            name.as_deref(),
            view_type,
            group_by.as_ref(),
            source,
        )?,
        ViewDocChange::Duplicate { index } => plan_duplicate_view(config, *index, source)?,
        ViewDocChange::Remove { index } => plan_remove_view(config, *index, source)?,
        ViewDocChange::Rename { index, name } => {
            plan_doc_field(config, *index, &DocField::Name(name), source)?
        }
        ViewDocChange::SetType { index, view_type } => {
            plan_doc_field(config, *index, &DocField::Type(view_type), source)?
        }
        ViewDocChange::SetGroupBy { index, group_by } => plan_doc_field(
            config,
            *index,
            &DocField::GroupBy(group_by.as_ref()),
            source,
        )?,
        ViewDocChange::SetSummaries { index, summaries } => {
            plan_doc_field(config, *index, &DocField::Summaries(summaries), source)?
        }
        ViewDocChange::SetLimit { index, limit } => {
            plan_doc_field(config, *index, &DocField::Limit(*limit), source)?
        }
    };
    Ok(WriteBackPlan {
        edit,
        warnings: Vec::new(),
    })
}

/// 视图文档级写回门禁：`after` 必须是 `before` 施加 `edit` 后的结果，且视图结构 / 目标字段
/// 语义等于 `expected`。
///
/// 校验项（与 [`verify_round_trip`] 同一口径，ADR 0027 §3.7 / §6.3-B 边界 3）：
/// 1. 编辑区间**之外**的字节逐字节一致（长度 + 前缀 + 后缀）；
/// 2. `after` 能重新解析（写回后 YAML 仍合法）；
/// 3. 视图数量等于预期（`Add` / `Duplicate` +1，`Remove` -1，其余不变）；
/// 4. 目标视图 / 追加项的语义等于预期（`ViewType` / `name` / `groupBy` / `summaries` /
///    `limit`；`FilterNode` 的 span 不参与比较；`Remove` 校验剩余视图逐项语义不变）。
///
/// # Errors
/// 上述任一项不满足、或 `edit.span` 在 `before` 上非法时返回带说明的 [`WriteBackError`]。
pub fn verify_view_doc_round_trip(
    before: &str,
    after: &str,
    edit: &TextEdit,
    expected: &ViewDocChange,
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
    let before_views = &before_config.config.views;
    let after_views = &after_config.config.views;

    let expected_count = match expected {
        ViewDocChange::Add { .. } | ViewDocChange::Duplicate { .. } => {
            before_views.len().saturating_add(1)
        }
        ViewDocChange::Remove { .. } => before_views.len().saturating_sub(1),
        _ => before_views.len(),
    };
    if after_views.len() != expected_count {
        return Err(WriteBackError::new(
            format!(
                "写回后视图数量 {}，与预期 {expected_count} 个不符",
                after_views.len()
            ),
            Some(edit.span),
        ));
    }

    match expected {
        ViewDocChange::Add {
            name,
            view_type,
            group_by,
        } => {
            let appended = after_views
                .last()
                .ok_or_else(|| WriteBackError::new("写回后缺少追加的视图", Some(edit.span)))?;
            let matches_expected = appended.view_type == *view_type
                && appended.name.as_deref() == name.as_deref()
                && appended.group_by.as_ref() == group_by.as_ref()
                && appended.limit.is_none()
                && appended.summaries.is_empty()
                && appended.order.is_empty()
                && appended.sort.is_empty()
                && appended.group_order.is_empty()
                && appended.filters.is_none();
            if !matches_expected {
                return Err(WriteBackError::new(
                    format!("写回后追加的视图语义与预期不一致：{appended:?}"),
                    Some(edit.span),
                ));
            }
        }
        ViewDocChange::Duplicate { index } => {
            let source_view = before_views.get(*index).ok_or_else(|| {
                WriteBackError::new(format!("写回前缺少 views[{index}]"), Some(edit.span))
            })?;
            let appended = after_views
                .last()
                .ok_or_else(|| WriteBackError::new("写回后缺少复制的视图", Some(edit.span)))?;
            if !same_view_semantics(source_view, appended) {
                return Err(WriteBackError::new(
                    format!("写回后追加的视图与 views[{index}] 语义不一致"),
                    Some(edit.span),
                ));
            }
        }
        ViewDocChange::Remove { index } => {
            let mut remaining = before_views
                .iter()
                .enumerate()
                .filter(|(position, _)| position != index)
                .map(|(_, view)| view);
            for (position, actual) in after_views.iter().enumerate() {
                let Some(expect) = remaining.next() else {
                    return Err(WriteBackError::new(
                        format!("写回后多出 views[{position}]"),
                        Some(edit.span),
                    ));
                };
                if !same_view_semantics(expect, actual) {
                    return Err(WriteBackError::new(
                        format!("写回后 views[{position}] 语义与预期不一致"),
                        Some(edit.span),
                    ));
                }
            }
            if remaining.next().is_some() {
                return Err(WriteBackError::new(
                    "写回后缺少视图（数量与预期不符）",
                    Some(edit.span),
                ));
            }
        }
        _ => {
            let index = expected.target_index().ok_or_else(|| {
                WriteBackError::new("字段型写回意图缺少目标视图下标", Some(edit.span))
            })?;
            let before_view = before_views.get(index).ok_or_else(|| {
                WriteBackError::new(format!("写回前缺少 views[{index}]"), Some(edit.span))
            })?;
            let after_view = after_views.get(index).ok_or_else(|| {
                WriteBackError::new(format!("写回后缺少 views[{index}]"), Some(edit.span))
            })?;
            let mut expected_view = before_view.clone();
            match expected {
                ViewDocChange::Rename { name, .. } => expected_view.name = Some(name.clone()),
                ViewDocChange::SetType { view_type, .. } => {
                    expected_view.view_type = view_type.clone();
                }
                ViewDocChange::SetGroupBy { group_by, .. } => {
                    expected_view.group_by = group_by.clone();
                }
                ViewDocChange::SetSummaries { summaries, .. } => {
                    expected_view.summaries = summaries.clone();
                }
                ViewDocChange::SetLimit { limit, .. } => expected_view.limit = *limit,
                _ => {}
            }
            if !same_view_semantics(&expected_view, after_view) {
                return Err(WriteBackError::new(
                    format!("写回后 views[{index}].{} 语义与预期不一致", expected.key()),
                    Some(edit.span),
                ));
            }
        }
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
fn deletion_edit(source: &str, full: ByteSpan, field: &str) -> Result<TextEdit, WriteBackError> {
    let bytes = source.as_bytes();
    let mut start = full.start;
    while start > 0 && bytes[start - 1] == b' ' {
        start -= 1;
    }
    if start > 0 && bytes[start - 1] != b'\n' {
        return Err(WriteBackError::new(
            format!("{field} 字段不在独立行（行首存在其它内容），无法安全整行删除"),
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

// ==================== 内部：视图文档级写回 ====================

/// 取视图（越界报错）。
fn get_view(config: &BaseConfig, index: usize) -> Result<&BaseView, WriteBackError> {
    config.views.get(index).ok_or_else(|| {
        WriteBackError::new(
            format!("视图下标越界：{index}（共 {} 个视图）", config.views.len()),
            None,
        )
    })
}

/// 结构性操作的目标视图：校验视图 / 视图项区间，并拒绝 flow-style 列表项。
fn structural_view<'a>(
    config: &'a BaseConfig,
    index: usize,
    source: &str,
) -> Result<&'a BaseView, WriteBackError> {
    let view = get_view(config, index)?;
    validate_span(source, view.span, "视图内容区间")?;
    validate_item_span(source, view)?;
    item_prefix(source, view)?;
    if is_flow_style_view(source, view) {
        return Err(WriteBackError::new(
            "flow-style 视图（`- {`）不支持视图增删 / 复制，请编辑源码",
            Some(view.item_span),
        ));
    }
    Ok(view)
}

/// 视图项区间必须完整覆盖视图 mapping 内容（`view.span`），且在源码内 / 字符边界。
fn validate_item_span(source: &str, view: &BaseView) -> Result<(), WriteBackError> {
    validate_span(source, view.item_span, "视图项区间")?;
    if view.item_span.start > view.span.start || view.item_span.end < view.span.end {
        return Err(WriteBackError::new(
            format!(
                "视图项区间 {:?} 未覆盖视图内容区间 {:?}",
                view.item_span, view.span
            ),
            Some(view.item_span),
        ));
    }
    Ok(())
}

/// 视图项的 `- ` 前缀（含行首缩进）；不是块式列表项时明确报错。
fn item_prefix<'a>(source: &'a str, view: &BaseView) -> Result<&'a str, WriteBackError> {
    let prefix = source
        .get(view.item_span.start..view.span.start)
        .ok_or_else(|| {
            WriteBackError::new(
                "视图项前缀无法切片（非 UTF-8 字符边界）",
                Some(view.item_span),
            )
        })?;
    let trimmed = prefix.trim_start();
    let Some(rest) = trimmed.strip_prefix('-') else {
        return Err(WriteBackError::new(
            "视图项不是块式列表项（未找到 `- ` 前缀），无法执行视图结构编辑",
            Some(view.item_span),
        ));
    };
    if !rest.chars().next().is_none_or(char::is_whitespace) {
        return Err(WriteBackError::new(
            "视图项不是块式列表项（`-` 后缺少空白），无法执行视图结构编辑",
            Some(view.item_span),
        ));
    }
    Ok(prefix)
}

/// 视图 mapping 是否为 flow style（`- {`）：首个 key 之前（忽略空白）紧邻 `{`。
fn is_flow_style_view(source: &str, view: &BaseView) -> bool {
    let mut index = view.span.start;
    while index > 0 {
        index -= 1;
        match source.as_bytes()[index] {
            b' ' | b'\t' | b'\r' | b'\n' => continue,
            b'{' => return true,
            _ => return false,
        }
    }
    false
}

/// 追加视图：`views` 非空时在最后一项 `item_span.end` 追加；无 `views` 键时新建 `views:` 段。
fn plan_add_view(
    config: &BaseConfig,
    name: Option<&str>,
    view_type: &ViewType,
    group_by: Option<&GroupBy>,
    source: &str,
) -> Result<TextEdit, WriteBackError> {
    if !config.views.is_empty() {
        let last_index = config.views.len() - 1;
        let last = structural_view(config, last_index, source)?;
        let prefix = item_prefix(source, last)?;
        let block = serialize_new_view(prefix, last.indent, name, view_type, group_by)?;
        let at = last.item_span.end;
        let mut replacement = String::new();
        if at > 0 && !source[..at].ends_with('\n') {
            replacement.push('\n');
        }
        replacement.push_str(&block);
        replacement.push('\n');
        return Ok(TextEdit {
            span: ByteSpan::new(at, at),
            replacement,
        });
    }

    // views 键不存在：在顶层 mapping 末尾追加 `views:` 段。
    if let Some(full) = config.views_full {
        return Err(WriteBackError::new(
            "源码已有 `views` 键但列表为空（如 `views: []`），不自动追加；请先删除该键或补齐列表",
            Some(full),
        ));
    }
    // 追加到 `config.span.end` 所在行的换行之后：行尾注释留在原行，追加段从行首开始。
    let at = line_end_inclusive(source, config.span.end);
    validate_span(source, ByteSpan::new(at, at), "配置内容区间终点")?;
    let top_indent = config.indent;
    let item_indent = top_indent + 4;
    let item_prefix = format!("{}{}- ", " ".repeat(top_indent), "  ");
    let block = serialize_new_view(&item_prefix, item_indent, name, view_type, group_by)?;
    let mut replacement = String::new();
    if at > 0 && !source[..at].ends_with('\n') {
        replacement.push('\n');
    }
    replacement.push_str(&" ".repeat(top_indent));
    replacement.push_str("views:\n");
    replacement.push_str(&block);
    replacement.push('\n');
    Ok(TextEdit {
        span: ByteSpan::new(at, at),
        replacement,
    })
}

/// 复制视图：复制 `source[item_span]` 原文追加到 `views` 末尾（保留格式 / 未知字段）。
fn plan_duplicate_view(
    config: &BaseConfig,
    index: usize,
    source: &str,
) -> Result<TextEdit, WriteBackError> {
    let source_view = structural_view(config, index, source)?;
    let last_index = config
        .views
        .len()
        .checked_sub(1)
        .ok_or_else(|| WriteBackError::new("views 为空，无法复制视图", None))?;
    let last = structural_view(config, last_index, source)?;
    let copy = source
        .get(source_view.item_span.start..source_view.item_span.end)
        .ok_or_else(|| {
            WriteBackError::new(
                "视图项区间无法切片（非 UTF-8 字符边界）",
                Some(source_view.item_span),
            )
        })?;
    let at = last.item_span.end;
    let mut replacement = String::new();
    if at > 0 && !source[..at].ends_with('\n') {
        replacement.push('\n');
    }
    replacement.push_str(copy);
    Ok(TextEdit {
        span: ByteSpan::new(at, at),
        replacement,
    })
}

/// 删除视图：删除 `item_span`（含行尾换行，不留空行）；删到 0 个时把 `views` 值写成 `[]`。
fn plan_remove_view(
    config: &BaseConfig,
    index: usize,
    source: &str,
) -> Result<TextEdit, WriteBackError> {
    let view = structural_view(config, index, source)?;
    if config.views.len() > 1 {
        return Ok(TextEdit {
            span: view.item_span,
            replacement: String::new(),
        });
    }
    // 只剩一个视图：直接删 item 会留下空 `views:`（YAML null，无法重新解析），
    // 因此把整个 `views` 值替换成空列表。
    let full = config.views_full.ok_or_else(|| {
        WriteBackError::new(
            "缺少 `views` 字段整段区间，无法把视图删到 0 个",
            Some(view.item_span),
        )
    })?;
    validate_span(source, full, "views 字段整段区间")?;
    if full.start > view.item_span.start || full.end < view.span.end {
        return Err(WriteBackError::new(
            format!(
                "`views` 字段区间 {full:?} 未覆盖视图项区间 {:?}",
                view.item_span
            ),
            Some(full),
        ));
    }
    Ok(TextEdit {
        span: full,
        replacement: "views: []".to_owned(),
    })
}

/// 字段型写回：存在替换 `*_full`；缺失插入 `\n{indent}key: ...`；空值整行删除。
fn plan_doc_field(
    config: &BaseConfig,
    index: usize,
    field: &DocField<'_>,
    source: &str,
) -> Result<TextEdit, WriteBackError> {
    let view = get_view(config, index)?;
    validate_span(source, view.span, "视图内容区间")?;
    let flow = is_flow_style_view(source, view);

    let Some(full) = field.full_span(view) else {
        if field.is_deletion() {
            // 字段本来就不存在：幂等空编辑（不产生 diff）。
            let at = ByteSpan::new(view.span.end, view.span.end);
            return Ok(TextEdit {
                span: at,
                replacement: String::new(),
            });
        }
        if flow {
            return Err(WriteBackError::new(
                format!(
                    "flow-style 视图（`- {{`）不支持插入 `{}` 字段，请编辑源码",
                    field.key()
                ),
                Some(view.span),
            ));
        }
        let at = ByteSpan::new(view.span.end, view.span.end);
        let replacement = format!(
            "\n{}{}",
            " ".repeat(view.indent),
            serialize_doc_field(view.indent, field)?
        );
        return Ok(TextEdit {
            span: at,
            replacement,
        });
    };

    validate_span(source, full, "字段整段区间")?;
    if full.start < view.span.start || full.end > view.span.end {
        return Err(WriteBackError::new(
            format!(
                "{} 字段区间 {full:?} 不在视图内容区间 {:?} 内",
                field.key(),
                view.span
            ),
            Some(full),
        ));
    }
    if field.is_deletion() {
        if flow {
            return Err(WriteBackError::new(
                format!(
                    "flow-style 视图（`- {{`）不支持删除 `{}` 字段，请编辑源码",
                    field.key()
                ),
                Some(full),
            ));
        }
        return deletion_edit(source, full, field.key());
    }
    if flow && field.is_block_mapping() {
        return Err(WriteBackError::new(
            format!(
                "flow-style 视图（`- {{`）不支持写回块式 `{}` 字段，请编辑源码",
                field.key()
            ),
            Some(full),
        ));
    }
    Ok(TextEdit {
        span: full,
        replacement: serialize_doc_field(view.indent, field)?,
    })
}

/// 序列化字段正文：**首行不带缩进**（区间起点是 key 本身，行首缩进在区间外、逐字节保留），
/// 后续行使用 `indent + 2` 的**绝对**缩进。
fn serialize_doc_field(indent: usize, field: &DocField<'_>) -> Result<String, WriteBackError> {
    match field {
        DocField::Name(name) => {
            check_string("views[].name", name)?;
            Ok(format!("name: {}", quote_scalar(name)))
        }
        DocField::Type(view_type) => Ok(format!("type: {}", quote_scalar(view_type.as_str()))),
        DocField::GroupBy(Some(group_by)) => serialize_group_by(indent, group_by),
        DocField::GroupBy(None) => Err(WriteBackError::new(
            "删除 groupBy 走整行删除，不参与序列化",
            None,
        )),
        DocField::Summaries(summaries) => serialize_summaries(indent, summaries),
        DocField::Limit(Some(limit)) => Ok(format!("limit: {limit}")),
        DocField::Limit(None) => Err(WriteBackError::new(
            "删除 limit 走整行删除，不参与序列化",
            None,
        )),
    }
}

/// `groupBy:` 块（property 必填、direction 显式写出，保证 round-trip 语义确定）。
fn serialize_group_by(indent: usize, group_by: &GroupBy) -> Result<String, WriteBackError> {
    check_string("views[].groupBy.property", &group_by.property)?;
    let mut out = String::from("groupBy:");
    out.push('\n');
    out.push_str(&" ".repeat(indent + 2));
    out.push_str("property: ");
    out.push_str(&quote_scalar(&group_by.property));
    out.push('\n');
    out.push_str(&" ".repeat(indent + 2));
    out.push_str("direction: ");
    out.push_str(group_by.direction.as_str());
    Ok(out)
}

/// `summaries:` 块（属性 → 汇总表达式；空 map 由调用方走整行删除）。
fn serialize_summaries(
    indent: usize,
    summaries: &BTreeMap<String, String>,
) -> Result<String, WriteBackError> {
    if summaries.len() > MAX_CONFIG_LIST_LEN {
        return Err(WriteBackError::new(
            format!("summaries 超过 {MAX_CONFIG_LIST_LEN} 项上限"),
            None,
        ));
    }
    let mut out = String::from("summaries:");
    for (property, expression) in summaries {
        check_string("views[].summaries 属性", property)?;
        check_string("views[].summaries 表达式", expression)?;
        out.push('\n');
        out.push_str(&" ".repeat(indent + 2));
        out.push_str(&quote_scalar(property));
        out.push_str(": ");
        out.push_str(&quote_scalar(expression));
    }
    Ok(out)
}

/// 新视图的序列化块：首行带列表项前缀（`  - `），后续字段用 `indent` 绝对缩进。
fn serialize_new_view(
    prefix: &str,
    indent: usize,
    name: Option<&str>,
    view_type: &ViewType,
    group_by: Option<&GroupBy>,
) -> Result<String, WriteBackError> {
    if let Some(name) = name {
        check_string("views[].name", name)?;
    }
    let mut out = String::with_capacity(prefix.len() + 32);
    out.push_str(prefix);
    out.push_str("type: ");
    out.push_str(&quote_scalar(view_type.as_str()));
    if let Some(name) = name {
        out.push('\n');
        out.push_str(&" ".repeat(indent));
        out.push_str("name: ");
        out.push_str(&quote_scalar(name));
    }
    if let Some(group_by) = group_by {
        out.push('\n');
        out.push_str(&" ".repeat(indent));
        out.push_str(&serialize_group_by(indent, group_by)?);
    }
    Ok(out)
}

/// 包含 `position` 那一行的换行符之后（无换行时取 `source.len()`）。
fn line_end_inclusive(source: &str, position: usize) -> usize {
    let position = position.min(source.len());
    source
        .get(position..)
        .and_then(|rest| rest.find('\n'))
        .map_or(source.len(), |offset| position + offset + 1)
}

/// 配置字符串资源上限（与 `config` 解析一致）。
fn check_string(what: &str, value: &str) -> Result<(), WriteBackError> {
    if value.len() > MAX_CONFIG_STRING_BYTES {
        return Err(WriteBackError::new(
            format!("{what} 超过 {MAX_CONFIG_STRING_BYTES} 字节上限"),
            None,
        ));
    }
    Ok(())
}

/// 视图**语义**相等（忽略源码 span；`FilterNode` 的 span 只用于警告定位）。
fn same_view_semantics(left: &BaseView, right: &BaseView) -> bool {
    left.view_type == right.view_type
        && left.name == right.name
        && left.limit == right.limit
        && left.group_by == right.group_by
        && left.group_order == right.group_order
        && left.order == right.order
        && left.sort == right.sort
        && left.summaries == right.summaries
        && match (&left.filters, &right.filters) {
            (None, None) => true,
            (Some(left), Some(right)) => same_filter_semantics(left, right),
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::TextEdit;
    use super::{
        apply_edit, plan_view_change, plan_view_doc_change, same_filter_semantics,
        verify_round_trip, verify_view_doc_round_trip, ViewChange, ViewDocChange, WriteBackError,
    };
    use crate::config::{
        parse_base_config, BaseConfig, ByteSpan, FilterNode, GroupBy, SortDirection, SortSpec,
        ViewType,
    };
    use std::collections::BTreeMap;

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

    // ==================== 视图文档级写回（M4） ====================

    fn group_by(property: &str, direction: SortDirection) -> GroupBy {
        GroupBy {
            property: property.to_owned(),
            direction,
        }
    }

    fn summaries(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    /// 计算计划 → 施加编辑（断言区间外字节一致）→ 过门禁，返回写回后的正文。
    fn apply_and_verify_doc(source: &str, change: &ViewDocChange) -> String {
        let config = parse(source);
        let plan = plan_view_doc_change(&config, change, source).expect("写回计划");
        let after = apply_and_check_bytes(source, &plan.edit);
        verify_view_doc_round_trip(source, &after, &plan.edit, change).expect("round-trip 门禁");
        after
    }

    #[test]
    fn add_view_appends_block_item_after_last_view() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: First\n",
            "  - type: cards\n",
            "    name: Second\n",
            "    limit: 5\n",
        );
        let change = ViewDocChange::Add {
            name: Some("Third".to_owned()),
            view_type: ViewType::List,
            group_by: Some(group_by("note.status", SortDirection::Desc)),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    name: First\n",
                "  - type: cards\n",
                "    name: Second\n",
                "    limit: 5\n",
                "  - type: list\n",
                "    name: Third\n",
                "    groupBy:\n",
                "      property: note.status\n",
                "      direction: DESC\n",
            )
        );
        let reparsed = parse(&after);
        assert_eq!(reparsed.views.len(), 3);
        assert_eq!(reparsed.views[2].view_type, ViewType::List);
        assert_eq!(reparsed.views[2].name.as_deref(), Some("Third"));
        let group = reparsed.views[2].group_by.as_ref().expect("groupBy");
        assert_eq!(group.property, "note.status");
        assert_eq!(group.direction, SortDirection::Desc);
    }

    #[test]
    fn add_view_to_empty_source_creates_views_key() {
        let change = ViewDocChange::Add {
            name: None,
            view_type: ViewType::Table,
            group_by: None,
        };
        let after = apply_and_verify_doc("", &change);
        assert_eq!(after, "views:\n  - type: table\n");
        assert_eq!(parse(&after).views.len(), 1);
    }

    #[test]
    fn add_view_after_other_top_level_keys() {
        let source = "filters: 'note.price > 10'\n";
        let change = ViewDocChange::Add {
            name: Some("New".to_owned()),
            view_type: ViewType::Table,
            group_by: None,
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            "filters: 'note.price > 10'\nviews:\n  - type: table\n    name: New\n"
        );
        let reparsed = parse(&after);
        assert_eq!(reparsed.views.len(), 1);
        assert!(reparsed.filters.is_some(), "其它顶层字段必须保留");
    }

    #[test]
    fn add_view_rejects_existing_empty_views_key() {
        let source = "views: []\n";
        let config = parse(source);
        let change = ViewDocChange::Add {
            name: None,
            view_type: ViewType::Table,
            group_by: None,
        };
        let error =
            plan_view_doc_change(&config, &change, source).expect_err("空 views 键必须报错");
        assert!(error.message.contains("views"), "{}", error.message);
        assert!(error.span.is_some(), "错误必须带 span");
    }

    #[test]
    fn add_view_rejects_flow_style_last_item() {
        let source = "views:\n  - {type: table, name: A}\n";
        let config = parse(source);
        let change = ViewDocChange::Add {
            name: None,
            view_type: ViewType::Cards,
            group_by: None,
        };
        let error = plan_view_doc_change(&config, &change, source).expect_err("flow 必须报错");
        assert!(error.message.contains("flow-style"), "{}", error.message);
        assert!(error.span.is_some());
    }

    #[test]
    fn duplicate_view_copies_original_text_verbatim() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: A\n",
            "    render_policy: pending\n",
            "  - type: cards\n",
            "    name: B\n",
        );
        let change = ViewDocChange::Duplicate { index: 0 };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    name: A\n",
                "    render_policy: pending\n",
                "  - type: cards\n",
                "    name: B\n",
                "  - type: table\n",
                "    name: A\n",
                "    render_policy: pending\n",
            ),
            "复制必须逐字节保留原文（含未知字段）"
        );
        assert_eq!(after.matches("render_policy: pending").count(), 2);
        let reparsed = parse(&after);
        assert_eq!(reparsed.views.len(), 3);
        assert_eq!(reparsed.views[2].view_type, ViewType::Table);
        assert_eq!(reparsed.views[2].name.as_deref(), Some("A"));
    }

    #[test]
    fn duplicate_last_view_appends_after_itself() {
        let source = "views:\n  - type: table\n    name: A\n";
        let change = ViewDocChange::Duplicate { index: 0 };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    name: A\n",
                "  - type: table\n",
                "    name: A\n",
            )
        );
    }

    #[test]
    fn remove_first_view_leaves_no_blank_line() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: A\n",
            "  - type: cards\n",
            "    name: B\n",
        );
        let change = ViewDocChange::Remove { index: 0 };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(after, "views:\n  - type: cards\n    name: B\n");
        assert!(!after.contains("\n\n"), "删除后不得留空行");
    }

    #[test]
    fn remove_middle_view_keeps_neighbours() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: A\n",
            "  - type: cards\n",
            "    name: B\n",
            "  - type: list\n",
            "    name: C\n",
        );
        let change = ViewDocChange::Remove { index: 1 };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    name: A\n",
                "  - type: list\n",
                "    name: C\n",
            )
        );
        assert!(!after.contains("\n\n"));
    }

    #[test]
    fn remove_last_view_keeps_earlier_views() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: A\n",
            "  - type: cards\n",
            "    name: B\n",
        );
        let change = ViewDocChange::Remove { index: 1 };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(after, "views:\n  - type: table\n    name: A\n");
        assert!(!after.contains("\n\n"));
    }

    #[test]
    fn remove_only_view_writes_empty_sequence() {
        let source = "views:\n  - type: table\n    name: A\n";
        let change = ViewDocChange::Remove { index: 0 };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(after, "views: []\n", "删到 0 个视图必须写成合法空列表");
        assert!(parse(&after).views.is_empty());
    }

    #[test]
    fn remove_view_out_of_range_is_error() {
        let source = "views:\n  - type: table\n";
        let config = parse(source);
        let error = plan_view_doc_change(&config, &ViewDocChange::Remove { index: 3 }, source)
            .expect_err("越界必须报错");
        assert!(error.message.contains("越界"), "{}", error.message);
        assert!(error.span.is_none());
    }

    #[test]
    fn remove_flow_style_view_is_rejected() {
        let source = "views:\n  - {type: table}\n  - type: cards\n";
        let config = parse(source);
        let error = plan_view_doc_change(&config, &ViewDocChange::Remove { index: 0 }, source)
            .expect_err("flow-style 结构操作必须报错");
        assert!(error.message.contains("flow-style"), "{}", error.message);
    }

    #[test]
    fn rename_existing_view_preserves_trailing_comment() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: \"Books\"  # 目录注释\n",
            "    limit: 5\n",
        );
        let change = ViewDocChange::Rename {
            index: 0,
            name: "新名字".to_owned(),
        };
        let after = apply_and_verify_doc(source, &change);
        assert!(
            after.contains("name: '新名字'  # 目录注释"),
            "注释必须逐字节保留：\n{after}"
        );
        assert_eq!(parse(&after).views[0].name.as_deref(), Some("新名字"));
    }

    #[test]
    fn rename_missing_name_inserts_field() {
        let source = "views:\n  - type: table\n    limit: 5\n";
        let change = ViewDocChange::Rename {
            index: 0,
            name: "New".to_owned(),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            "views:\n  - type: table\n    limit: 5\n    name: New\n"
        );
    }

    #[test]
    fn rename_flow_style_scalar_replaces_inline() {
        let source = "views:\n  - {type: table, name: A}\n";
        let change = ViewDocChange::Rename {
            index: 0,
            name: "B".to_owned(),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(after, "views:\n  - {type: table, name: B}\n");
    }

    #[test]
    fn set_type_replaces_existing_type() {
        let source = "views:\n  - type: table\n    name: A\n";
        let change = ViewDocChange::SetType {
            index: 0,
            view_type: ViewType::Cards,
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(after, "views:\n  - type: cards\n    name: A\n");
    }

    #[test]
    fn set_group_by_replaces_existing_block() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    groupBy:\n",
            "      property: note.status\n",
            "      direction: ASC\n",
            "    limit: 5\n",
        );
        let change = ViewDocChange::SetGroupBy {
            index: 0,
            group_by: Some(group_by("note.category", SortDirection::Desc)),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    groupBy:\n",
                "      property: note.category\n",
                "      direction: DESC\n",
                "    limit: 5\n",
            )
        );
    }

    #[test]
    fn set_group_by_missing_inserts_block() {
        let source = "views:\n  - type: table\n    limit: 5\n";
        let change = ViewDocChange::SetGroupBy {
            index: 0,
            group_by: Some(group_by("note.x", SortDirection::Asc)),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    limit: 5\n",
                "    groupBy:\n",
                "      property: note.x\n",
                "      direction: ASC\n",
            )
        );
    }

    #[test]
    fn set_group_by_none_deletes_whole_block() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    name: A\n",
            "    groupBy:\n",
            "      property: note.x\n",
            "      direction: DESC\n",
            "    limit: 5\n",
        );
        let change = ViewDocChange::SetGroupBy {
            index: 0,
            group_by: None,
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    name: A\n",
                "    limit: 5\n",
            ),
            "删除 groupBy 必须整段删除且不留空行"
        );
        assert!(!after.contains("\n\n"));
    }

    #[test]
    fn set_group_by_none_missing_is_noop() {
        let source = "views:\n  - type: table\n    name: A\n";
        let change = ViewDocChange::SetGroupBy {
            index: 0,
            group_by: None,
        };
        let config = parse(source);
        let plan = plan_view_doc_change(&config, &change, source).expect("计划");
        assert!(plan.edit.span.is_empty());
        assert_eq!(plan.edit.replacement, "");
        assert_eq!(
            apply_edit(source, &plan.edit).expect("施加"),
            source,
            "字段本来缺失时必须幂等"
        );
        verify_view_doc_round_trip(source, source, &plan.edit, &change).expect("幂等门禁");
    }

    #[test]
    fn set_summaries_replaces_existing_block() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    summaries:\n",
            "      formula.ppu: Average\n",
            "    limit: 5\n",
        );
        let change = ViewDocChange::SetSummaries {
            index: 0,
            summaries: summaries(&[("formula.ppu", "Sum"), ("note.price", "Average")]),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    summaries:\n",
                "      formula.ppu: Sum\n",
                "      note.price: Average\n",
                "    limit: 5\n",
            )
        );
        let reparsed = parse(&after);
        assert_eq!(
            reparsed.views[0]
                .summaries
                .get("formula.ppu")
                .map(String::as_str),
            Some("Sum")
        );
        assert_eq!(reparsed.views[0].limit, Some(5));
    }

    #[test]
    fn set_summaries_missing_inserts_block() {
        let source = "views:\n  - type: table\n    limit: 5\n";
        let change = ViewDocChange::SetSummaries {
            index: 0,
            summaries: summaries(&[("formula.ppu", "Average")]),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!(
                "views:\n",
                "  - type: table\n",
                "    limit: 5\n",
                "    summaries:\n",
                "      formula.ppu: Average\n",
            )
        );
    }

    #[test]
    fn set_summaries_empty_deletes_whole_block() {
        let source = concat!(
            "views:\n",
            "  - type: table\n",
            "    summaries:\n",
            "      a: Average\n",
            "    limit: 5\n",
        );
        let change = ViewDocChange::SetSummaries {
            index: 0,
            summaries: BTreeMap::new(),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            concat!("views:\n", "  - type: table\n", "    limit: 5\n",)
        );
        assert!(!after.contains("\n\n"));
    }

    #[test]
    fn set_limit_replaces_existing_value() {
        let source = "views:\n  - type: table\n    limit: 10\n";
        let change = ViewDocChange::SetLimit {
            index: 0,
            limit: Some(20),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(after, "views:\n  - type: table\n    limit: 20\n");
    }

    #[test]
    fn set_limit_missing_inserts_field() {
        let source = "views:\n  - type: table\n    name: A\n";
        let change = ViewDocChange::SetLimit {
            index: 0,
            limit: Some(7),
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(
            after,
            "views:\n  - type: table\n    name: A\n    limit: 7\n"
        );
    }

    #[test]
    fn set_limit_none_deletes_field() {
        let source = "views:\n  - type: table\n    limit: 5\n    name: A\n";
        let change = ViewDocChange::SetLimit {
            index: 0,
            limit: None,
        };
        let after = apply_and_verify_doc(source, &change);
        assert_eq!(after, "views:\n  - type: table\n    name: A\n");
    }

    #[test]
    fn field_change_out_of_range_is_error() {
        let source = "views:\n  - type: table\n";
        let config = parse(source);
        let change = ViewDocChange::SetLimit {
            index: 5,
            limit: Some(1),
        };
        let error = plan_view_doc_change(&config, &change, source).expect_err("越界必须报错");
        assert!(error.message.contains("越界"), "{}", error.message);
    }

    #[test]
    fn field_insert_is_rejected_on_flow_style_view() {
        let source = "views:\n  - {type: table}\n";
        let config = parse(source);
        let change = ViewDocChange::SetLimit {
            index: 0,
            limit: Some(5),
        };
        let error = plan_view_doc_change(&config, &change, source)
            .expect_err("flow-style 插入字段必须报错");
        assert!(error.message.contains("flow-style"), "{}", error.message);
    }

    #[test]
    fn chinese_and_emoji_offsets_are_char_boundary_safe_for_doc_change() {
        let source = concat!(
            "# 中文注释 😀\n",
            "views:\n",
            "  - type: table\n",
            "    name: \"盘点 📚\"\n",
        );
        let change = ViewDocChange::Add {
            name: Some("新视图 🎉".to_owned()),
            view_type: ViewType::Cards,
            group_by: Some(group_by("note.标签", SortDirection::Asc)),
        };
        let after = apply_and_verify_doc(source, &change);
        assert!(after.contains("😀") && after.contains("📚") && after.contains("🎉"));
        let reparsed = parse(&after);
        assert_eq!(reparsed.views.len(), 2);
        assert_eq!(reparsed.views[1].name.as_deref(), Some("新视图 🎉"));
        assert_eq!(
            reparsed.views[1]
                .group_by
                .as_ref()
                .map(|group| group.property.as_str()),
            Some("note.标签")
        );

        let rename = ViewDocChange::Rename {
            index: 0,
            name: "重命名 🎯".to_owned(),
        };
        let after_rename = apply_and_verify_doc(&after, &rename);
        assert_eq!(
            parse(&after_rename).views[0].name.as_deref(),
            Some("重命名 🎯")
        );
    }

    #[test]
    fn verify_view_doc_round_trip_rejects_tampered_after() {
        let source = "views:\n  - type: table\n    name: A\n    limit: 5\n";
        let config = parse(source);
        let change = ViewDocChange::Rename {
            index: 0,
            name: "B".to_owned(),
        };
        let plan = plan_view_doc_change(&config, &change, source).expect("计划");
        let after = apply_edit(source, &plan.edit).expect("施加");
        verify_view_doc_round_trip(source, &after, &plan.edit, &change)
            .expect("正确计划应通过门禁");

        // 语义不符
        let wrong = ViewDocChange::Rename {
            index: 0,
            name: "C".to_owned(),
        };
        let error = verify_view_doc_round_trip(source, &after, &plan.edit, &wrong)
            .expect_err("语义不符必须报错");
        assert!(error.message.contains("语义"), "{}", error.message);
        assert!(error.span.is_some());

        // 区间外字节被改动（长度不变）
        let mut changed = after.clone();
        changed.replace_range(0..1, "X");
        let error = verify_view_doc_round_trip(source, &changed, &plan.edit, &change)
            .expect_err("区间外改动必须报错");
        assert!(error.message.contains("之前"), "{}", error.message);

        // 写回后无法重新解析
        let bad_edit = TextEdit {
            span: plan.edit.span,
            replacement: "name: '[".to_owned(),
        };
        let bad_after = apply_edit(source, &bad_edit).expect("施加");
        let error = verify_view_doc_round_trip(source, &bad_after, &bad_edit, &change)
            .expect_err("解析失败必须报错");
        assert!(error.message.contains("解析"), "{}", error.message);
    }

    #[test]
    fn doc_change_rejects_out_of_range_spans() {
        let source = concat!("views:\n", "  - type: table\n", "    name: A\n",);
        let mut config = parse(source);
        let change = ViewDocChange::SetLimit {
            index: 0,
            limit: Some(1),
        };

        // 视图内容区间越界
        config.views[0].span = ByteSpan::new(0, source.len() + 10);
        let error = plan_view_doc_change(&config, &change, source).expect_err("越界必须报错");
        assert!(error.message.contains("越界"), "{}", error.message);

        // 视图项区间未覆盖视图内容（结构性操作才需要 item 区间）
        let mut config = parse(source);
        config.views[0].item_span = ByteSpan::new(config.views[0].span.start + 1, source.len());
        let error = plan_view_doc_change(&config, &ViewDocChange::Remove { index: 0 }, source)
            .expect_err("item 区间错误必须报错");
        assert!(error.message.contains("视图项区间"), "{}", error.message);

        // 字段整段区间不在视图区间内
        let mut config = parse(source);
        config.views[0].field_spans.limit_full = Some(ByteSpan::new(0, 3));
        let error = plan_view_doc_change(&config, &change, source).expect_err("字段越界必须报错");
        assert!(error.message.contains("视图内容区间"), "{}", error.message);
    }

    #[test]
    fn error_display_uses_message() {
        let error = WriteBackError::new("示例错误", Some(ByteSpan::new(1, 2)));
        assert_eq!(error.to_string(), "示例错误");
        assert_eq!(error.span, Some(ByteSpan::new(1, 2)));
    }
}
