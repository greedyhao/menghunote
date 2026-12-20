//! `.base` 视图渲染（ADR 0027 §6.3-D / §6.3-B）。
//!
//! # 职责
//!
//! 把 [`BaseDocument`]（纯 Rust 状态机）投影成 Obsidian Bases 风格的 GPUI 视图：
//!
//! - **工具条第一行**（`base-toolbar`）：视图选择器（`base-view-selector`，`视图 N ⌄` /
//!   当前视图名）、结果计数（`base-result-count`，`N 个结果`）、右侧动作
//!   （排序 / 分组 / 筛选 / 属性 / 搜索 / 新建）；
//! - **内联面板**（工具条下方，同一时间只开一个）：View（**视图下拉**：搜索 + 视图列表 +
//!   「＋ 添加视图」4 种布局 + 「编辑源码」；当前项右侧 `›` 进入**配置视图**子页面：
//!   名称 / 布局 / 行高 / ⋮ 菜单）、
//!   Sort（当前排序：属性 + 方向切换 + 删除；添加输入；清除）、Group（`groupBy` 只读 +
//!   「分组编辑请用源码模式」）、Filter（**结构化构建器**：组合器 + 条件行
//!   「属性 → 操作符 → 值」+ 「＋ 添加筛选器」；属性弹层带搜索与文件/笔记属性/公式分组，
//!   列表有界可滚动；值按属性给候选（笔记标题/路径/文件夹/扩展名/标签/链接）的选择器，
//!   无候选或选「手动输入…」时走 `RenameInput`；
//!   现有手写筛选全部可解析时转成条件行，否则保持只读 chips + 「编辑源码」提示）、
//!   Properties（列顺序 ↑/↓/× + 添加属性输入）、Search（输入框 + 清除，客户端过滤）；
//! - **表格**：表头（`ⓘ` 信息图标 + 列展示名 + 排序箭头 `↑`/`↓`/`⌄`，点击
//!   `cycle_sort`）、分组段（`groupBy` 键 + 行）、行（文件名强调色）、汇总行；
//! - **错误条**（`base-error`）：配置解析失败时显示消息 + `span.start..end` 字节区间定位，
//!   并提供「编辑源码」入口（源码视图 + 错误条，不丢内容）；
//! - **空态**（`base-empty`）：无 views / kanban 暂未实现 / 不支持的视图类型 / 无匹配行 /
//!   搜索无命中；
//! - **警告条**（`base-warnings`）：配置警告（U-08 并存等）逐条展示。
//!
//! # 与 shell 的分工（§6.3-B）
//!
//! 本视图**只发事件、不写库**：表头排序 / 排序面板 / 筛选增删 / 列顺序 / 视图切换 /
//! 打开笔记 / 模式切换 / 新建笔记全部通过 [`BaseEvent`] 交给宿主（`AppShell`）。
//! 写回的正文快照校验、最小文本区间替换（`writeback::plan_view_change`）与一次
//! 撤销组都在宿主完成；视图只提供目标变更，**不自己拼 YAML、
//! 不直接改正文**。
//!
//! 搜索是**客户端临时过滤**（`set_search` 只改视图状态，不发写回事件）；分组（`groupBy`）
//! v1 只读（写回 API 未覆盖该字段），面板提示「编辑源码」。
//!
//! # 源码模式
//!
//! [`BaseMode::Source`] 下**只渲染工具条**（表格不渲染，由 shell 在下面叠普通
//! `EditorView`）；解析失败同样不渲染表格（错误条 + 源码编辑器），保证「不丢内容、
//! 不静默按空配置渲染」。
//!
//! # 主题与 i18n
//!
//! 颜色一律从 [`crate::theme`] 的语义 token 取（禁止硬编码）；固定文案走
//! `menghunote_i18n::t(msg::bases::...)`，动态数据（视图名 / 列名 / 错误原文 /
//! 视图 type 原文）**不翻译**。
//!
//! # 测试 selector（headless 断言用）
//!
//! `base-view` / `base-toolbar` / `base-view-selector` / `base-result-count` /
//! `base-action-{sort,group,filter,properties,search,new-note}` /
//! `base-panel-{view,sort,group,filter,properties,search}` / `base-tab-{i}` /
//! `base-view-search` / `base-view-config-open` / `base-view-add` /
//! `base-view-add-{table,cards,list,kanban}` / `base-view-config` /
//! `base-view-config-back` / `base-view-config-menu` / `base-view-config-close` /
//! `base-view-layout` / `base-view-layout-{type}` / `base-view-row-height` /
//! `base-view-row-height-{low,medium,high}` / `base-view-menu-default` /
//! `base-view-menu-duplicate` / `base-view-menu-delete` /
//! `base-view-rename` / `base-view-rename-input` / `base-view-rename-error` /
//! `base-sort-row-{property}` / `base-sort-direction-{property}` /
//! `base-sort-remove-{property}` / `base-sort-add` / `base-sort-input` / `base-sort-clear` /
//! `base-order-row-{index}` / `base-order-up-{index}` / `base-order-down-{index}` /
//! `base-order-remove-{index}` / `base-order-add` / `base-order-input` /
//! `base-search-input` / `base-search-clear` / `base-header-row` / `base-header-{expr}` /
//! `base-header-info-{expr}` / `base-row-{i}` / `base-cards` / `base-card-{i}` /
//! `base-list` / `base-list-row-{i}` / `base-group-{key}` / `base-summary-row` /
//! `base-summary-{column}` / `base-source-toggle` / `base-error` / `base-warnings` /
//! `base-warning-{i}` / `base-empty` / `base-filter-chip-{i}` /
//! `base-filter-chip-remove-{i}` / `base-filter-add` / `base-filters-read-only` /
//! `base-filter-combinator` / `base-filter-condition-{i}` /
//! `base-filter-property-{i}` / `base-filter-operator-{i}` / `base-filter-value-{i}` /
//! `base-filter-remove-{i}` / `base-filter-property-picker` /
//! `base-filter-property-search` / `base-filter-property-option-{expr}` /
//! `base-filter-operator-option-{op}` / `base-filter-value-picker` /
//! `base-filter-value-search` / `base-filter-value-option-{value}` /
//! `base-filter-value-manual`。

use gpui::prelude::*;
use gpui::ClickEvent;
use gpui::{
    anchored, div, point, px, AnyElement, Context, Entity, EventEmitter, IntoElement, MouseButton,
    MouseDownEvent, Point, Render, SharedString, Subscription, Window,
};
use menghunote_bases_core::eval::display_value;
use menghunote_bases_core::Value;
use menghunote_bases_query::{
    ByteSpan, Column, FilterNode, GroupBy, SortDirection, SortSpec, TableResult, ViewChange,
    ViewDocChange, ViewType,
};
use menghunote_i18n::{msg, t, t_with};

use super::column_menu::{
    column_menu_items, summary_choices, ColumnMenuItem, ColumnMenuState, SummaryChoice,
};
use super::filter_tree::{FilterCombinator as TreeCombinator, FilterTree, FilterTreeError};
use super::model::{BaseDocument, BaseMode};
use super::property_values::{normalize_value, PropertyValueKind};
use super::table_ui::{reorder_order, ColumnWidths, GroupCollapse};
use super::view_manage::{ViewTypeOption, MAX_VIEW_NAME_CHARS};
use crate::sidebar_rename::{RenameEvent, RenameInput};

/// 工具条展开的内联面板（同一时间只开一个；再点同一动作收起）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasePanel {
    /// 视图选择（视图列表 + 「编辑源码」）。
    View,
    /// 排序（当前排序列表 + 添加输入 + 清除）。
    Sort,
    /// 分组（`groupBy` 只读展示 + 「编辑源码」提示）。
    Group,
    /// 筛选（结构化构建器：属性 / 操作符 / 值选择器 + 添加条件；只读形态显示提示）。
    Filter,
    /// 属性（列顺序 ↑/↓/× + 添加属性输入）。
    Properties,
    /// 搜索（客户端临时过滤，不写回）。
    Search,
}

/// 视图行高（**会话内 UI 状态**，不写回 `.base`）。
///
/// 只作用于表格行与列表行；看板卡片 / 卡片视图不受影响。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowHeight {
    /// 低（24 逻辑像素，默认）。
    #[default]
    Low,
    /// 中（32 逻辑像素）。
    Medium,
    /// 高（40 逻辑像素）。
    High,
}

/// 嵌入视图未注入 / 高度未知时的占位高度（也是嵌入内容的最高高度）。
///
/// 普通笔记里的 `.base` 块按内容收缩（见 [`BaseView::embedded_height`]）；
/// 超过这个高度时表格主体在嵌入视图内部滚动，避免把正文行撑得过高。
pub const EMBED_HEIGHT_MAX: f32 = 360.0;
/// 嵌入视图的最小高度（工具条 + 至少两行可见区域/空态）。
pub const EMBED_HEIGHT_MIN: f32 = 96.0;
/// 嵌入视图工具条高度：按钮 24 + 上下 `py_1`（4 + 4）+ 底边框 1。
const EMBED_TOOLBAR_HEIGHT: f32 = 33.0;
/// 表头行高度：正文行高 22 + 上下 `py_1`（4 + 4）+ 底边框 1。
const EMBED_HEADER_HEIGHT: f32 = 31.0;
/// 分组标题 / 汇总行高度（与表头同一套文字行高与内边距）。
const EMBED_ROW_CHROME_HEIGHT: f32 = 31.0;

impl RowHeight {
    /// 下拉顺序（低 → 中 → 高）。
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// 稳定标识（`base-view-row-height-{id}` 的后缀；不随语言变化）。
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    /// 行高（逻辑像素）：低 24 / 中 32 / 高 40。
    #[must_use]
    pub const fn height(self) -> f32 {
        match self {
            Self::Low => 24.0,
            Self::Medium => 32.0,
            Self::High => 40.0,
        }
    }

    /// 当前语言标签（低 / 中 / 高）。
    #[must_use]
    pub fn label(self) -> String {
        t(match self {
            Self::Low => msg::bases::VIEW_ROW_HEIGHT_LOW,
            Self::Medium => msg::bases::VIEW_ROW_HEIGHT_MEDIUM,
            Self::High => msg::bases::VIEW_ROW_HEIGHT_HIGH,
        })
    }
}

/// 视图事件（宿主 `AppShell` 消费；视图本身不写库）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaseEvent {
    /// 切换表格 / 源码模式（`SetMode(Source)` 后由 shell 叠编辑器）。
    SetMode(BaseMode),
    /// 切换视图 tab（越界不发事件）。
    SwitchView(usize),
    /// 点击行：打开对应笔记（宿主负责历史栈）。
    OpenNote {
        /// 目标笔记 ID。
        note_id: String,
    },
    /// 视图调整写回（§6.3-B）：`sort` / `filters` / `order` 的最小文本区间替换。
    WriteBack {
        /// 目标字段变更。
        change: ViewChange,
    },
    /// 视图管理 / 配置写回：新增/删除/复制/重命名/类型/groupBy/summaries/limit。
    WriteBackDoc {
        /// 结构化变更。
        change: ViewDocChange,
    },
    /// kanban 卡片拖到另一列：把目标笔记的 `groupBy` 属性改成 `value`（宿主写 frontmatter）。
    MoveCard {
        /// 目标笔记 ID。
        note_id: String,
        /// frontmatter 属性 key（`note.` 前缀已去掉）。
        property: String,
        /// 目标列对应的 YAML 标量文本（已按类型加引号/转义）。
        value: String,
        /// 目标列展示键（提示文案用）。
        target: String,
    },
    /// 「＋ 新建」：走宿主的笔记创建路径（视图不建库）。
    NewNote,
    /// 重新读取行源并重载（外部修改 / 写回冲突后）。
    Refresh,
    /// 嵌入视图的「编辑源码」按钮：宿主把对象切到源码模式（普通 `.base` 页面不显示）。
    EditSourceRequested,
}

/// kanban 拖拽载荷（卡片 → 另一列）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KanbanDrag {
    /// 被拖的笔记 ID。
    pub note_id: String,
    /// 卡片标题（拖拽 ghost 显示用）。
    pub title: String,
}

impl Render for KanbanDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "base-kanban-drag-ghost".to_string())
            .px_2()
            .py_1()
            .rounded_sm()
            .border(px(1.0))
            .border_color(crate::theme::current_theme().border)
            .bg(crate::theme::current_theme().surface_muted)
            .text_size(px(12.0))
            .text_color(crate::theme::current_theme().text)
            .child(SharedString::from(self.title.clone()))
    }
}

/// 筛选操作符（Obsidian Bases 风格，12 种）。
///
/// 与 [`FilterCondition`] 一起构成**结构化构建器**：操作符决定生成的表达式形态，
/// [`FilterOperator::IsEmpty`] / [`FilterOperator::IsNotEmpty`] 不需要值（隐藏值输入）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterOperator {
    /// 等于（`prop == v`）。
    Is,
    /// 不等于（`prop != v`）。
    IsNot,
    /// 包含子串（`prop.contains(v)`）。
    Contains,
    /// 不包含子串（`!prop.contains(v)`）。
    DoesNotContain,
    /// 以值开头（`prop.startsWith(v)`）。
    StartsWith,
    /// 以值结尾（`prop.endsWith(v)`）。
    EndsWith,
    /// 大于（`prop > v`）。
    Greater,
    /// 小于（`prop < v`）。
    Less,
    /// 大于或等于（`prop >= v`）。
    GreaterOrEqual,
    /// 小于或等于（`prop <= v`）。
    LessOrEqual,
    /// 为空（`prop == null`）。
    IsEmpty,
    /// 不为空（`prop != null`）。
    IsNotEmpty,
}

impl FilterOperator {
    /// 全部操作符（操作符弹层顺序）。
    pub const ALL: [Self; 12] = [
        Self::Is,
        Self::IsNot,
        Self::Contains,
        Self::DoesNotContain,
        Self::StartsWith,
        Self::EndsWith,
        Self::Greater,
        Self::Less,
        Self::GreaterOrEqual,
        Self::LessOrEqual,
        Self::IsEmpty,
        Self::IsNotEmpty,
    ];

    /// 稳定标识（`base-filter-operator-option-{id}` 的后缀；不随语言变化）。
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Is => "is",
            Self::IsNot => "is_not",
            Self::Contains => "contains",
            Self::DoesNotContain => "does_not_contain",
            Self::StartsWith => "starts_with",
            Self::EndsWith => "ends_with",
            Self::Greater => "greater",
            Self::Less => "less",
            Self::GreaterOrEqual => "greater_or_equal",
            Self::LessOrEqual => "less_or_equal",
            Self::IsEmpty => "is_empty",
            Self::IsNotEmpty => "is_not_empty",
        }
    }

    /// 是否需要值输入（空值判定两个操作符不需要）。
    #[must_use]
    pub const fn needs_value(self) -> bool {
        !matches!(self, Self::IsEmpty | Self::IsNotEmpty)
    }

    /// 当前语言的操作符标签。
    #[must_use]
    pub fn label(self) -> String {
        t(match self {
            Self::Is => msg::bases::OPERATOR_IS,
            Self::IsNot => msg::bases::OPERATOR_IS_NOT,
            Self::Contains => msg::bases::OPERATOR_CONTAINS,
            Self::DoesNotContain => msg::bases::OPERATOR_DOES_NOT_CONTAIN,
            Self::StartsWith => msg::bases::OPERATOR_STARTS_WITH,
            Self::EndsWith => msg::bases::OPERATOR_ENDS_WITH,
            Self::Greater => msg::bases::OPERATOR_GREATER,
            Self::Less => msg::bases::OPERATOR_LESS,
            Self::GreaterOrEqual => msg::bases::OPERATOR_GREATER_OR_EQUAL,
            Self::LessOrEqual => msg::bases::OPERATOR_LESS_OR_EQUAL,
            Self::IsEmpty => msg::bases::OPERATOR_IS_EMPTY,
            Self::IsNotEmpty => msg::bases::OPERATOR_IS_NOT_EMPTY,
        })
    }
}

/// 筛选条件组合器（Obsidian Bases「满足以下所有/任一/均不成立」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterCombinator {
    /// 全部为真（`and`）。
    #[default]
    All,
    /// 任一为真（`or`）。
    Any,
    /// 全部为假（`not`）。
    None,
}

impl FilterCombinator {
    /// 下一个组合器（`All → Any → None → All`，组合器行点击循环）。
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::Any,
            Self::Any => Self::None,
            Self::None => Self::All,
        }
    }

    /// 当前语言的组合器标签。
    #[must_use]
    pub fn label(self) -> String {
        t(match self {
            Self::All => msg::bases::COMBINATOR_ALL,
            Self::Any => msg::bases::COMBINATOR_ANY,
            Self::None => msg::bases::COMBINATOR_NONE,
        })
    }

    /// 映射到嵌套筛选组模型（展示层 → 树模型）。
    const fn to_tree(self) -> TreeCombinator {
        match self {
            Self::All => TreeCombinator::All,
            Self::Any => TreeCombinator::Any,
            Self::None => TreeCombinator::None,
        }
    }

    /// 映射到嵌套筛选组模型（树模型 → 展示层）。
    const fn from_tree(combinator: TreeCombinator) -> Self {
        match combinator {
            TreeCombinator::All => Self::All,
            TreeCombinator::Any => Self::Any,
            TreeCombinator::None => Self::None,
        }
    }

    /// 从查询层组节点读取组合器；条件语句返回 `None`。
    fn from_filter_node(node: &FilterNode) -> Option<Self> {
        match node {
            FilterNode::And { .. } => Some(Self::All),
            FilterNode::Or { .. } => Some(Self::Any),
            FilterNode::Not { .. } => Some(Self::None),
            FilterNode::Stmt { .. } => None,
        }
    }
}

/// 一条结构化筛选条件：`属性 操作符 值`。
///
/// 表达式由 [`FilterCondition::expression`] 生成（值按需加引号 / 转义），写回时作为
/// `FilterNode::Stmt` 的源码；只读形态（现有筛选不可解析）不使用本类型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterCondition {
    /// 属性表达式（`file.name` / `note.价格` / `formula.总价` 等）。
    pub property: String,
    /// 操作符。
    pub operator: FilterOperator,
    /// 值（空值判定操作符不使用）。
    pub value: String,
}

impl FilterCondition {
    /// 生成写回用的筛选语句（`FilterNode::Stmt` 源码）。
    ///
    /// 值按需加引号：空串 `""`、`true` / `false` / `null` 原样、数字原样、其余用双引号并
    /// 转义 `"` / `\` / 控制字符；空值判定操作符统一生成 `== null` / `!= null`。
    #[must_use]
    pub fn expression(&self) -> String {
        let property = self.property.trim();
        let value = format_filter_value(&self.value);
        match self.operator {
            FilterOperator::Is => format!("{property} == {value}"),
            FilterOperator::IsNot => format!("{property} != {value}"),
            FilterOperator::Contains => format!("{property}.contains({value})"),
            FilterOperator::DoesNotContain => format!("!{property}.contains({value})"),
            FilterOperator::StartsWith => format!("{property}.startsWith({value})"),
            FilterOperator::EndsWith => format!("{property}.endsWith({value})"),
            FilterOperator::Greater => format!("{property} > {value}"),
            FilterOperator::Less => format!("{property} < {value}"),
            FilterOperator::GreaterOrEqual => format!("{property} >= {value}"),
            FilterOperator::LessOrEqual => format!("{property} <= {value}"),
            FilterOperator::IsEmpty => format!("{property} == null"),
            FilterOperator::IsNotEmpty => format!("{property} != null"),
        }
    }
}

/// 文件属性固定目录（表达式, i18n 文案 id），顺序即属性弹层顺序。
const FILE_PROPERTIES: [(&str, &str); 15] = [
    ("file.file", msg::bases::PROPERTY_FILE),
    ("file.name", msg::bases::PROPERTY_NAME),
    ("file.basename", msg::bases::PROPERTY_BASENAME),
    ("file.fullname", msg::bases::PROPERTY_FULLNAME),
    ("file.path", msg::bases::PROPERTY_PATH),
    ("file.folder", msg::bases::PROPERTY_FOLDER),
    ("file.ext", msg::bases::PROPERTY_EXT),
    ("file.size", msg::bases::PROPERTY_SIZE),
    ("file.ctime", msg::bases::PROPERTY_CTIME),
    ("file.mtime", msg::bases::PROPERTY_MTIME),
    ("file.tags", msg::bases::PROPERTY_TAGS),
    ("file.links", msg::bases::PROPERTY_LINKS),
    ("file.embeds", msg::bases::PROPERTY_EMBEDS),
    ("file.backlinks", msg::bases::PROPERTY_BACKLINKS),
    ("file.properties", msg::bases::PROPERTY_PROPERTIES),
];

/// 新条件行的默认属性（首个文件属性；保证生成的表达式合法）。
const DEFAULT_FILTER_PROPERTY: &str = "file.name";

/// 新条件行的默认值（`file.name` / 是 / 空值）。
fn default_filter_condition() -> FilterCondition {
    FilterCondition {
        property: DEFAULT_FILTER_PROPERTY.to_owned(),
        operator: FilterOperator::Is,
        value: String::new(),
    }
}

/// 值 → 表达式字面量（空串 / 布尔 / null / 数字原样，其余加引号并转义）。
fn format_filter_value(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return "\"\"".to_owned();
    }
    if matches!(trimmed, "true" | "false" | "null") || looks_like_number(trimmed) {
        return trimmed.to_owned();
    }
    let mut out = String::with_capacity(trimmed.len() + 2);
    out.push('"');
    for ch in trimmed.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// 是否写成裸数字（严格：只允许数字/符号/小数点/指数，排除 `NaN` / `inf` 之类）。
fn looks_like_number(value: &str) -> bool {
    if value.is_empty() || !value.chars().any(|ch| ch.is_ascii_digit()) {
        return false;
    }
    if !value
        .chars()
        .all(|ch| ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.' | 'e' | 'E'))
    {
        return false;
    }
    value.parse::<f64>().is_ok()
}

/// 反转义 [`format_filter_value`] 写出的双引号字面量内部文本。
fn unescape_filter_value(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// 属性表达式是否是可安全解析的简单形态（字母数字 / `_` / `.` / `-` / `$`）。
fn is_plain_property(property: &str) -> bool {
    !property.is_empty()
        && property
            .chars()
            .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '.' | '-' | '$'))
}

/// 解析字面量值：双引号字符串（反转义）/ `true` / `false` / `null` / 裸数字。
///
/// 裸标识符（例如 `note.other`）**不**当字符串解析——那在 Bases 里是属性引用，
/// 语义不同，宁可退回只读形态也不猜。
fn parse_filter_value(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(inner) = raw.strip_prefix('"') {
        return inner.strip_suffix('"').map(unescape_filter_value);
    }
    if matches!(raw, "true" | "false" | "null") || looks_like_number(raw) {
        return Some(raw.to_owned());
    }
    None
}

/// 在顶层（不在双引号字符串内）查找 `token`，返回 `(左值, 右值)`。
fn split_top_level(source: &str, token: &str) -> Option<(String, String)> {
    let bytes = source.as_bytes();
    let token_bytes = token.as_bytes();
    let mut index = 0;
    let mut in_string = false;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        if byte == b'"' {
            in_string = true;
            index += 1;
            continue;
        }
        if bytes[index..].starts_with(token_bytes) {
            let property = source[..index].trim();
            let value = source[index + token_bytes.len()..].trim();
            if !is_plain_property(property) || value.is_empty() {
                return None;
            }
            return Some((property.to_owned(), value.to_owned()));
        }
        index += 1;
    }
    None
}

/// 解析 `prop.method(value)` 形态（属性必须是简单表达式，值必须是字面量）。
fn parse_method_call(source: &str, method: &str) -> Option<(String, String)> {
    let source = source.trim();
    let head = source.strip_suffix(')')?;
    let marker = format!(".{method}(");
    let index = head.find(&marker)?;
    let property = head[..index].trim();
    if !is_plain_property(property) {
        return None;
    }
    let value = parse_filter_value(&head[index + marker.len()..])?;
    Some((property.to_owned(), value))
}

/// 把一条手写筛选语句解析成 [`FilterCondition`]（解析不了返回 `None` → 只读形态）。
///
/// 只接受本模块能**逐字节重新生成**的形态：覆盖 12 种操作符对应的表达式，
/// `== null` / `!= null` 归入空值判定；裸标识符值、嵌套表达式、其它方法调用一律
/// 视为不可解析（不猜语义，也不丢用户内容）。
fn parse_filter_condition(source: &str) -> Option<FilterCondition> {
    let source = source.trim();
    if source.is_empty() {
        return None;
    }
    if let Some(rest) = source.strip_prefix('!') {
        let (property, value) = parse_method_call(rest.trim(), "contains")?;
        return Some(FilterCondition {
            property,
            operator: FilterOperator::DoesNotContain,
            value,
        });
    }
    for (method, operator) in [
        ("contains", FilterOperator::Contains),
        ("startsWith", FilterOperator::StartsWith),
        ("endsWith", FilterOperator::EndsWith),
    ] {
        if let Some((property, value)) = parse_method_call(source, method) {
            return Some(FilterCondition {
                property,
                operator,
                value,
            });
        }
    }
    for (token, operator) in [
        (">=", FilterOperator::GreaterOrEqual),
        ("<=", FilterOperator::LessOrEqual),
        ("==", FilterOperator::Is),
        ("!=", FilterOperator::IsNot),
        (">", FilterOperator::Greater),
        ("<", FilterOperator::Less),
    ] {
        let Some((property, raw_value)) = split_top_level(source, token) else {
            continue;
        };
        let operator = match (operator, raw_value.as_str()) {
            (FilterOperator::Is, "null") => FilterOperator::IsEmpty,
            (FilterOperator::IsNot, "null") => FilterOperator::IsNotEmpty,
            (operator, _) => operator,
        };
        let value = if operator.needs_value() {
            parse_filter_value(&raw_value)?
        } else {
            String::new()
        };
        return Some(FilterCondition {
            property,
            operator,
            value,
        });
    }
    None
}

/// 结构化筛选的解析结果（文档 → 编辑器状态）。
///
/// 顶层组合器（[`FilterState::combinator`]）与嵌套组树（[`FilterState::tree`]）分离：
/// 根组合器维持原有「满足以下所有/任一/均不成立」体验，嵌套子组由
/// [`super::filter_tree`] 的模型承载。
struct FilterState {
    /// 嵌套筛选树（根组恒 `and`，子节点可含任意组合器的子组）。
    tree: FilterTree,
    /// 顶层组合器（`and` / `or` / `not`）。
    combinator: FilterCombinator,
    /// 是否全部可结构化编辑（任一条语句不可解析 / 深度超限 / 空子组 → `false`）。
    editable: bool,
    /// 扁平条件缓存（DFS 文档序；与 `paths` 一一对应，供选择器按下标取用）。
    conditions: Vec<FilterCondition>,
    /// 条件在树中的路径（0 基；与 `conditions` 一一对应）。
    paths: Vec<Vec<usize>>,
}

impl FilterState {
    /// 空筛选（没有 `filters` 字段）。
    fn empty() -> Self {
        Self {
            tree: FilterTree::new(),
            combinator: FilterCombinator::All,
            editable: true,
            conditions: Vec::new(),
            paths: Vec::new(),
        }
    }

    /// 只读形态（保留原有 chips 路径，不猜语义；组合器仅供展示）。
    fn read_only(combinator: FilterCombinator) -> Self {
        Self {
            tree: FilterTree::new(),
            combinator,
            editable: false,
            conditions: Vec::new(),
            paths: Vec::new(),
        }
    }
}

/// 从文档解析结构化筛选状态（支持嵌套子组）。
///
/// 顶层 `and` / `or` / `not` 映射为 [`FilterState::combinator`]，其列表项作为
/// [`FilterTree`] 根组的子节点（根组恒 `and`）；列表项里的嵌套组递归保留。任一条
/// 语句解析不了（非 12 种操作符 / 非字面量值）、嵌套深度超过模型上限、或存在空子组
/// 时整体退回只读，保留原有 chips 路径、不猜语义。
fn parse_filter_state(document: &BaseDocument) -> FilterState {
    let Some(view) = document.view() else {
        return FilterState::read_only(FilterCombinator::All);
    };
    let Some(node) = view.filters.as_ref() else {
        return FilterState::empty();
    };
    let (combinator, items) = match node {
        FilterNode::Stmt { .. } => (FilterCombinator::All, std::slice::from_ref(node)),
        FilterNode::And { items, .. } => (FilterCombinator::All, items.as_slice()),
        FilterNode::Or { items, .. } => (FilterCombinator::Any, items.as_slice()),
        FilterNode::Not { items, .. } => (FilterCombinator::None, items.as_slice()),
    };
    // 根组恒 and：顶层列表项原样作为根组子节点，顶层组合器单独保存。
    let root = FilterNode::And {
        items: items.to_vec(),
        span: ByteSpan::default(),
    };
    let Ok(tree) = FilterTree::from_filter_node(&root) else {
        return FilterState::read_only(combinator);
    };
    let mut conditions = Vec::new();
    let mut paths = Vec::new();
    let mut prefix = Vec::new();
    if !collect_filter_conditions(
        tree.root().children.as_slice(),
        &mut prefix,
        &mut conditions,
        &mut paths,
    ) {
        return FilterState::read_only(combinator);
    }
    FilterState {
        tree,
        combinator,
        editable: true,
        conditions,
        paths,
    }
}

/// 按 DFS（文档序）收集树内条件；遇到不可解析语句返回 `false`。
fn collect_filter_conditions(
    children: &[FilterNode],
    prefix: &mut Vec<usize>,
    conditions: &mut Vec<FilterCondition>,
    paths: &mut Vec<Vec<usize>>,
) -> bool {
    for (index, child) in children.iter().enumerate() {
        prefix.push(index);
        match child {
            FilterNode::Stmt { source, .. } => {
                let Some(condition) = parse_filter_condition(source) else {
                    prefix.pop();
                    return false;
                };
                conditions.push(condition);
                paths.push(prefix.clone());
            }
            _ => {
                if !collect_filter_conditions(filter_node_items(child), prefix, conditions, paths) {
                    prefix.pop();
                    return false;
                }
            }
        }
        prefix.pop();
    }
    true
}

/// 查询层组节点的子节点（条件语句返回空切片）。
fn filter_node_items(node: &FilterNode) -> &[FilterNode] {
    match node {
        FilterNode::And { items, .. }
        | FilterNode::Or { items, .. }
        | FilterNode::Not { items, .. } => items.as_slice(),
        FilterNode::Stmt { .. } => &[],
    }
}

/// 组路径 → selector 片段（`[0, 1]` → `"0.1"`；空路径 → `"root"`）。
fn filter_path_key(path: &[usize]) -> String {
    if path.is_empty() {
        return "root".to_owned();
    }
    path.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(".")
}

/// 找出第一个空子组的路径（DFS；根组为空是合法状态，不算）。
fn find_empty_filter_group(children: &[FilterNode]) -> Option<Vec<usize>> {
    find_empty_filter_group_inner(children, &mut Vec::new())
}

/// [`find_empty_filter_group`] 的递归实现。
fn find_empty_filter_group_inner(
    children: &[FilterNode],
    prefix: &mut Vec<usize>,
) -> Option<Vec<usize>> {
    for (index, child) in children.iter().enumerate() {
        prefix.push(index);
        if !matches!(child, FilterNode::Stmt { .. }) {
            let items = filter_node_items(child);
            if items.is_empty() {
                let path = prefix.clone();
                prefix.pop();
                return Some(path);
            }
            if let Some(path) = find_empty_filter_group_inner(items, prefix) {
                prefix.pop();
                return Some(path);
            }
        }
        prefix.pop();
    }
    None
}

/// 构造属性目录：文件属性 15 项 → 笔记属性（去重排序）→ 公式。
fn build_filter_property_catalog(document: &BaseDocument) -> Vec<(String, String)> {
    let mut choices: Vec<(String, String)> = FILE_PROPERTIES
        .iter()
        .map(|(expr, message)| ((*expr).to_owned(), t(message)))
        .collect();
    let mut note_keys: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for note in document.notes().iter() {
        for key in note.properties.keys() {
            note_keys.insert(key.as_str());
        }
    }
    let config = document.config();
    for key in &note_keys {
        let label = config
            .and_then(|config| config.properties.get(*key))
            .and_then(|property| property.display_name.clone())
            .unwrap_or_else(|| (*key).to_owned());
        choices.push((format!("note.{key}"), label));
    }
    if let Some(config) = config {
        for key in config.formulas.keys() {
            choices.push((format!("formula.{key}"), key.clone()));
        }
    }
    choices
}

/// 属性弹层分组标题（按表达式前缀划分；文件 / 笔记属性 / 公式）。
fn filter_property_group(expr: &str) -> String {
    if expr.starts_with("formula.") {
        t(msg::bases::PROPERTY_GROUP_FORMULA)
    } else if expr.starts_with("note.") {
        t(msg::bases::PROPERTY_GROUP_NOTE)
    } else {
        t(msg::bases::PROPERTY_GROUP_FILE)
    }
}

/// 视图状态的只读快照（headless 断言 / 诊断用；不参与渲染）。
#[derive(Debug, Clone, PartialEq)]
pub struct BaseSnapshot {
    /// 当前模式。
    pub mode: BaseMode,
    /// 配置解析错误（`None` = 解析成功）。
    pub error: Option<String>,
    /// 配置警告（U-08 并存等）。
    pub warnings: Vec<String>,
    /// 视图 tabs 文案（`name` 或 type 原文）。
    pub view_tabs: Vec<String>,
    /// 当前视图下标。
    pub active_view: usize,
    /// 列展示名。
    pub columns: Vec<String>,
    /// 行（每行的单元格展示文本，顺序与 `columns` 一致；已按搜索词过滤）。
    pub rows: Vec<Vec<String>>,
    /// 分组键。
    pub groups: Vec<String>,
    /// 汇总（列表达式, 展示文本）。
    pub summaries: Vec<(String, String)>,
    /// kanban 列（`groupBy` 键 + 卡片数；非 kanban 也带上，便于测试）。
    pub kanban_columns: Vec<KanbanColumnSnapshot>,
    /// 不支持的视图类型原文（`map` / 未知 type）。
    pub unsupported: Option<String>,
    /// 筛选 chips（`and` 语句列表；只读形态为空）。
    pub filter_chips: Vec<String>,
    /// 当前排序（属性, 方向）。
    pub sort: Vec<(String, SortDirection)>,
    /// 当前显示行数（搜索过滤后的行数）。
    pub result_count: usize,
    /// 客户端搜索词（空串 = 不过滤）。
    pub search: String,
    /// 当前分组（`groupBy` 属性, 方向）。
    pub group_by: Option<(String, SortDirection)>,
    /// 列顺序（属性表达式原文）。
    pub order: Vec<String>,
    /// 当前展开的面板（`None` = 全部收起）。
    pub panel: Option<BasePanel>,
    /// 结构化筛选条件（只读形态为空；嵌套组内条件也按 DFS 文档序展开）。
    pub filter_conditions: Vec<FilterCondition>,
    /// 各结构化条件在筛选树中的路径（0 基；与 `filter_conditions` 一一对应）。
    pub filter_condition_paths: Vec<Vec<usize>>,
    /// 结构化筛选树（根组恒 `and`；空筛选 / 只读形态为 `None`），嵌套组断言用。
    pub filter_tree: Option<FilterNode>,
    /// 结构化筛选组合器。
    pub filter_combinator: FilterCombinator,
    /// 值选择器当前可见候选（已按搜索词过滤；未展开为空）。
    pub filter_value_choices: Vec<String>,
    /// 自定义列宽（列表达式, 宽度）。
    pub column_widths: Vec<(String, f32)>,
    /// 已折叠的分组 key。
    pub collapsed_groups: Vec<String>,
    /// 会话内行高（**不写回** `.base`）。
    pub row_height: RowHeight,
    /// 会话内默认视图下标（`None` = 未指定；**不写回** `.base`）。
    pub default_view: Option<usize>,
}

/// kanban 列快照（诊断 / headless 断言用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KanbanColumnSnapshot {
    /// 列键（`groupBy` 属性的展示文本）。
    pub key: String,
    /// 卡片数。
    pub card_count: usize,
}

/// 列宽拖拽状态：列表达式 + 按下时的鼠标 x。
#[derive(Debug, Clone, PartialEq)]
struct ColumnResize {
    /// 正在拖拽的列表达式。
    expr: String,
    /// 按下时的鼠标 x（逻辑像素）。
    start_x: f32,
}

/// 表头拖拽载荷（列换位）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct HeaderDrag {
    /// 被拖的列表达式。
    expr: String,
    /// 列展示名（拖拽 ghost 用）。
    title: String,
}

impl Render for HeaderDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "base-header-drag-ghost".to_string())
            .px_2()
            .py_1()
            .rounded_sm()
            .border(px(1.0))
            .border_color(crate::theme::current_theme().border)
            .bg(crate::theme::current_theme().surface_muted)
            .text_size(px(11.0))
            .text_color(crate::theme::current_theme().text)
            .child(SharedString::from(self.title.clone()))
    }
}

/// `.base` 表格视图（GPUI 实体）。
///
/// 持有 [`BaseDocument`] 与工具条面板的展开态/输入草稿；所有交互都只发 [`BaseEvent`]。
pub struct BaseView {
    /// 文档状态机（配置 / table / 模式 / 视图下标）。
    document: BaseDocument,
    /// 是否普通笔记里的嵌入视图（工具条多一个「编辑源码」按钮）。
    embedded: bool,
    /// 当前展开的内联面板（同一时间只开一个）。
    panel: Option<BasePanel>,
    /// 面板输入框（Sort / Properties / Filter / Search 共用；`None` = 未展开输入）。
    panel_input: Option<Entity<RenameInput>>,
    /// 面板输入草稿（与输入框同步；提交时按 `panel` 分派）。
    panel_draft: String,
    /// 输入框事件订阅（重建输入框时替换，旧订阅随 drop 失效）。
    _panel_events: Option<Subscription>,
    /// 当前视图行内重命名输入框（`None` = 未进入重命名态）。
    view_rename_input: Option<Entity<RenameInput>>,
    /// 重命名输入框事件订阅（重建输入框时替换，旧订阅随 drop 失效）。
    _view_rename_events: Option<Subscription>,
    /// 重命名校验错误（失败时保持输入态并显示提示；`None` = 无错误）。
    view_rename_error: Option<ViewRenameError>,
    /// 视图下拉搜索词（按名称过滤；**不写回** `.base`）。
    view_search: String,
    /// 视图下拉搜索输入框（`None` = 未展开；面板关闭时丢弃）。
    view_search_input: Option<Entity<RenameInput>>,
    /// 视图下拉搜索输入框事件订阅（重建输入框时替换，旧订阅随 drop 失效）。
    _view_search_events: Option<Subscription>,
    /// 「＋ 添加视图」布局菜单是否展开。
    view_add_menu: bool,
    /// 配置视图面板是否打开（视图下拉的子页面）。
    view_config_open: bool,
    /// 配置视图 ⋮ 菜单是否展开。
    view_config_menu: bool,
    /// 配置视图「布局」下拉是否展开。
    view_layout_menu: bool,
    /// 配置视图「行高」下拉是否展开。
    view_row_height_menu: bool,
    /// 会话内行高（不写回 `.base`）。
    row_height: RowHeight,
    /// 会话内默认视图下标（不写回 `.base`）。
    default_view: Option<usize>,
    /// 客户端搜索词（**不写回**；空串 = 不过滤）。
    search: String,
    /// 结构化筛选树（嵌套条件组；根组恒 `and`；只读形态为空树）。
    filter_tree: FilterTree,
    /// 扁平条件缓存（DFS 文档序；与 `filter_condition_paths` 一一对应）。
    filter_conditions: Vec<FilterCondition>,
    /// 各条件在筛选树中的路径（0 基；选中/写回按路径定位）。
    filter_condition_paths: Vec<Vec<usize>>,
    /// 结构化筛选组合器（顶层：`and` / `or` / `not`）。
    filter_combinator: FilterCombinator,
    /// 现有 `filters` 是否全部可解析成结构化条件（`false` = 只读 chips）。
    filter_editable: bool,
    /// 属性目录（`(表达式, 标签)`；文件属性 → 笔记属性 → 公式）。
    filter_property_catalog: Vec<(String, String)>,
    /// 属性弹层：打开的条件行下标。
    filter_property_picker: Option<usize>,
    /// 属性弹层搜索词。
    filter_property_search: String,
    /// 属性弹层搜索输入框。
    filter_property_input: Option<Entity<RenameInput>>,
    /// 属性弹层输入框事件订阅。
    _filter_property_events: Option<Subscription>,
    /// 操作符弹层：打开的条件行下标。
    filter_operator_picker: Option<usize>,
    /// 值编辑：正在编辑的条件行下标。
    filter_value_editor: Option<usize>,
    /// 值选择器：当前展开值选择器的条件行下标。
    filter_value_picker: Option<usize>,
    /// 值选择器搜索词。
    filter_value_search: String,
    /// 值输入框（手动输入编辑 / 值选择器搜索共用；同一时间只有一个展开）。
    filter_value_input: Option<Entity<RenameInput>>,
    /// 值输入框事件订阅。
    _filter_value_events: Option<Subscription>,
    /// 表格列宽（自定义宽度 / 拖拽状态）。
    column_widths: ColumnWidths,
    /// 列宽拖拽起点：`(列表达式, 按下时鼠标 x)`。
    column_resize: Option<ColumnResize>,
    /// 分组折叠集合（默认全部展开）。
    group_collapse: GroupCollapse,
    /// 列头菜单状态（表达式 + 汇总子菜单）。
    column_menu: ColumnMenuState,
    /// 列菜单弹出位置（窗口坐标；右键列头时记录）。
    column_menu_position: Option<Point<gpui::Pixels>>,
    /// 看板空态「选择属性」弹层是否展开。
    group_property_picker: bool,
}

impl BaseView {
    /// 打开/关闭列头菜单（`expr` 为列表达式）。
    pub fn toggle_column_menu(&mut self, expr: &str, cx: &mut Context<Self>) {
        if self.column_menu.expr() == Some(expr) {
            self.column_menu.close();
            self.column_menu_position = None;
        } else {
            self.column_menu.open(expr);
            if self.column_menu_position.is_none() {
                // 程序化打开（测试/键盘入口）没有鼠标点：给一个可见的兜底落点。
                self.column_menu_position = Some(point(px(24.0), px(24.0)));
            }
        }
        cx.notify();
    }

    /// 在指定窗口坐标打开列菜单（右键列头）。
    pub fn open_column_menu_at(
        &mut self,
        expr: &str,
        position: Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.column_menu.open(expr);
        self.column_menu_position = Some(position);
        cx.notify();
    }

    /// 关闭列头菜单。
    pub fn close_column_menu(&mut self, cx: &mut Context<Self>) {
        self.column_menu.close();
        self.column_menu_position = None;
        cx.notify();
    }

    /// 执行列头菜单项（操作当前打开的列）。
    pub fn apply_column_menu_item(&mut self, item: ColumnMenuItem, cx: &mut Context<Self>) {
        let Some(expr) = self.column_menu.expr().map(str::to_owned) else {
            return;
        };
        match item {
            ColumnMenuItem::HideColumn => {
                if let Some(index) = self
                    .current_order()
                    .iter()
                    .position(|candidate| candidate == &expr)
                {
                    self.remove_column(index, cx);
                }
            }
            ColumnMenuItem::Summaries => {
                self.column_menu.open_summary_submenu();
                cx.notify();
                return;
            }
            ColumnMenuItem::SortAsc | ColumnMenuItem::SortDesc => {
                let mut sort = self.document.sort_specs().to_vec();
                let direction = if item == ColumnMenuItem::SortAsc {
                    SortDirection::Asc
                } else {
                    SortDirection::Desc
                };
                if let Some(spec) = sort.iter_mut().find(|spec| spec.property == expr) {
                    spec.direction = direction;
                } else {
                    sort.push(SortSpec {
                        property: expr.clone(),
                        direction,
                    });
                }
                self.emit_sort(sort, cx);
            }
            ColumnMenuItem::ClearSort => {
                let sort: Vec<SortSpec> = self
                    .document
                    .sort_specs()
                    .iter()
                    .filter(|spec| spec.property != expr)
                    .cloned()
                    .collect();
                self.emit_sort(sort, cx);
            }
            ColumnMenuItem::EditProperties => {
                self.column_menu.close();
                self.toggle_panel(BasePanel::Properties, cx);
                return;
            }
        }
        self.column_menu.close();
        self.column_menu_position = None;
        cx.notify();
    }

    /// 设置/清除某列的汇总（`None` = 删除该列汇总）。
    pub fn set_summary(
        &mut self,
        expr: &str,
        choice: Option<SummaryChoice>,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.document.view() else {
            return;
        };
        let mut summaries = view.summaries.clone();
        match choice {
            Some(choice) => {
                summaries.insert(expr.to_owned(), choice.display().to_owned());
            }
            None => {
                summaries.remove(expr);
            }
        }
        self.emit_doc_change(
            ViewDocChange::SetSummaries {
                index: self.document.view_index(),
                summaries,
            },
            cx,
        );
        self.column_menu.close();
        self.column_menu_position = None;
        cx.notify();
    }

    /// 标记为普通笔记里的嵌入视图（工具条多一个「编辑源码」按钮）。
    pub fn set_embedded(&mut self, embedded: bool, cx: &mut Context<Self>) {
        self.embedded = embedded;
        cx.notify();
    }

    /// 嵌入视图的内容高度（普通笔记里的 `.base` 块）。
    ///
    /// 表格按可见行数收缩到内容高度（工具条 + 表头 + 行 + 分组/汇总），
    /// 不再固定占满 360px 留下大片空白；行数多、打开内联面板、卡片/列表/看板
    /// 或非表格状态时回落/封顶到 [`EMBED_HEIGHT_MAX`]，由内部滚动区承接溢出。
    ///
    /// 只读自身状态，不依赖 GPUI 布局；`EditorView` 用同一高度排正文行，
    /// 因此嵌入框底边与正文后续行之间不会出现错位。
    #[must_use]
    pub fn embedded_height(&self) -> f32 {
        if self.panel.is_some() {
            return EMBED_HEIGHT_MAX;
        }
        if self.document.error().is_some() || self.document.mode() != BaseMode::Table {
            return EMBED_HEIGHT_MAX;
        }
        let Some(table) = self.document.table() else {
            return EMBED_HEIGHT_MIN;
        };
        if table.unsupported.is_some() {
            return EMBED_HEIGHT_MIN;
        }
        if table.rows.is_empty() {
            return EMBED_HEIGHT_MIN;
        }
        let visible = self.visible_row_indices();
        if visible.is_empty() {
            return EMBED_HEIGHT_MIN;
        }
        if self.document.is_kanban()
            || self
                .document
                .view()
                .is_some_and(|view| matches!(view.view_type, ViewType::Cards | ViewType::List))
        {
            return EMBED_HEIGHT_MAX;
        }
        let visible: std::collections::HashSet<usize> = visible.into_iter().collect();
        let mut height = EMBED_TOOLBAR_HEIGHT + EMBED_HEADER_HEIGHT;
        if table.groups.is_empty() {
            height += visible.len() as f32 * self.row_height.height();
        } else {
            for group in &table.groups {
                let rows = group
                    .row_indices
                    .iter()
                    .filter(|index| visible.contains(index))
                    .count();
                if rows == 0 {
                    continue;
                }
                height += EMBED_ROW_CHROME_HEIGHT;
                if !self.group_collapse.is_collapsed(&group.key) {
                    height += rows as f32 * self.row_height.height();
                }
            }
        }
        if !table.summaries.is_empty() {
            height += EMBED_ROW_CHROME_HEIGHT;
        }
        height.clamp(EMBED_HEIGHT_MIN, EMBED_HEIGHT_MAX)
    }

    /// 当前列的汇总表达式（无汇总 / 无视图时为 `None`）。
    #[must_use]
    pub fn summary_expression(&self, expr: &str) -> Option<&str> {
        self.document
            .view()
            .and_then(|view| view.summaries.get(expr))
            .map(String::as_str)
    }
}

impl BaseView {
    /// 用已装配的文档创建视图。
    pub fn new(document: BaseDocument, _cx: &mut Context<Self>) -> Self {
        let filter_state = parse_filter_state(&document);
        let filter_property_catalog = build_filter_property_catalog(&document);
        Self {
            document,
            embedded: false,
            panel: None,
            panel_input: None,
            panel_draft: String::new(),
            _panel_events: None,
            view_rename_input: None,
            _view_rename_events: None,
            view_rename_error: None,
            view_search: String::new(),
            view_search_input: None,
            _view_search_events: None,
            view_add_menu: false,
            view_config_open: false,
            view_config_menu: false,
            view_layout_menu: false,
            view_row_height_menu: false,
            row_height: RowHeight::default(),
            default_view: None,
            search: String::new(),
            filter_tree: filter_state.tree,
            filter_conditions: filter_state.conditions,
            filter_condition_paths: filter_state.paths,
            filter_combinator: filter_state.combinator,
            filter_editable: filter_state.editable,
            filter_property_catalog,
            filter_property_picker: None,
            filter_property_search: String::new(),
            filter_property_input: None,
            _filter_property_events: None,
            filter_operator_picker: None,
            filter_value_editor: None,
            filter_value_picker: None,
            filter_value_search: String::new(),
            filter_value_input: None,
            _filter_value_events: None,
            column_widths: ColumnWidths::new(),
            column_resize: None,
            group_collapse: GroupCollapse::new(),
            column_menu: ColumnMenuState::default(),
            column_menu_position: None,
            group_property_picker: false,
        }
    }

    /// 文档状态机（只读；宿主据此做写回计划）。
    #[must_use]
    pub fn document(&self) -> &BaseDocument {
        &self.document
    }

    /// 整体替换文档（重载 / 写回后重建）；保留搜索词与面板展开态。
    ///
    /// 结构化筛选状态与属性目录按新文档重新解析；弹层/值编辑在下标越界时收起。
    pub fn replace_document(&mut self, document: BaseDocument, cx: &mut Context<Self>) {
        self.document = document;
        // 写回 / 外部重载后旧输入框与订阅都必须丢弃：它属于上一份文档，留着会悬挂。
        self.close_view_rename_input();
        // 视图下拉的搜索词与子菜单属于上一份视图集合，重载后一律收起。
        self.reset_view_dropdown();
        if self
            .default_view
            .is_some_and(|index| index >= self.document.views().len())
        {
            self.default_view = None;
        }
        // 视图下拉仍展开时重建搜索框（旧实体已随重置丢弃，否则搜索不可用）。
        if self.panel == Some(BasePanel::View) {
            self.rebuild_view_search_input(cx);
        }
        let filter_state = parse_filter_state(&self.document);
        self.filter_tree = filter_state.tree;
        self.filter_combinator = filter_state.combinator;
        self.filter_conditions = filter_state.conditions;
        self.filter_condition_paths = filter_state.paths;
        self.filter_editable = filter_state.editable;
        self.filter_property_catalog = build_filter_property_catalog(&self.document);
        if self
            .filter_property_picker
            .is_some_and(|index| index >= self.filter_conditions.len())
        {
            self.close_filter_property_picker();
        }
        if self
            .filter_operator_picker
            .is_some_and(|index| index >= self.filter_conditions.len())
        {
            self.filter_operator_picker = None;
        }
        if self
            .filter_value_editor
            .is_some_and(|index| index >= self.filter_conditions.len())
        {
            self.close_filter_value_editor();
        }
        if self
            .filter_value_picker
            .is_some_and(|index| index >= self.filter_conditions.len())
        {
            self.close_filter_value_picker();
        }
        cx.notify();
    }

    /// 设置模式（表格 / 源码）。
    pub fn set_mode(&mut self, mode: BaseMode, cx: &mut Context<Self>) {
        self.document.set_mode(mode);
        cx.notify();
    }

    /// 视图状态的只读快照。
    #[must_use]
    pub fn snapshot(&self) -> BaseSnapshot {
        let table = self.document.table();
        let visible = self.visible_row_indices();
        BaseSnapshot {
            mode: self.document.mode(),
            error: self.document.error().map(|error| error.message.clone()),
            warnings: self
                .document
                .warnings()
                .iter()
                .map(|warning| warning.message.clone())
                .collect(),
            view_tabs: self
                .document
                .views()
                .iter()
                .map(|view| {
                    view.name
                        .clone()
                        .unwrap_or_else(|| view.view_type.to_string())
                })
                .collect(),
            active_view: self.document.view_index(),
            columns: table
                .map(|table| {
                    table
                        .columns
                        .iter()
                        .map(|column| column.display_name.clone())
                        .collect()
                })
                .unwrap_or_default(),
            rows: table
                .map(|table| {
                    visible
                        .iter()
                        .map(|&index| {
                            table.rows[index]
                                .cells
                                .iter()
                                .map(|cell| cell.display.clone())
                                .collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default(),
            groups: table
                .map(|table| table.groups.iter().map(|group| group.key.clone()).collect())
                .unwrap_or_default(),
            summaries: table
                .map(|table| {
                    table
                        .summaries
                        .iter()
                        .map(|summary| (summary.column.clone(), summary.display.clone()))
                        .collect()
                })
                .unwrap_or_default(),
            kanban_columns: table
                .map(|table| {
                    table
                        .groups
                        .iter()
                        .map(|group| KanbanColumnSnapshot {
                            key: group.key.clone(),
                            card_count: group.row_indices.len(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            unsupported: table.and_then(|table| table.unsupported.clone()),
            filter_chips: self.filter_chips(),
            sort: self
                .document
                .sort_specs()
                .iter()
                .map(|spec| (spec.property.clone(), spec.direction))
                .collect(),
            result_count: visible.len(),
            search: self.search.clone(),
            group_by: self.group_by(),
            order: self
                .document
                .view()
                .map(|view| view.order.clone())
                .unwrap_or_default(),
            panel: self.panel,
            filter_conditions: self.filter_conditions.clone(),
            filter_condition_paths: self.filter_condition_paths.clone(),
            filter_tree: self.filter_node(),
            filter_combinator: self.filter_combinator,
            filter_value_choices: self
                .filter_value_picker
                .map(|index| self.filter_value_visible_choices(index))
                .unwrap_or_default(),
            column_widths: table
                .map(|table| {
                    table
                        .columns
                        .iter()
                        .filter(|column| self.column_widths.is_custom(&column.expr))
                        .map(|column| (column.expr.clone(), self.column_widths.width(&column.expr)))
                        .collect()
                })
                .unwrap_or_default(),
            collapsed_groups: table
                .map(|table| {
                    table
                        .groups
                        .iter()
                        .filter(|group| self.group_collapse.is_collapsed(&group.key))
                        .map(|group| group.key.clone())
                        .collect()
                })
                .unwrap_or_default(),
            row_height: self.row_height,
            default_view: self.default_view,
        }
    }

    /// 当前分组（`groupBy` 属性, 方向；未分组为 `None`）。
    #[must_use]
    pub fn group_by(&self) -> Option<(String, SortDirection)> {
        self.document
            .view()
            .and_then(|view| view.group_by.as_ref())
            .map(|group| (group.property.clone(), group.direction))
    }

    /// 切换分组折叠（表头/组头点击）。
    pub fn toggle_group_collapse(&mut self, key: &str, cx: &mut Context<Self>) {
        self.group_collapse.toggle(key);
        cx.notify();
    }

    /// 开始拖拽列宽。
    pub fn begin_column_resize(&mut self, expr: &str, x: f32, cx: &mut Context<Self>) {
        self.column_widths.begin_resize(expr);
        self.column_resize = Some(ColumnResize {
            expr: expr.to_owned(),
            start_x: x,
        });
        cx.notify();
    }

    /// 拖拽中：按「起始宽度 + 鼠标位移」更新列宽。
    pub fn update_column_resize(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(resize) = &self.column_resize else {
            return;
        };
        let delta = x - resize.start_x;
        self.column_widths.resize_by(delta);
        cx.notify();
    }

    /// 结束列宽拖拽（宽度保留）。
    pub fn finish_column_resize(&mut self, cx: &mut Context<Self>) {
        if self.column_resize.take().is_some() {
            self.column_widths.finish_resize();
            cx.notify();
        }
    }

    /// 当前列宽（默认值或自定义值）。
    #[must_use]
    pub fn column_width(&self, expr: &str) -> f32 {
        self.column_widths.width(expr)
    }

    /// 当前 `order`（为空时回退到当前列表达式），供表头拖拽换列。
    fn current_order(&self) -> Vec<String> {
        let order = self
            .document
            .view()
            .map(|view| view.order.clone())
            .unwrap_or_default();
        if !order.is_empty() {
            return order;
        }
        self.document
            .table()
            .map(|table| {
                table
                    .columns
                    .iter()
                    .map(|column| column.expr.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 表头拖拽换列：`from` 移到 `to` 的最终下标后写回 `order`。
    pub fn drop_header(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        let order = self.current_order();
        let (Some(from_index), Some(to_index)) = (
            order.iter().position(|expr| expr == from),
            order.iter().position(|expr| expr == to),
        ) else {
            return;
        };
        if from_index == to_index {
            return;
        }
        self.emit_order(reorder_order(&order, from_index, to_index), cx);
        self.column_menu.close();
    }

    /// 发一次结构化写回事件（宿主负责计划 / 快照校验 / 重建）。
    fn emit_doc_change(&mut self, change: ViewDocChange, cx: &mut Context<Self>) {
        cx.emit(BaseEvent::WriteBackDoc { change });
    }

    /// 新建一个 table 视图（名称 `表格 N`，N 去重）。
    pub fn add_view(&mut self, cx: &mut Context<Self>) {
        self.add_view_of_type(ViewType::Table, cx);
    }

    /// 新建一个 kanban 视图（默认按 `note.status` 分组，直接可见列）。
    pub fn add_kanban_view(&mut self, cx: &mut Context<Self>) {
        self.add_view_of_type(ViewType::Kanban, cx);
    }

    /// 按类型新建视图（视图下拉「＋ 添加视图」的 4 个布局）。
    ///
    /// 名称 = 类型标签 + 去重序号（`表格 2` / `卡片 2` / `列表 2` / `看板 2`）；
    /// kanban 一律带 `groupBy: note.status`，选择后直接可见列。
    pub fn add_view_of_type(&mut self, view_type: ViewType, cx: &mut Context<Self>) {
        let label = ViewTypeOption::label(&view_type);
        let mut index = self.document.views().len() + 1;
        let existing: Vec<String> = self
            .document
            .views()
            .iter()
            .filter_map(|view| view.name.clone())
            .collect();
        let name = loop {
            let candidate = format!("{label} {index}");
            if !existing
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&candidate))
            {
                break candidate;
            }
            index += 1;
        };
        // 新看板先不设 groupBy：空态提示用户选择分组属性，选完才出列。
        let group_by = None;
        self.view_add_menu = false;
        self.emit_doc_change(
            ViewDocChange::Add {
                name: Some(name),
                view_type,
                group_by,
            },
            cx,
        );
        cx.notify();
    }

    /// 复制当前视图（原文追加，保留格式）。
    pub fn duplicate_view(&mut self, cx: &mut Context<Self>) {
        self.emit_doc_change(
            ViewDocChange::Duplicate {
                index: self.document.view_index(),
            },
            cx,
        );
    }

    /// 删除当前视图（最后一个视图由查询层/宿主拒绝；这里只在多于 1 个时发事件）。
    pub fn delete_view(&mut self, cx: &mut Context<Self>) {
        if self.document.views().len() <= 1 {
            return;
        }
        self.emit_doc_change(
            ViewDocChange::Remove {
                index: self.document.view_index(),
            },
            cx,
        );
    }

    /// 循环切换当前视图类型（table → cards → list → kanban）。
    ///
    /// 切到 kanban 且还没有 `groupBy` 时，顺带把分组属性设为 `note.status`（存在时），
    /// 让看板首次切换即可看到列；用户可在分组面板改。
    pub fn cycle_view_type(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.document.view() else {
            return;
        };
        let current = view.view_type.clone();
        let index = self.document.view_index();
        let next = ViewTypeOption::ALL
            .iter()
            .position(|candidate| *candidate == current)
            .map_or(ViewType::Table, |position| {
                ViewTypeOption::ALL[(position + 1) % ViewTypeOption::ALL.len()].clone()
            });
        self.emit_doc_change(
            ViewDocChange::SetType {
                index,
                view_type: next,
            },
            cx,
        );
    }

    /// 分组属性循环：未设置 → 目录第一项 → 第二项 … → 未设置。
    pub fn cycle_group_property(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.document.view() else {
            return;
        };
        let index = self.document.view_index();
        let current = view.group_by.as_ref().map(|group| group.property.as_str());
        let properties: Vec<String> = self
            .filter_property_catalog
            .iter()
            .map(|(property, _)| property.clone())
            .collect();
        if properties.is_empty() {
            return;
        }
        let next = match current {
            None => Some(properties[0].clone()),
            Some(current) => properties
                .iter()
                .position(|property| property == current)
                .and_then(|position| properties.get(position + 1).cloned()),
        };
        self.emit_doc_change(
            ViewDocChange::SetGroupBy {
                index,
                group_by: next.map(|property| GroupBy {
                    property,
                    direction: view
                        .group_by
                        .as_ref()
                        .map_or(SortDirection::Asc, |group| group.direction),
                }),
            },
            cx,
        );
    }

    /// 分组方向 ASC / DESC 切换（未设置 groupBy 时 no-op）。
    pub fn toggle_group_direction(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.document.view() else {
            return;
        };
        let Some(group) = view.group_by.as_ref() else {
            return;
        };
        let direction = match group.direction {
            SortDirection::Asc => SortDirection::Desc,
            SortDirection::Desc => SortDirection::Asc,
        };
        self.emit_doc_change(
            ViewDocChange::SetGroupBy {
                index: self.document.view_index(),
                group_by: Some(GroupBy {
                    property: group.property.clone(),
                    direction,
                }),
            },
            cx,
        );
    }

    /// 行数上限循环：无 → 10 → 50 → 100 → 500 → 无。
    pub fn cycle_limit(&mut self, cx: &mut Context<Self>) {
        const LIMITS: [Option<usize>; 5] = [None, Some(10), Some(50), Some(100), Some(500)];
        let Some(view) = self.document.view() else {
            return;
        };
        let next = LIMITS
            .iter()
            .position(|limit| *limit == view.limit)
            .map_or(LIMITS[0], |position| LIMITS[(position + 1) % LIMITS.len()]);
        self.emit_doc_change(
            ViewDocChange::SetLimit {
                index: self.document.view_index(),
                limit: next,
            },
            cx,
        );
    }

    /// 当前展开的面板（`None` = 全部收起）。
    #[must_use]
    pub fn panel(&self) -> Option<BasePanel> {
        self.panel
    }

    /// 客户端搜索词（空串 = 不过滤）。
    #[must_use]
    pub fn search(&self) -> &str {
        &self.search
    }

    /// 搜索过滤后仍可见的 `table.rows` 下标（保持原顺序）。
    ///
    /// 匹配规则：任一单元格展示文本**大小写不敏感**包含搜索词；空搜索 = 全部行。
    fn visible_row_indices(&self) -> Vec<usize> {
        let Some(table) = self.document.table() else {
            return Vec::new();
        };
        let needle = self.search.trim().to_lowercase();
        if needle.is_empty() {
            return (0..table.rows.len()).collect();
        }
        table
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                row.cells
                    .iter()
                    .any(|cell| cell.display.to_lowercase().contains(&needle))
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// 展开 / 收起内联面板（同一时间只开一个；再点同一动作收起）。
    ///
    /// 打开 Search 面板时立即创建输入框（搜索框常驻）；Sort / Properties / Filter 的
    /// 输入框由面板里的「＋ 添加」按钮按需展开（`open_panel_input`）。
    pub fn toggle_panel(&mut self, panel: BasePanel, cx: &mut Context<Self>) {
        // 切换/收起面板一律结束行内重命名（草稿丢弃）。
        self.close_view_rename_input();
        // 视图下拉的搜索词 / 子菜单只在 View 面板打开期间有效。
        self.reset_view_dropdown();
        if self.panel == Some(panel) {
            self.panel = None;
            self.close_panel_input();
        } else {
            self.panel = Some(panel);
            self.close_panel_input();
            if panel == BasePanel::Search {
                self.panel_draft = self.search.clone();
                self.rebuild_panel_input(cx);
            }
            if panel == BasePanel::View {
                self.rebuild_view_search_input(cx);
            }
        }
        // 筛选弹层/值编辑是 Filter 面板内部状态，切换面板一律收起。
        self.close_filter_overlays();
        cx.notify();
    }

    /// 「＋ 新建」：发 `NewNote`（宿主负责创建笔记并打开）。
    pub fn click_new_note(&mut self, cx: &mut Context<Self>) {
        cx.emit(BaseEvent::NewNote);
    }

    /// 设置客户端搜索词（**不写回**；空串 = 清除过滤）。
    pub fn set_search(&mut self, text: String, cx: &mut Context<Self>) {
        self.search = text;
        if self.panel == Some(BasePanel::Search) {
            self.panel_draft = self.search.clone();
        }
        cx.notify();
    }

    /// 清除客户端搜索词（搜索面板「清除」）。
    pub fn clear_search(&mut self, cx: &mut Context<Self>) {
        self.search.clear();
        self.panel_draft.clear();
        if self.panel == Some(BasePanel::Search) {
            self.rebuild_panel_input(cx);
        }
        cx.notify();
    }

    /// 表头点击：`ASC → DESC → 无` 三态循环 → 发 `WriteBack(Sort)`。
    ///
    /// 无配置 / 无视图（不可写回）时什么都不发。
    pub fn click_header(&mut self, property: &str, cx: &mut Context<Self>) {
        let Some(sort) = self.document.cycle_sort(property) else {
            return;
        };
        self.emit_sort(sort, cx);
    }

    /// 排序面板「方向」：当前属性在 `ASC` / `DESC` 间切换 → 发 `WriteBack(Sort)`。
    ///
    /// 属性不在当前排序里 / 无视图时什么都不发。
    pub fn click_sort_direction(&mut self, property: &str, cx: &mut Context<Self>) {
        if self.document.view().is_none() {
            return;
        }
        let mut sort = self.document.sort_specs().to_vec();
        let Some(spec) = sort.iter_mut().find(|spec| spec.property == property) else {
            return;
        };
        spec.direction = match spec.direction {
            SortDirection::Asc => SortDirection::Desc,
            SortDirection::Desc => SortDirection::Asc,
        };
        self.emit_sort(sort, cx);
    }

    /// 排序面板「×」：移除该属性的排序 → 发 `WriteBack(Sort)`。
    pub fn remove_sort(&mut self, property: &str, cx: &mut Context<Self>) {
        if self.document.view().is_none() {
            return;
        }
        let mut sort = self.document.sort_specs().to_vec();
        let before = sort.len();
        sort.retain(|spec| spec.property != property);
        if sort.len() == before {
            return;
        }
        self.emit_sort(sort, cx);
    }

    /// 排序面板「＋ 添加排序」：追加一条 `ASC`（重复属性 / 空属性不发事件）。
    pub fn add_sort(&mut self, property: &str, cx: &mut Context<Self>) {
        let property = property.trim();
        if property.is_empty() || self.document.view().is_none() {
            return;
        }
        let mut sort = self.document.sort_specs().to_vec();
        if sort.iter().any(|spec| spec.property == property) {
            return;
        }
        sort.push(SortSpec {
            property: property.to_owned(),
            direction: SortDirection::Asc,
        });
        self.emit_sort(sort, cx);
    }

    /// 排序面板「清除」：清空全部排序 → 发 `WriteBack(Sort(vec![]))`。
    pub fn clear_sort(&mut self, cx: &mut Context<Self>) {
        if self.document.view().is_none() || self.document.sort_specs().is_empty() {
            return;
        }
        self.emit_sort(Vec::new(), cx);
    }

    /// 属性面板「↑ / ↓」：把第 `index` 列移动 `delta` 位 → 发 `WriteBack(Order)`。
    ///
    /// 越界 / 无视图不发事件。
    pub fn move_column(&mut self, index: usize, delta: isize, cx: &mut Context<Self>) {
        let Some(view) = self.document.view() else {
            return;
        };
        let mut order = view.order.clone();
        if index >= order.len() {
            return;
        }
        let target = index as isize + delta;
        if target < 0 || target as usize >= order.len() {
            return;
        }
        let item = order.remove(index);
        order.insert(target as usize, item);
        self.emit_order(order, cx);
    }

    /// 属性面板「＋ 添加属性」：追加列表达式（重复 / 空表达式不发事件）。
    pub fn add_column(&mut self, expr: String, cx: &mut Context<Self>) {
        let expr = expr.trim().to_owned();
        let Some(view) = self.document.view() else {
            return;
        };
        if expr.is_empty() || view.order.iter().any(|item| item == &expr) {
            return;
        }
        let mut order = view.order.clone();
        order.push(expr);
        self.emit_order(order, cx);
    }

    /// 属性面板「×」：移除第 `index` 列 → 发 `WriteBack(Order)`。
    pub fn remove_column(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(view) = self.document.view() else {
            return;
        };
        let mut order = view.order.clone();
        if index >= order.len() {
            return;
        }
        order.remove(index);
        self.emit_order(order, cx);
    }

    /// 发 `WriteBack(Sort)`。
    fn emit_sort(&mut self, sort: Vec<SortSpec>, cx: &mut Context<Self>) {
        cx.emit(BaseEvent::WriteBack {
            change: ViewChange::Sort(sort),
        });
        cx.notify();
    }

    /// 发 `WriteBack(Order)`。
    fn emit_order(&mut self, order: Vec<String>, cx: &mut Context<Self>) {
        cx.emit(BaseEvent::WriteBack {
            change: ViewChange::Order(order),
        });
        cx.notify();
    }

    /// 点击视图 tab → 发 `SwitchView`（越界不发事件）；同时收起视图面板。
    pub fn click_view_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.document.views().len() {
            return;
        }
        self.panel = None;
        self.close_panel_input();
        self.close_view_rename_input();
        self.reset_view_dropdown();
        cx.emit(BaseEvent::SwitchView(index));
        cx.notify();
    }

    /// 点击行 → 发 `OpenNote`（越界不发事件；`row_index` 是 `table.rows` 下标）。
    pub fn click_row(&mut self, row_index: usize, cx: &mut Context<Self>) {
        let Some(note_id) = self
            .document
            .table()
            .and_then(|table| table.rows.get(row_index))
            .map(|row| row.note_id.clone())
        else {
            return;
        };
        cx.emit(BaseEvent::OpenNote { note_id });
    }

    /// 「编辑源码」/「表格视图」切换：先本地切模式，再发 `SetMode`。
    pub fn click_source_toggle(&mut self, cx: &mut Context<Self>) {
        let mode = match self.document.mode() {
            BaseMode::Table => BaseMode::Source,
            BaseMode::Source => BaseMode::Table,
        };
        self.document.set_mode(mode);
        cx.emit(BaseEvent::SetMode(mode));
        cx.notify();
    }

    /// 当前筛选 chips（`and` 语句列表；只读形态为空）。
    #[must_use]
    pub fn filter_chips(&self) -> Vec<String> {
        self.document.filter_statements().unwrap_or_default()
    }

    /// 追加一条筛选语句（`and` 列表末尾）→ 发 `WriteBack(Filters)`。
    ///
    /// 空语句 / 只读形态（`or` / `not` / 嵌套）不发事件。
    ///
    /// 兼容入口：筛选面板已改为**结构化构建器**（[`Self::add_filter_condition`]），
    /// 本方法保留给旧调用方与手写语句场景。
    pub fn add_filter(&mut self, statement: String, cx: &mut Context<Self>) {
        let statement = statement.trim().to_owned();
        if statement.is_empty() {
            return;
        }
        let Some(mut statements) = self.document.filter_statements() else {
            return;
        };
        statements.push(statement);
        let node = self.document.filter_node_from_statements(statements);
        cx.emit(BaseEvent::WriteBack {
            change: ViewChange::Filters(node),
        });
        cx.notify();
    }

    /// 移除第 `index` 条筛选语句 → 发 `WriteBack(Filters)`。
    ///
    /// 越界 / 只读形态不发事件；删空时 `Filters(None)`（删除整个字段）。
    pub fn remove_filter(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(mut statements) = self.document.filter_statements() else {
            return;
        };
        if index >= statements.len() {
            return;
        }
        statements.remove(index);
        let node = self.document.filter_node_from_statements(statements);
        cx.emit(BaseEvent::WriteBack {
            change: ViewChange::Filters(node),
        });
        cx.notify();
    }

    /// 设置面板输入草稿（兼容入口：筛选面板不再有手写输入框，仅测试/旧调用方使用）。
    pub fn set_filter_draft(&mut self, text: String, cx: &mut Context<Self>) {
        self.panel_draft = text;
        if self.panel_input.is_some() {
            // `RenameInput` 没有外部 `set_text`：重建实体让草稿与显示一致。
            self.rebuild_panel_input(cx);
        }
        cx.notify();
    }

    /// 提交面板输入草稿（Enter 语义）：非空则追加一条筛选并收起输入框。
    pub fn commit_filter_draft(&mut self, cx: &mut Context<Self>) {
        let statement = self.panel_draft.trim().to_owned();
        self.close_panel_input();
        if !statement.is_empty() {
            self.add_filter(statement, cx);
        }
        cx.notify();
    }

    // ==================== 结构化筛选构建器（属性 / 操作符 / 值） ====================

    /// 当前结构化筛选条件（只读形态为空）。
    #[must_use]
    pub fn filter_conditions(&self) -> Vec<FilterCondition> {
        self.filter_conditions.clone()
    }

    /// 当前筛选组合器。
    #[must_use]
    pub fn filter_combinator(&self) -> FilterCombinator {
        self.filter_combinator
    }

    /// 属性目录（`(表达式, 标签)`；文件属性 15 项 → 笔记属性 → 公式）。
    #[must_use]
    pub fn filter_property_choices(&self) -> Vec<(String, String)> {
        self.filter_property_catalog.clone()
    }

    /// 「＋ 添加筛选器」：在**根组**末尾追加一条默认条件（`file.name` / 是 / 空值）
    /// 并展开属性弹层。
    ///
    /// 只读形态（现有筛选不可解析）不发事件。
    pub fn add_filter_condition(&mut self, cx: &mut Context<Self>) {
        let _ = self.add_filter_condition_in_group(&[], cx);
    }

    /// 在指定组（`group_path`，`[]` = 根组）末尾追加一条默认条件并展开属性弹层。
    ///
    /// 返回新条件在扁平缓存里的下标（调用方/测试可直接打开该行的选择器）。
    pub fn add_filter_condition_in_group(
        &mut self,
        group_path: &[usize],
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        if !self.filter_editable {
            return None;
        }
        let source = default_filter_condition().expression();
        let path = self.filter_tree.add_condition(group_path, &source).ok()?;
        self.rebuild_filter_caches();
        let index = self
            .filter_condition_paths
            .iter()
            .position(|candidate| *candidate == path)?;
        self.open_filter_property_picker(index, cx);
        self.emit_filters(cx);
        Some(index)
    }

    /// 在指定组（`group_path`，`[]` = 根组）末尾追加一个 `and` 子组，并预置一条默认
    /// 条件（模型不允许空子组序列化），返回新条件下标。
    ///
    /// 超过模型深度上限时拒绝（不发事件）。
    pub fn add_filter_group(
        &mut self,
        group_path: &[usize],
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        if !self.filter_editable {
            return None;
        }
        let group_path = self
            .filter_tree
            .add_group(group_path, TreeCombinator::All)
            .ok()?;
        let source = default_filter_condition().expression();
        let Ok(condition_path) = self.filter_tree.add_condition(&group_path, &source) else {
            // 兜底：条件加不进去时回滚空组，保持树可序列化。
            let _ = self.filter_tree.remove(&group_path);
            return None;
        };
        self.rebuild_filter_caches();
        let index = self
            .filter_condition_paths
            .iter()
            .position(|candidate| *candidate == condition_path)?;
        self.open_filter_property_picker(index, cx);
        self.emit_filters(cx);
        Some(index)
    }

    /// 删除路径所指的子组（含其下所有条件）→ 发 `WriteBack(Filters)`。
    ///
    /// 删除后若父组变空，一并剔除空组（模型不允许空子组）；根组不可删。
    pub fn remove_filter_group(&mut self, path: &[usize], cx: &mut Context<Self>) {
        if !self.filter_editable || path.is_empty() {
            return;
        }
        if self.filter_tree.remove(path).is_err() {
            return;
        }
        self.prune_empty_filter_groups();
        self.rebuild_filter_caches();
        self.close_filter_overlays();
        self.emit_filters(cx);
    }

    /// 子组组合器点击：`All → Any → None → All` 循环 → 发 `WriteBack(Filters)`。
    ///
    /// 根组组合器走 [`Self::cycle_filter_combinator`]（顶层组合器，不是树根）。
    pub fn cycle_filter_group_combinator(&mut self, path: &[usize], cx: &mut Context<Self>) {
        if !self.filter_editable || path.is_empty() {
            return;
        }
        let Ok(previous) = self.filter_tree.group_combinator(path) else {
            return;
        };
        let next = FilterCombinator::from_tree(previous).next().to_tree();
        if self.filter_tree.set_combinator(path, next).is_ok() {
            self.emit_filters(cx);
        }
    }

    /// 属性弹层选中：设置该条件行的属性表达式 → 发 `WriteBack(Filters)`。
    pub fn set_filter_property(&mut self, index: usize, expr: String, cx: &mut Context<Self>) {
        let expr = expr.trim().to_owned();
        if expr.is_empty() {
            return;
        }
        if !self.update_filter_condition(index, |condition| condition.property = expr) {
            return;
        }
        self.close_filter_property_picker();
        // 属性变了，值候选整体换一套：旧选择器/编辑框一律收起。
        self.close_filter_value_picker();
        self.close_filter_value_editor();
        self.emit_filters(cx);
    }

    /// 操作符弹层选中：设置该条件行的操作符 → 发 `WriteBack(Filters)`。
    pub fn set_filter_operator(
        &mut self,
        index: usize,
        operator: FilterOperator,
        cx: &mut Context<Self>,
    ) {
        if !self.update_filter_condition(index, |condition| condition.operator = operator) {
            return;
        }
        self.filter_operator_picker = None;
        // 操作符可能不再需要值（为空 / 不为空）：值选择器/编辑框收起。
        self.close_filter_value_picker();
        self.close_filter_value_editor();
        self.emit_filters(cx);
    }

    /// 值输入提交：设置该条件行的值 → 发 `WriteBack(Filters)`。
    pub fn set_filter_value(&mut self, index: usize, value: String, cx: &mut Context<Self>) {
        let Some(property) = self
            .filter_conditions
            .get(index)
            .map(|condition| condition.property.clone())
        else {
            return;
        };
        let kind = self.filter_value_kind(&property);
        let normalized =
            normalize_value(kind, value.trim()).unwrap_or_else(|_| value.trim().to_owned());
        if !self.update_filter_condition(index, |condition| condition.value = normalized) {
            return;
        }
        self.close_filter_value_editor();
        self.emit_filters(cx);
    }

    /// 按全库已有值推断 `note.*` 属性的值类型（`file.*` / 无值 → 文本）。
    fn filter_value_kind(&self, property: &str) -> PropertyValueKind {
        let Some(key) = property.strip_prefix("note.") else {
            return PropertyValueKind::Text;
        };
        let values: Vec<Value> = self
            .document
            .notes()
            .iter()
            .filter_map(|note| note.properties.get(key).cloned())
            .collect();
        PropertyValueKind::from_values(&values)
    }

    /// 条件行「×」：删除该条件 → 发 `WriteBack(Filters)`；删空时 `Filters(None)`。
    ///
    /// 条件在嵌套组内且删到该组为空时，一并剔除空组（模型不允许空子组）。
    pub fn remove_filter_condition(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.filter_editable {
            return;
        }
        let Some(path) = self.filter_condition_paths.get(index).cloned() else {
            return;
        };
        if self.filter_tree.remove(&path).is_err() {
            return;
        }
        self.prune_empty_filter_groups();
        self.rebuild_filter_caches();
        self.close_filter_overlays();
        self.emit_filters(cx);
    }

    /// 组合器行点击：`All → Any → None → All` 循环 → 发 `WriteBack(Filters)`。
    ///
    /// 没有条件时不发事件（组合器状态在下次添加条件时一起写回）。
    pub fn cycle_filter_combinator(&mut self, cx: &mut Context<Self>) {
        if !self.filter_editable {
            return;
        }
        self.filter_combinator = self.filter_combinator.next();
        if self.filter_tree.is_empty() {
            cx.notify();
            return;
        }
        self.emit_filters(cx);
    }

    /// 属性按钮：展开 / 收起该条件行的属性弹层。
    pub fn toggle_filter_property_picker(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.filter_conditions.len() {
            return;
        }
        if self.filter_property_picker == Some(index) {
            self.close_filter_property_picker();
        } else {
            self.open_filter_property_picker(index, cx);
        }
        cx.notify();
    }

    /// 操作符按钮：展开 / 收起该条件行的操作符弹层。
    pub fn toggle_filter_operator_picker(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.filter_conditions.len() {
            return;
        }
        if self.filter_operator_picker == Some(index) {
            self.filter_operator_picker = None;
        } else {
            self.close_filter_property_picker();
            self.close_filter_value_picker();
            self.filter_operator_picker = Some(index);
        }
        cx.notify();
    }

    /// 值按钮（有候选时是值选择器，无候选时是手动输入）：
    /// 展开该条件行的手动输入框（`RenameInput`，Enter 提交 / Esc 取消 / IME）。
    pub fn open_filter_value_editor(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(condition) = self.filter_conditions.get(index) else {
            return;
        };
        let initial = condition.value.clone();
        // 手动输入与值选择器共用同一个输入框：先收起选择器（含它的搜索词）。
        self.close_filter_value_picker();
        self.filter_value_editor = Some(index);
        self.rebuild_filter_value_input(&initial, cx);
        cx.notify();
    }

    /// 按属性表达式给出值选择器的候选（去重升序；不随搜索词过滤）。
    ///
    /// 来源对齐求值语义（`crates/bases-core/src/eval.rs` 的 `file.*`）：
    /// - `file.name` / `file.basename` → 笔记标题；
    /// - `file.path` / `file.fullname` → 笔记路径；
    /// - `file.folder` → 路径父目录（根笔记为空串）；
    /// - `file.ext` → 标题扩展名（无扩展名跳过；与求值侧同口径）；
    /// - `file.tags` → 合并标签；
    /// - `file.links` / `file.embeds` / `file.backlinks` → 链接目标；
    /// - `note.*` / `formula.*` / 其它 → 空（只能手动输入）。
    #[must_use]
    pub fn filter_value_choices(&self, index: usize) -> Vec<String> {
        let Some(condition) = self.filter_conditions.get(index) else {
            return Vec::new();
        };
        let notes = self.document.notes();
        let mut values: Vec<String> = match condition.property.as_str() {
            "file.name" | "file.basename" => notes.iter().map(|note| note.title.clone()).collect(),
            "file.path" | "file.fullname" => notes.iter().map(|note| note.path.clone()).collect(),
            "file.folder" => notes
                .iter()
                .map(|note| path_parent_folder(&note.path))
                .collect(),
            "file.ext" => notes
                .iter()
                .filter_map(|note| title_extension(&note.title))
                .collect(),
            "file.tags" => notes
                .iter()
                .flat_map(|note| note.tags.iter().cloned())
                .collect(),
            "file.links" => notes
                .iter()
                .flat_map(|note| note.links.iter().map(|link| link.target.clone()))
                .collect(),
            "file.embeds" => notes
                .iter()
                .flat_map(|note| note.embeds.iter().map(|link| link.target.clone()))
                .collect(),
            "file.backlinks" => notes
                .iter()
                .flat_map(|note| note.backlinks.iter().map(|link| link.target.clone()))
                .collect(),
            property if property.starts_with("note.") => {
                super::property_values::note_property_candidates(property, notes.iter())
            }
            _ => Vec::new(),
        };
        values.sort();
        values.dedup();
        values
    }

    /// 值选择器搜索词（测试与输入框同步用；空串 = 不过滤）。
    pub fn set_filter_value_search(&mut self, text: String, cx: &mut Context<Self>) {
        self.filter_value_search = text;
        cx.notify();
    }

    /// 值按钮（有候选时）：展开该条件行的值选择器（搜索框 + 有界滚动列表 + 手动输入）。
    pub fn open_filter_value_picker(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.filter_conditions.len() {
            return;
        }
        // 同一时间只展开一个值弹层：收起手动输入与其它弹层。
        self.close_filter_value_editor();
        self.close_filter_property_picker();
        self.filter_operator_picker = None;
        self.filter_value_picker = Some(index);
        self.filter_value_search.clear();
        self.rebuild_filter_value_input("", cx);
        cx.notify();
    }

    /// 收起值选择器（丢弃搜索输入框与搜索词）。
    pub fn close_filter_value_picker(&mut self) {
        self.filter_value_picker = None;
        self.filter_value_search.clear();
        self.filter_value_input = None;
        self._filter_value_events = None;
    }

    /// 值选择器选项点击：写入该条件的值（发 `WriteBack(Filters)`）并收起。
    pub fn choose_filter_value(&mut self, index: usize, value: String, cx: &mut Context<Self>) {
        self.close_filter_value_picker();
        self.set_filter_value(index, value, cx);
    }

    /// 属性弹层搜索词（测试与输入框同步用；空串 = 不过滤）。
    pub fn set_filter_property_search(&mut self, text: String, cx: &mut Context<Self>) {
        self.filter_property_search = text;
        cx.notify();
    }

    /// 当前属性弹层搜索词。
    #[must_use]
    pub fn filter_property_search(&self) -> &str {
        &self.filter_property_search
    }

    /// 筛选树 + 顶层组合器 → `FilterNode`（空树 → `None` = 删除 `filters` 字段）。
    fn filter_node(&self) -> Option<FilterNode> {
        self.filter_node_result().ok().flatten()
    }

    /// [`Self::filter_node`] 的可失败版本：树暂时不可序列化（如刚建的空子组）时返回
    /// 错误，调用方不得把「错误」当成「删除 filters」发给写回层。
    fn filter_node_result(&self) -> Result<Option<FilterNode>, FilterTreeError> {
        let Some(node) = self.filter_tree.to_filter_node()? else {
            return Ok(None);
        };
        let FilterNode::And { items, .. } = node else {
            // 根组恒 and（模型构造保证）；防御性忽略非 and 形态。
            return Ok(None);
        };
        if items.is_empty() {
            return Ok(None);
        }
        let span = ByteSpan::default();
        Ok(Some(match self.filter_combinator {
            FilterCombinator::All => FilterNode::And { items, span },
            FilterCombinator::Any => FilterNode::Or { items, span },
            FilterCombinator::None => FilterNode::Not { items, span },
        }))
    }

    /// 发 `WriteBack(Filters)`（空树 = `Filters(None)`）。
    ///
    /// 树暂时不可序列化时不发事件，避免把「不能写」误当成「删除 filters」。
    fn emit_filters(&mut self, cx: &mut Context<Self>) {
        if let Ok(node) = self.filter_node_result() {
            cx.emit(BaseEvent::WriteBack {
                change: ViewChange::Filters(node),
            });
        }
        cx.notify();
    }

    /// 按树重建扁平条件缓存与路径表；返回是否全部可解析。
    fn rebuild_filter_caches(&mut self) -> bool {
        let mut conditions = Vec::new();
        let mut paths = Vec::new();
        let mut prefix = Vec::new();
        let ok = collect_filter_conditions(
            self.filter_tree.root().children.as_slice(),
            &mut prefix,
            &mut conditions,
            &mut paths,
        );
        self.filter_conditions = conditions;
        self.filter_condition_paths = paths;
        if !ok {
            self.filter_editable = false;
        }
        ok
    }

    /// 用新值更新第 `index` 条条件的树节点（重新生成写回表达式），返回是否成功。
    fn update_filter_condition(
        &mut self,
        index: usize,
        update: impl FnOnce(&mut FilterCondition),
    ) -> bool {
        let Some(path) = self.filter_condition_paths.get(index).cloned() else {
            return false;
        };
        let Some(condition) = self.filter_conditions.get(index).cloned() else {
            return false;
        };
        let mut updated = condition;
        update(&mut updated);
        let source = updated.expression();
        if self
            .filter_tree
            .set_condition_source(&path, &source)
            .is_err()
        {
            return false;
        }
        if let Some(cached) = self.filter_conditions.get_mut(index) {
            *cached = updated;
        }
        true
    }

    /// 剔除树里的空子组（删除条件/子组后可能出现）；根组为空合法，不处理。
    fn prune_empty_filter_groups(&mut self) {
        while let Some(path) = find_empty_filter_group(self.filter_tree.root().children.as_slice())
        {
            if self.filter_tree.remove(&path).is_err() {
                break;
            }
        }
    }

    /// 展开属性弹层（重建搜索输入框并清空搜索词）。
    fn open_filter_property_picker(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.filter_conditions.len() {
            return;
        }
        self.filter_property_picker = Some(index);
        self.filter_operator_picker = None;
        self.close_filter_value_picker();
        self.close_filter_value_editor();
        self.filter_property_search.clear();
        self.rebuild_filter_property_input(cx);
    }

    /// 收起属性弹层（丢弃搜索输入框）。
    fn close_filter_property_picker(&mut self) {
        self.filter_property_picker = None;
        self.filter_property_search.clear();
        self.filter_property_input = None;
        self._filter_property_events = None;
    }

    /// 收起值编辑框。
    fn close_filter_value_editor(&mut self) {
        self.filter_value_editor = None;
        self.filter_value_input = None;
        self._filter_value_events = None;
    }

    /// 收起筛选面板内的全部弹层 / 编辑框。
    fn close_filter_overlays(&mut self) {
        self.close_filter_property_picker();
        self.filter_operator_picker = None;
        self.close_filter_value_picker();
        self.close_filter_value_editor();
    }

    /// 值选择器可见候选：按搜索词大小写不敏感过滤（空搜索 = 全部）。
    fn filter_value_visible_choices(&self, index: usize) -> Vec<String> {
        let needle = self.filter_value_search.trim().to_lowercase();
        self.filter_value_choices(index)
            .into_iter()
            .filter(|value| needle.is_empty() || value.to_lowercase().contains(&needle))
            .collect()
    }

    /// 用空文本重建属性弹层搜索输入框（`RenameInput` 不可外部改文本）。
    fn rebuild_filter_property_input(&mut self, cx: &mut Context<Self>) {
        let input = cx.new(|cx| RenameInput::new_cell_at_end("", cx));
        let subscription =
            cx.subscribe(&input, |view: &mut Self, input, event: &RenameEvent, cx| {
                view.on_filter_property_event(&input, event, cx);
            });
        self.filter_property_input = Some(input);
        self._filter_property_events = Some(subscription);
    }

    /// 用当前值重建值输入框。
    fn rebuild_filter_value_input(&mut self, initial: &str, cx: &mut Context<Self>) {
        let input = cx.new(|cx| RenameInput::new_cell_at_end(initial, cx));
        let subscription =
            cx.subscribe(&input, |view: &mut Self, input, event: &RenameEvent, cx| {
                view.on_filter_value_event(&input, event, cx);
            });
        self.filter_value_input = Some(input);
        self._filter_value_events = Some(subscription);
    }

    /// 聚焦属性弹层搜索框（动作按钮 / 输入框重建后）。
    fn focus_filter_property_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = &self.filter_property_input {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    /// 聚焦值输入框。
    fn focus_filter_value_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = &self.filter_value_input {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    /// 属性弹层搜索框事件：输入实时过滤、Enter 选中首项、Esc 收起。
    fn on_filter_property_event(
        &mut self,
        input: &Entity<RenameInput>,
        event: &RenameEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            RenameEvent::Commit(_) => {
                let first = self
                    .filter_property_catalog
                    .iter()
                    .find(|(expr, label)| self.filter_property_visible(expr, label))
                    .map(|(expr, _)| expr.clone());
                if let (Some(index), Some(expr)) = (self.filter_property_picker, first) {
                    self.set_filter_property(index, expr, cx);
                }
            }
            RenameEvent::Cancel => {
                self.close_filter_property_picker();
                cx.notify();
            }
            RenameEvent::Changed => {
                self.filter_property_search = input.read(cx).text().to_owned();
                cx.notify();
            }
            RenameEvent::Blank | RenameEvent::Blur | RenameEvent::Advance { .. } => {}
        }
    }

    /// 值输入框事件：手动输入 Enter 提交（Cell 模式允许空串）、Esc 取消；
    /// 值选择器搜索框 Enter 选首项、Esc 关闭、输入实时过滤。
    fn on_filter_value_event(
        &mut self,
        input: &Entity<RenameInput>,
        event: &RenameEvent,
        cx: &mut Context<Self>,
    ) {
        // 值选择器与手动输入共用同一个 `RenameInput`：按当前展开的弹层分派。
        if let Some(index) = self.filter_value_picker {
            match event {
                RenameEvent::Commit(_) => {
                    let first = self.filter_value_visible_choices(index).into_iter().next();
                    if let Some(value) = first {
                        self.choose_filter_value(index, value, cx);
                    }
                }
                RenameEvent::Cancel => {
                    self.close_filter_value_picker();
                    cx.notify();
                }
                RenameEvent::Changed => {
                    self.filter_value_search = input.read(cx).text().to_owned();
                    cx.notify();
                }
                RenameEvent::Blank | RenameEvent::Blur | RenameEvent::Advance { .. } => {}
            }
            return;
        }
        match event {
            RenameEvent::Commit(text) => {
                let value = text.clone();
                if let Some(index) = self.filter_value_editor {
                    self.set_filter_value(index, value, cx);
                }
            }
            RenameEvent::Cancel => {
                self.close_filter_value_editor();
                cx.notify();
            }
            RenameEvent::Changed
            | RenameEvent::Blank
            | RenameEvent::Blur
            | RenameEvent::Advance { .. } => {}
        }
    }

    /// 属性弹层可见性（搜索词大小写不敏感匹配标签或表达式；空搜索 = 全部）。
    fn filter_property_visible(&self, expr: &str, label: &str) -> bool {
        let needle = self.filter_property_search.trim().to_lowercase();
        if needle.is_empty() {
            return true;
        }
        label.to_lowercase().contains(&needle) || expr.to_lowercase().contains(&needle)
    }

    /// 属性表达式 → 展示标签（目录里没有时原样显示表达式）。
    fn filter_property_label(&self, expr: &str) -> String {
        self.filter_property_catalog
            .iter()
            .find(|(candidate, _)| candidate == expr)
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| expr.to_owned())
    }

    /// 展开面板输入框并聚焦（「＋ 添加」按钮）。
    fn open_panel_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rebuild_panel_input(cx);
        self.focus_panel_input(window, cx);
        cx.notify();
    }

    /// 聚焦已存在的面板输入框（动作按钮 / 输入框重建后）。
    fn focus_panel_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = &self.panel_input {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    /// 用当前草稿重建面板输入框（`RenameInput` 不可外部改文本）。
    fn rebuild_panel_input(&mut self, cx: &mut Context<Self>) {
        let initial = self.panel_draft.clone();
        let input = cx.new(|cx| RenameInput::new_cell_at_end(&initial, cx));
        let subscription =
            cx.subscribe(&input, |view: &mut Self, input, event: &RenameEvent, cx| {
                view.on_panel_event(&input, event, cx);
            });
        self.panel_input = Some(input);
        self._panel_events = Some(subscription);
    }

    /// 收起面板输入框（丢弃草稿）。
    fn close_panel_input(&mut self) {
        self.panel_input = None;
        self._panel_events = None;
        self.panel_draft.clear();
    }

    /// 面板输入框事件：Enter 按面板分派提交、Esc 取消、输入同步草稿（搜索实时过滤）。
    fn on_panel_event(
        &mut self,
        input: &Entity<RenameInput>,
        event: &RenameEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            RenameEvent::Commit(text) => {
                let text = text.trim().to_owned();
                match self.panel {
                    Some(BasePanel::Sort) => {
                        self.close_panel_input();
                        self.add_sort(&text, cx);
                    }
                    Some(BasePanel::Properties) => {
                        self.close_panel_input();
                        self.add_column(text, cx);
                    }
                    Some(BasePanel::Filter) => {
                        self.close_panel_input();
                        self.add_filter(text, cx);
                    }
                    Some(BasePanel::Search) => {
                        // 搜索框常驻：提交只更新过滤词，不收起输入框。
                        self.search = text;
                    }
                    _ => self.close_panel_input(),
                }
                cx.notify();
            }
            RenameEvent::Cancel => {
                self.close_panel_input();
                cx.notify();
            }
            RenameEvent::Changed => {
                self.panel_draft = input.read(cx).text().to_owned();
                if self.panel == Some(BasePanel::Search) {
                    self.search = self.panel_draft.clone();
                    cx.notify();
                }
            }
            RenameEvent::Blank | RenameEvent::Blur | RenameEvent::Advance { .. } => {}
        }
    }

    /// 当前视图的展示名（`name` 缺失时回退视图类型，与 tab 文案一致）。
    fn current_view_name(&self) -> String {
        self.document
            .view()
            .map(|view| {
                view.name
                    .clone()
                    .unwrap_or_else(|| view.view_type.to_string())
            })
            .unwrap_or_default()
    }

    /// 进入当前视图的行内重命名（视图面板「重命名」按钮）。
    ///
    /// 输入框复用 [`RenameInput`]（IME / 全选 / Enter 提交 / Esc·失焦取消）；编辑期间
    /// 按钮本身隐藏（由输入框占位），避免「点按钮 = 点输入框外部」把草稿取消掉。
    pub fn begin_view_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.document.view().is_none() {
            return;
        }
        if self.view_rename_input.is_none() {
            self.rebuild_view_rename_input(cx);
        }
        self.focus_view_rename_input(window, cx);
        cx.notify();
    }

    /// 用当前视图名重建重命名输入框（`RenameInput` 不可外部改文本）。
    fn rebuild_view_rename_input(&mut self, cx: &mut Context<Self>) {
        let initial = self.current_view_name();
        let input = cx.new(|cx| RenameInput::new_cell_selected(&initial, cx));
        let subscription =
            cx.subscribe(&input, |view: &mut Self, input, event: &RenameEvent, cx| {
                view.on_view_rename_event(&input, event, cx);
            });
        self.view_rename_input = Some(input);
        self._view_rename_events = Some(subscription);
        self.view_rename_error = None;
    }

    /// 聚焦重命名输入框（动作按钮 / 输入框重建后）。
    fn focus_view_rename_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = &self.view_rename_input {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    /// 收起重命名输入框（丢弃草稿与错误提示；订阅随 drop 失效）。
    fn close_view_rename_input(&mut self) {
        self.view_rename_input = None;
        self._view_rename_events = None;
        self.view_rename_error = None;
    }

    /// 视图类型图标（视图选择器 / 视图下拉共用；`map` 与未知类型回退表格图标）。
    fn view_type_icon(view_type: &ViewType) -> &'static str {
        match view_type {
            ViewType::Table => "▦",
            ViewType::Cards => "▤",
            ViewType::List => "☰",
            ViewType::Kanban => "▥",
            ViewType::Map | ViewType::Unknown(_) => "▦",
        }
    }

    /// 视图下拉的搜索词（trim + 小写；空串 = 不过滤）。
    fn view_search_needle(&self) -> String {
        self.view_search.trim().to_lowercase()
    }

    /// 视图是否通过下拉搜索过滤（按名称忽略大小写；无名视图回退类型展示名）。
    fn view_search_visible(&self, index: usize) -> bool {
        let needle = self.view_search_needle();
        if needle.is_empty() {
            return true;
        }
        self.document.views().get(index).is_some_and(|view| {
            let label = view
                .name
                .clone()
                .unwrap_or_else(|| view.view_type.to_string());
            label.to_lowercase().contains(&needle)
        })
    }

    /// 收起视图下拉的搜索词与所有子菜单（关闭面板 / 切换视图 / 重载文档）。
    fn reset_view_dropdown(&mut self) {
        self.view_search.clear();
        self.view_search_input = None;
        self._view_search_events = None;
        self.view_add_menu = false;
        self.view_config_open = false;
        self.view_config_menu = false;
        self.view_layout_menu = false;
        self.view_row_height_menu = false;
    }

    /// 重建视图下拉搜索框（`RenameInput` 不可外部改文本；IME 走同一实现）。
    fn rebuild_view_search_input(&mut self, cx: &mut Context<Self>) {
        let initial = self.view_search.clone();
        let input = cx.new(|cx| RenameInput::new_cell_at_end(&initial, cx));
        let subscription =
            cx.subscribe(&input, |view: &mut Self, input, event: &RenameEvent, cx| {
                view.on_view_search_event(&input, event, cx);
            });
        self.view_search_input = Some(input);
        self._view_search_events = Some(subscription);
    }

    /// 聚焦视图下拉搜索框（打开下拉时）。
    fn focus_view_search_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = &self.view_search_input {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    /// 视图下拉搜索框事件：输入实时过滤、Esc 关闭下拉、Enter 只保留过滤词。
    ///
    /// 失焦（`Blur`）不算取消：点列表项 / 「＋ 添加视图」都会先失焦。
    fn on_view_search_event(
        &mut self,
        input: &Entity<RenameInput>,
        event: &RenameEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            RenameEvent::Commit(text) => {
                self.view_search = text.clone();
                cx.notify();
            }
            RenameEvent::Changed => {
                self.view_search = input.read(cx).text().to_owned();
                cx.notify();
            }
            RenameEvent::Cancel => {
                self.panel = None;
                self.reset_view_dropdown();
                cx.notify();
            }
            RenameEvent::Blank | RenameEvent::Blur | RenameEvent::Advance { .. } => {}
        }
    }

    /// 打开「配置视图」面板（视图下拉当前项右侧 `›`）：自动进入名称行内输入。
    pub fn open_view_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.document.view().is_none() {
            return;
        }
        self.view_config_open = true;
        self.view_config_menu = false;
        self.view_layout_menu = false;
        self.view_row_height_menu = false;
        self.view_add_menu = false;
        self.view_search.clear();
        self.view_search_input = None;
        self._view_search_events = None;
        self.begin_view_rename(window, cx);
        cx.notify();
    }

    /// `‹ 配置视图`：回到视图下拉（丢弃未提交的重命名草稿）。
    pub fn close_view_config(&mut self, cx: &mut Context<Self>) {
        self.view_config_open = false;
        self.view_config_menu = false;
        self.view_layout_menu = false;
        self.view_row_height_menu = false;
        self.close_view_rename_input();
        // 回到下拉后搜索框必须可用（配置视图期间它被卸载）。
        self.rebuild_view_search_input(cx);
        cx.notify();
    }

    /// `×`：关闭整个视图面板（收起搜索与所有子菜单）。
    fn close_view_panel(&mut self, cx: &mut Context<Self>) {
        self.panel = None;
        self.reset_view_dropdown();
        self.close_view_rename_input();
        cx.notify();
    }

    /// 「＋ 添加视图」：展开 / 收起 4 种布局菜单。
    pub fn toggle_view_add_menu(&mut self, cx: &mut Context<Self>) {
        self.view_add_menu = !self.view_add_menu;
        self.view_config_menu = false;
        self.view_layout_menu = false;
        self.view_row_height_menu = false;
        cx.notify();
    }

    /// 配置视图 ⋮ 菜单：展开 / 收起。
    pub fn toggle_view_config_menu(&mut self, cx: &mut Context<Self>) {
        self.view_config_menu = !self.view_config_menu;
        self.view_layout_menu = false;
        self.view_row_height_menu = false;
        cx.notify();
    }

    /// 配置视图「布局」下拉：展开 / 收起。
    pub fn toggle_view_layout_menu(&mut self, cx: &mut Context<Self>) {
        self.view_layout_menu = !self.view_layout_menu;
        self.view_config_menu = false;
        self.view_row_height_menu = false;
        cx.notify();
    }

    /// 配置视图「行高」下拉：展开 / 收起。
    pub fn toggle_view_row_height_menu(&mut self, cx: &mut Context<Self>) {
        self.view_row_height_menu = !self.view_row_height_menu;
        self.view_config_menu = false;
        self.view_layout_menu = false;
        cx.notify();
    }

    /// 选择视图布局 → `SetType`（写回 `.base`）。
    pub fn select_view_layout(&mut self, view_type: ViewType, cx: &mut Context<Self>) {
        self.view_layout_menu = false;
        let index = self.document.view_index();
        self.emit_doc_change(ViewDocChange::SetType { index, view_type }, cx);
        cx.notify();
    }

    /// 会话内行高（**不写回**；只影响表格行 / 列表行）。
    pub fn set_row_height(&mut self, row_height: RowHeight, cx: &mut Context<Self>) {
        self.row_height = row_height;
        self.view_row_height_menu = false;
        cx.notify();
    }

    /// 会话内默认视图（**不写回**；⋮ 菜单显示 ✓）。
    pub fn set_default_view(&mut self, cx: &mut Context<Self>) {
        self.default_view = Some(self.document.view_index());
        self.view_config_menu = false;
        cx.notify();
    }

    /// ⋮ 菜单「复制视图」：收起菜单后复用 [`Self::duplicate_view`]。
    fn menu_duplicate_view(&mut self, cx: &mut Context<Self>) {
        self.view_config_menu = false;
        self.duplicate_view(cx);
        cx.notify();
    }

    /// ⋮ 菜单「删除视图」：收起菜单后复用 [`Self::delete_view`]（最后一个视图不发事件）。
    fn menu_delete_view(&mut self, cx: &mut Context<Self>) {
        self.view_config_menu = false;
        self.delete_view(cx);
        cx.notify();
    }

    /// 校验重命名草稿（trim 非空 / 字符数上限 / 与其它视图名大小写不敏感去重）。
    fn validate_view_rename(&self, raw: &str) -> Result<String, ViewRenameError> {
        let names: Vec<Option<String>> = self
            .document
            .views()
            .iter()
            .map(|view| view.name.clone())
            .collect();
        validate_view_rename(&names, self.document.view_index(), raw)
    }

    /// 重命名输入框事件：Enter 校验后写回、Esc / 失焦取消、输入实时同步（无草稿）。
    ///
    /// 校验失败**保持输入态**并显示错误提示（用户可继续修改），不写回。
    fn on_view_rename_event(
        &mut self,
        _input: &Entity<RenameInput>,
        event: &RenameEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            RenameEvent::Commit(text) => match self.validate_view_rename(text) {
                Ok(name) => {
                    let index = self.document.view_index();
                    self.close_view_rename_input();
                    self.emit_doc_change(ViewDocChange::Rename { index, name }, cx);
                    cx.notify();
                }
                Err(error) => {
                    self.view_rename_error = Some(error);
                    cx.notify();
                }
            },
            // `RenameInput` 的 Title 语义在空白输入时发 `Blank`；本输入框是 Cell 语义
            // （允许空串），正常走 `Commit("")`，这里兜底成同一个空名错误。
            RenameEvent::Blank => {
                self.view_rename_error = Some(ViewRenameError::Empty);
                cx.notify();
            }
            RenameEvent::Cancel | RenameEvent::Blur => {
                self.close_view_rename_input();
                cx.notify();
            }
            RenameEvent::Changed | RenameEvent::Advance { .. } => {}
        }
    }

    /// 工具条：第一行动作行 + 至多一个内联面板。
    fn render_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut row = div()
            .id("base-toolbar-row")
            .debug_selector(|| "base-toolbar-row".to_string())
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .py_1();
        row = row
            .child(self.render_view_selector(cx))
            .child(self.render_result_count())
            .child(div().flex_1())
            .child(self.panel_action_button(
                BasePanel::Sort,
                "base-action-sort",
                t(msg::bases::ACTION_SORT),
                cx,
            ))
            .child(self.panel_action_button(
                BasePanel::Group,
                "base-action-group",
                t(msg::bases::ACTION_GROUP),
                cx,
            ))
            .child(self.panel_action_button(
                BasePanel::Filter,
                "base-action-filter",
                t(msg::bases::ACTION_FILTER),
                cx,
            ))
            .child(self.panel_action_button(
                BasePanel::Properties,
                "base-action-properties",
                t(msg::bases::ACTION_PROPERTIES),
                cx,
            ))
            .child(self.panel_action_button(
                BasePanel::Search,
                "base-action-search",
                t(msg::bases::ACTION_SEARCH),
                cx,
            ))
            .child(Self::panel_text_button(
                "base-action-new-note",
                t(msg::bases::ACTION_NEW_NOTE),
                cx,
                |view, _window, cx| view.click_new_note(cx),
            ));
        if self.embedded {
            row = row.child(Self::panel_text_button(
                "base-action-edit-source",
                "</>".to_owned(),
                cx,
                |_view, _window, cx| cx.emit(BaseEvent::EditSourceRequested),
            ));
        }

        let mut toolbar = div()
            .id("base-toolbar")
            .debug_selector(|| "base-toolbar".to_string())
            .flex()
            .flex_col()
            .flex_shrink_0()
            .border_b(px(1.0))
            .border_color(theme.border)
            .bg(theme.surface_muted)
            .child(row);
        if let Some(panel) = self.panel {
            toolbar = toolbar.child(self.render_panel(panel, cx));
        }
        toolbar.into_any_element()
    }

    /// 视图选择器按钮（布局图标 + 当前视图名 + `⌄`）→ 展开视图下拉。
    fn render_view_selector(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let active = self.panel == Some(BasePanel::View);
        div()
            .id("base-view-selector")
            .debug_selector(|| "base-view-selector".to_string())
            .h(px(24.0))
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .rounded_sm()
            .text_size(px(12.0))
            .text_color(if active { theme.accent } else { theme.text })
            .cursor_pointer()
            .when(active, |this| this.bg(theme.hover_bg))
            .hover(|style| style.bg(theme.hover_bg))
            .child(SharedString::from(self.view_selector_label()))
            .on_click(cx.listener(|view, _event: &ClickEvent, window, cx| {
                view.toggle_panel(BasePanel::View, cx);
                // 打开下拉即聚焦搜索框：键入直接过滤视图名（IME 走 RenameInput）。
                if view.panel == Some(BasePanel::View) && !view.view_config_open {
                    view.focus_view_search_input(window, cx);
                }
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    /// 视图选择器文案：布局图标 + 当前视图名 + `⌄`，无名字时回退 `视图 N ⌄`。
    fn view_selector_label(&self) -> String {
        let index = self.document.view_index();
        match self.document.view() {
            Some(view) => {
                let name = view
                    .name
                    .clone()
                    .unwrap_or_else(|| view.view_type.to_string());
                format!("{} {name} ⌄", Self::view_type_icon(&view.view_type))
            }
            None => t_with(
                msg::bases::VIEW_SELECTOR,
                &[("count", &(index + 1).to_string())],
            ),
        }
    }

    /// 结果计数（`N 个结果`；搜索过滤后是可见行数）。
    fn render_result_count(&self) -> AnyElement {
        let theme = crate::theme::current_theme();
        let count = self.visible_row_indices().len().to_string();
        div()
            .id("base-result-count")
            .debug_selector(|| "base-result-count".to_string())
            .h(px(24.0))
            .flex()
            .items_center()
            .px_1()
            .text_size(px(11.0))
            .text_color(theme.text_muted)
            .child(SharedString::from(t_with(
                msg::bases::RESULT_COUNT,
                &[("count", &count)],
            )))
            .into_any_element()
    }

    /// 动作按钮（点击切换面板；当前面板 / 搜索生效时高亮）。
    fn panel_action_button(
        &self,
        panel: BasePanel,
        selector: &'static str,
        label: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = crate::theme::current_theme();
        let active = self.panel_action_active(panel);
        div()
            .id(selector)
            .debug_selector(move || selector.to_string())
            .h(px(24.0))
            .flex()
            .items_center()
            .px_2()
            .rounded_sm()
            .text_size(px(12.0))
            .text_color(if active { theme.accent } else { theme.text })
            .cursor_pointer()
            .when(active, |this| this.bg(theme.hover_bg))
            .hover(|style| style.bg(theme.hover_bg))
            .child(SharedString::from(label))
            .on_click(cx.listener(move |view, _event: &ClickEvent, window, cx| {
                view.toggle_panel(panel, cx);
                view.focus_panel_input(window, cx);
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    /// 工具条动作是否处于「已启用」高亮态。
    ///
    /// 除了面板展开，已配置的排序/分组/筛选/搜索也要高亮（对齐 Obsidian：功能
    /// 开启后文字变强调色）；属性/视图没有独立的“已配置”语义，只在面板展开时高亮。
    fn panel_action_active(&self, panel: BasePanel) -> bool {
        if self.panel == Some(panel) {
            return true;
        }
        match panel {
            BasePanel::Sort => !self.document.sort_specs().is_empty(),
            BasePanel::Group => self.group_by().is_some(),
            BasePanel::Filter => self
                .document
                .view()
                .and_then(|view| view.filters.as_ref())
                .is_some(),
            BasePanel::Search => !self.search.is_empty(),
            BasePanel::View | BasePanel::Properties => false,
        }
    }

    /// 内联面板（工具条下方；同一时间只渲染一个）。
    fn render_panel(&self, panel: BasePanel, cx: &mut Context<Self>) -> AnyElement {
        match panel {
            BasePanel::View => self.render_view_panel(cx),
            BasePanel::Sort => self.render_sort_panel(cx),
            BasePanel::Group => self.render_group_panel(cx),
            BasePanel::Filter => self.render_filter_panel(cx),
            BasePanel::Properties => self.render_properties_panel(cx),
            BasePanel::Search => self.render_search_panel(cx),
        }
    }

    /// 面板容器（统一边框 / 内边距 / 底色；`flex_shrink_0` 保证弹层展开时
    /// 表格区让位而不是覆盖）。
    fn panel_container(selector: &'static str) -> gpui::Stateful<gpui::Div> {
        let theme = crate::theme::current_theme();
        div()
            .id(selector)
            .debug_selector(move || selector.to_string())
            .flex()
            .flex_col()
            .gap_1()
            .px_2()
            .py_1()
            .flex_shrink_0()
            .border_t(px(1.0))
            .border_color(theme.border)
            .bg(theme.surface)
    }

    /// 面板标题。
    fn panel_title(label: String) -> AnyElement {
        let theme = crate::theme::current_theme();
        div()
            .text_size(px(12.0))
            .text_color(theme.text)
            .child(SharedString::from(label))
            .into_any_element()
    }

    /// 面板提示（弱化文字）。
    fn panel_hint(label: String) -> AnyElement {
        let theme = crate::theme::current_theme();
        div()
            .text_size(px(11.0))
            .text_color(theme.text_muted)
            .child(SharedString::from(label))
            .into_any_element()
    }

    /// 面板文字按钮（固定高度 + hover 底色 + 左键点击）。
    fn panel_text_button(
        selector: impl Into<String>,
        label: String,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let theme = crate::theme::current_theme();
        let selector = selector.into();
        div()
            .id(selector.clone())
            .debug_selector(move || selector.clone())
            .h(px(24.0))
            .flex()
            .items_center()
            .px_2()
            .rounded_sm()
            .text_size(px(12.0))
            .text_color(theme.text)
            .cursor_pointer()
            .hover(|style| style.bg(theme.hover_bg))
            .child(SharedString::from(label))
            .on_click(cx.listener(move |view, _event: &ClickEvent, window, cx| {
                on_click(view, window, cx);
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    /// 面板图标按钮（↑ / ↓ / × 等；selector 带属性名 / 下标）。
    fn panel_icon_button(
        selector: String,
        label: String,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let theme = crate::theme::current_theme();
        div()
            .id(selector.clone())
            .debug_selector(move || selector)
            .h(px(20.0))
            .min_w(px(20.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .text_size(px(11.0))
            .text_color(theme.text_muted)
            .cursor_pointer()
            .hover(|style| style.bg(theme.hover_bg).text_color(theme.text))
            .child(SharedString::from(label))
            .on_click(cx.listener(move |view, _event: &ClickEvent, window, cx| {
                on_click(view, window, cx);
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    /// 面板输入框（`RenameInput`：Enter 提交 / Esc 取消 / IME）。
    fn render_panel_input(
        &self,
        input: &Entity<RenameInput>,
        selector: &'static str,
    ) -> AnyElement {
        let theme = crate::theme::current_theme();
        div()
            .id(selector)
            .debug_selector(move || selector.to_string())
            .h(px(24.0))
            .w(px(260.0))
            .px_2()
            .rounded_sm()
            .border(px(1.0))
            .border_color(theme.input_border)
            .bg(theme.input_bg)
            .child(input.clone())
            .into_any_element()
    }

    /// View 面板：视图列表（`base-tab-{i}`）+「编辑源码」。
    /// View 面板：视图下拉（搜索 + 视图列表 + 「＋ 添加视图」+「编辑源码」）或
    /// 「配置视图」子页面（同一面板内切换，不新开面板）。
    fn render_view_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.view_config_open {
            return self.render_view_config_panel(cx);
        }
        let theme = crate::theme::current_theme();
        let mut panel = Self::panel_container("base-panel-view");
        panel = panel.child(self.render_view_search_box());
        let mut matched = 0_usize;
        for (index, view) in self.document.views().iter().enumerate() {
            if !self.view_search_visible(index) {
                continue;
            }
            matched += 1;
            let label = view
                .name
                .clone()
                .unwrap_or_else(|| view.view_type.to_string());
            let icon = Self::view_type_icon(&view.view_type);
            let active = index == self.document.view_index();
            let tab = div()
                .id(format!("base-tab-{index}"))
                .debug_selector(move || format!("base-tab-{index}"))
                .flex_1()
                .min_w(px(0.0))
                .h(px(24.0))
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .rounded_sm()
                .text_size(px(12.0))
                .cursor_pointer()
                .when(active, |this| {
                    this.bg(theme.sidebar_selected_bg).text_color(theme.text)
                })
                .when(!active, |this| this.text_color(theme.text_muted))
                .hover(|style| style.bg(theme.hover_bg))
                .child(SharedString::from(icon))
                .child(SharedString::from(label))
                .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                    view.click_view_tab(index, cx);
                    cx.stop_propagation();
                }));
            let mut row = div().flex().flex_row().items_center().gap_1().child(tab);
            // 当前视图右侧 `›` 进入「配置视图」（切换视图会关闭面板，所以只给当前项）。
            if active {
                row = row.child(Self::panel_icon_button(
                    "base-view-config-open".to_string(),
                    "›".to_string(),
                    cx,
                    |view, window, cx| view.open_view_config(window, cx),
                ));
            }
            panel = panel.child(row);
        }
        if matched == 0 {
            panel = panel.child(Self::panel_hint(t(msg::bases::VIEW_SEARCH_EMPTY)));
        }
        panel = panel.child(Self::panel_text_button(
            "base-view-add",
            t(msg::bases::VIEW_ADD),
            cx,
            |view, _window, cx| view.toggle_view_add_menu(cx),
        ));
        if self.view_add_menu {
            for view_type in ViewTypeOption::ALL {
                let selector = format!("base-view-add-{}", view_type.as_str());
                let label = format!(
                    "{} {}",
                    Self::view_type_icon(&view_type),
                    ViewTypeOption::label(&view_type)
                );
                panel = panel.child(Self::panel_text_button(
                    selector,
                    label,
                    cx,
                    move |view, _window, cx| view.add_view_of_type(view_type.clone(), cx),
                ));
            }
        }
        let toggle_label = match self.document.mode() {
            BaseMode::Table => t(msg::bases::EDIT_SOURCE),
            BaseMode::Source => t(msg::bases::TABLE_VIEW),
        };
        panel
            .child(Self::panel_text_button(
                "base-source-toggle",
                toggle_label,
                cx,
                |view, _window, cx| view.click_source_toggle(cx),
            ))
            .into_any_element()
    }

    /// 视图下拉顶部搜索框（`base-view-search`；自绘 IME 输入 + 占位提示）。
    fn render_view_search_box(&self) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut search = div()
            .id("base-view-search")
            .debug_selector(|| "base-view-search".to_string())
            .relative()
            .h(px(24.0))
            .w(px(260.0))
            .px_2()
            .rounded_sm()
            .border(px(1.0))
            .border_color(theme.input_border)
            .bg(theme.input_bg)
            .overflow_hidden();
        if self.view_search.is_empty() {
            search = search.child(
                div()
                    .absolute()
                    .left(px(8.0))
                    .top(px(4.0))
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(t(msg::bases::VIEW_SEARCH_PLACEHOLDER))),
            );
        }
        if let Some(input) = &self.view_search_input {
            search = search.child(input.clone());
        }
        search.into_any_element()
    }

    /// 「配置视图」面板：`‹ 配置视图` + ⋮ + ×；名称 / 布局 / 行高。
    fn render_view_config_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut panel = Self::panel_container("base-view-config");
        panel = panel.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(Self::panel_text_button(
                    "base-view-config-back",
                    format!("‹ {}", t(msg::bases::VIEW_CONFIG)),
                    cx,
                    |view, _window, cx| view.close_view_config(cx),
                ))
                .child(div().flex_1())
                .child(Self::panel_icon_button(
                    "base-view-config-menu".to_string(),
                    "⋮".to_string(),
                    cx,
                    |view, _window, cx| view.toggle_view_config_menu(cx),
                ))
                .child(Self::panel_icon_button(
                    "base-view-config-close".to_string(),
                    "×".to_string(),
                    cx,
                    |view, _window, cx| view.close_view_panel(cx),
                )),
        );
        if self.view_config_menu {
            panel = panel.child(self.render_view_config_menu(cx));
        }
        // 名称：行内输入框（编辑态）或回退按钮（Esc / 失焦取消后重新进入）。
        let mut name_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(Self::panel_label(t(msg::bases::VIEW_NAME)));
        if let Some(input) = &self.view_rename_input {
            name_row = name_row.child(self.render_panel_input(input, "base-view-rename-input"));
        } else {
            name_row = name_row.child(Self::panel_text_button(
                "base-view-rename",
                self.current_view_name(),
                cx,
                |view, window, cx| view.begin_view_rename(window, cx),
            ));
        }
        panel = panel.child(name_row);
        if let Some(error) = self.view_rename_error {
            panel = panel.child(
                div()
                    .id("base-view-rename-error")
                    .debug_selector(|| "base-view-rename-error".to_string())
                    .text_size(px(11.0))
                    .text_color(theme.danger)
                    .child(SharedString::from(t(error.message_id()))),
            );
        }
        // 布局：当前布局 + ⌄ → 4 种布局（选择发 `SetType`）。
        let layout_label = self
            .document
            .view()
            .map(|view| ViewTypeOption::label(&view.view_type))
            .unwrap_or_default();
        panel = panel.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(Self::panel_label(t(msg::bases::VIEW_LAYOUT)))
                .child(Self::panel_text_button(
                    "base-view-layout",
                    format!("{layout_label} ⌄"),
                    cx,
                    |view, _window, cx| view.toggle_view_layout_menu(cx),
                )),
        );
        if self.view_layout_menu {
            for view_type in ViewTypeOption::ALL {
                let selector = format!("base-view-layout-{}", view_type.as_str());
                let label = format!(
                    "{} {}",
                    Self::view_type_icon(&view_type),
                    ViewTypeOption::label(&view_type)
                );
                panel = panel.child(Self::panel_text_button(
                    selector,
                    label,
                    cx,
                    move |view, _window, cx| view.select_view_layout(view_type.clone(), cx),
                ));
            }
        }
        // 行高：会话内 UI 状态（不写回 `.base`）。
        panel = panel.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(Self::panel_label(t(msg::bases::VIEW_ROW_HEIGHT)))
                .child(Self::panel_text_button(
                    "base-view-row-height",
                    format!("{} ⌄", self.row_height.label()),
                    cx,
                    |view, _window, cx| view.toggle_view_row_height_menu(cx),
                )),
        );
        if self.view_row_height_menu {
            for row_height in RowHeight::ALL {
                let selector = format!("base-view-row-height-{}", row_height.id());
                panel = panel.child(Self::panel_text_button(
                    selector,
                    row_height.label(),
                    cx,
                    move |view, _window, cx| view.set_row_height(row_height, cx),
                ));
            }
        }
        panel.into_any_element()
    }

    /// 配置视图 ⋮ 菜单：默认视图（会话内 ✓）/ 复制 / 删除（仅剩 1 个禁用）。
    fn render_view_config_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let index = self.document.view_index();
        let default_label = if self.default_view == Some(index) {
            format!("✓ {}", t(msg::bases::VIEW_DEFAULT))
        } else {
            t(msg::bases::VIEW_DEFAULT)
        };
        let mut menu = div()
            .id("base-view-config-menu-items")
            .debug_selector(|| "base-view-config-menu-items".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .child(Self::panel_text_button(
                "base-view-menu-default",
                default_label,
                cx,
                |view, _window, cx| view.set_default_view(cx),
            ))
            .child(Self::panel_text_button(
                "base-view-menu-duplicate",
                t(msg::bases::VIEW_DUPLICATE),
                cx,
                |view, _window, cx| view.menu_duplicate_view(cx),
            ));
        let enabled = self.document.views().len() > 1;
        let mut delete = div()
            .id("base-view-menu-delete")
            .debug_selector(|| "base-view-menu-delete".to_string())
            .h(px(24.0))
            .flex()
            .items_center()
            .px_2()
            .rounded_sm()
            .text_size(px(12.0))
            .text_color(if enabled {
                theme.danger
            } else {
                theme.text_muted
            })
            .child(SharedString::from(t(msg::bases::VIEW_DELETE)));
        if enabled {
            delete = delete
                .cursor_pointer()
                .hover(|style| style.bg(theme.hover_bg));
            delete = delete.on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
                view.menu_delete_view(cx);
                cx.stop_propagation();
            }));
        }
        menu = menu.child(delete);
        menu.into_any_element()
    }

    /// 配置视图行标签（名称 / 布局 / 行高）。
    fn panel_label(label: String) -> AnyElement {
        let theme = crate::theme::current_theme();
        div()
            .w(px(64.0))
            .flex_shrink_0()
            .text_size(px(11.0))
            .text_color(theme.text_muted)
            .child(SharedString::from(label))
            .into_any_element()
    }

    /// Sort 面板：当前排序（属性 + 方向 + 删除）+ 添加输入 + 清除。
    fn render_sort_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut panel = Self::panel_container("base-panel-sort")
            .child(Self::panel_title(t(msg::bases::PANEL_SORT)));
        let sort = self.document.sort_specs();
        if sort.is_empty() {
            panel = panel.child(Self::panel_hint(t(msg::bases::SORT_EMPTY)));
        } else {
            for spec in sort {
                let property = spec.property.clone();
                let direction = spec.direction;
                let row_selector = property.clone();
                let direction_property = property.clone();
                let remove_property = property.clone();
                panel = panel.child(
                    div()
                        .id(format!("base-sort-row-{property}"))
                        .debug_selector(move || format!("base-sort-row-{row_selector}"))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .h(px(24.0))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.0))
                                .text_color(theme.text)
                                .child(SharedString::from(property.clone())),
                        )
                        .child(Self::panel_icon_button(
                            format!("base-sort-direction-{property}"),
                            sort_arrow(direction).to_owned(),
                            cx,
                            move |view, _window, cx| {
                                view.click_sort_direction(&direction_property, cx);
                            },
                        ))
                        .child(Self::panel_icon_button(
                            format!("base-sort-remove-{property}"),
                            "×".to_owned(),
                            cx,
                            move |view, _window, cx| view.remove_sort(&remove_property, cx),
                        )),
                );
            }
        }
        if let Some(input) = &self.panel_input {
            panel = panel.child(self.render_panel_input(input, "base-sort-input"));
        } else {
            panel = panel.child(Self::panel_text_button(
                "base-sort-add",
                t(msg::bases::ADD_SORT),
                cx,
                |view, window, cx| view.open_panel_input(window, cx),
            ));
        }
        if !sort.is_empty() {
            panel = panel.child(Self::panel_text_button(
                "base-sort-clear",
                t(msg::bases::CLEAR),
                cx,
                |view, _window, cx| view.clear_sort(cx),
            ));
        }
        panel.into_any_element()
    }

    /// Group 面板：`groupBy` 只读展示 + 「分组编辑请用源码模式」。
    fn render_group_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut panel = Self::panel_container("base-panel-group")
            .child(Self::panel_title(t(msg::bases::PANEL_GROUP)));
        let property_label = self.group_by().map_or_else(
            || t(msg::bases::GROUP_NONE).to_owned(),
            |(property, _)| t_with(msg::bases::GROUP_PROPERTY, &[("name", &property)]).to_owned(),
        );
        panel = panel.child(Self::panel_text_button(
            "base-group-property",
            property_label,
            cx,
            |view, _window, cx| view.cycle_group_property(cx),
        ));
        if let Some((_, direction)) = self.group_by() {
            panel = panel.child(Self::panel_text_button(
                "base-group-direction",
                t(match direction {
                    SortDirection::Asc => msg::bases::SORT_ASC,
                    SortDirection::Desc => msg::bases::SORT_DESC,
                }),
                cx,
                |view, _window, cx| view.toggle_group_direction(cx),
            ));
        }
        let limit_label = match self.document.view().and_then(|view| view.limit) {
            Some(limit) => {
                t_with(msg::bases::GROUP_LIMIT, &[("name", &limit.to_string())]).to_owned()
            }
            None => t(msg::bases::GROUP_LIMIT_NONE).to_owned(),
        };
        panel
            .child(Self::panel_text_button(
                "base-group-limit",
                limit_label,
                cx,
                |view, _window, cx| view.cycle_limit(cx),
            ))
            .child(Self::panel_hint(t(msg::bases::GROUP_CYCLE_HINT)))
            .into_any_element()
    }

    /// Filter 面板：**结构化构建器**（组合器 + 条件行 + 「＋ 添加筛选器」）。
    ///
    /// 现有筛选只要有一条解析不了（`or` / `not` 嵌套、非 12 种操作符的表达式、裸标识符值
    /// 等）就退回只读形态：chips + 「编辑源码」提示，不丢用户内容、也不猜语义。
    fn render_filter_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut panel = Self::panel_container("base-panel-filter")
            .child(Self::panel_title(t(msg::bases::PANEL_FILTER)));
        if !self.filter_editable {
            for (index, statement) in self.filter_chips().iter().enumerate() {
                panel = panel.child(self.render_filter_chip(index, statement, cx));
            }
            return panel
                .child(
                    div()
                        .id("base-filters-read-only")
                        .debug_selector(|| "base-filters-read-only".to_string())
                        .h(px(24.0))
                        .flex()
                        .items_center()
                        .px_1()
                        .text_size(px(11.0))
                        .text_color(crate::theme::current_theme().text_muted)
                        .child(SharedString::from(t(msg::bases::FILTERS_READ_ONLY))),
                )
                .into_any_element();
        }
        panel = panel.child(self.render_filter_combinator(cx));
        if self.filter_tree.is_empty() {
            panel = panel.child(Self::panel_hint(t(msg::bases::FILTER_EMPTY)));
        }
        let mut flat_index = 0;
        for (index, child) in self.filter_tree.root().children.iter().enumerate() {
            let mut prefix = Vec::new();
            panel = panel.child(self.render_filter_entry(
                &mut prefix,
                index,
                child,
                &mut flat_index,
                cx,
            ));
        }
        let mut actions = div().flex().flex_row().gap_2();
        actions = actions.child(Self::panel_text_button(
            "base-filter-add",
            t(msg::bases::ADD_FILTER),
            cx,
            |view, window, cx| {
                view.add_filter_condition(cx);
                view.focus_filter_property_input(window, cx);
            },
        ));
        actions = actions.child(Self::panel_text_button(
            "base-filter-add-group",
            t(msg::bases::ADD_FILTER_GROUP),
            cx,
            |view, window, cx| {
                let _ = view.add_filter_group(&[], cx);
                view.focus_filter_property_input(window, cx);
            },
        ));
        panel = panel.child(actions);
        if let Some(index) = self.filter_property_picker {
            panel = panel.child(self.render_filter_property_picker(index, cx));
        }
        if let Some(index) = self.filter_operator_picker {
            panel = panel.child(self.render_filter_operator_picker(index, cx));
        }
        panel.into_any_element()
    }

    /// 渲染树中的一个节点（条件行或子组）；`prefix` 是父节点路径。
    ///
    /// `flat_index` 与 [`Self::filter_conditions`] 的 DFS 顺序一致，选择器/编辑按它
    /// 定位；子组递归渲染并缩进。
    fn render_filter_entry(
        &self,
        prefix: &mut Vec<usize>,
        index: usize,
        node: &FilterNode,
        flat_index: &mut usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        prefix.push(index);
        let element = match node {
            FilterNode::Stmt { .. } => {
                let row = self.render_filter_condition(*flat_index, cx);
                *flat_index += 1;
                row
            }
            _ => {
                let path = prefix.clone();
                self.render_filter_group(&path, node, prefix, flat_index, cx)
            }
        };
        prefix.pop();
        element
    }

    /// 渲染一个嵌套子组：组合器行（可点循环）+ 子节点 + 组内添加按钮 + 删除。
    fn render_filter_group(
        &self,
        group_path: &[usize],
        node: &FilterNode,
        prefix: &mut Vec<usize>,
        flat_index: &mut usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = crate::theme::current_theme();
        let path_key = filter_path_key(group_path);
        let group_selector = format!("base-filter-group-{path_key}");
        let combinator_selector = format!("base-filter-group-combinator-{path_key}");
        let remove_selector = format!("base-filter-group-remove-{path_key}");
        let add_condition_selector = format!("base-filter-group-add-condition-{path_key}");
        let add_group_selector = format!("base-filter-group-add-group-{path_key}");
        let combinator = FilterCombinator::from_filter_node(node).unwrap_or(FilterCombinator::All);
        let cycle_path = group_path.to_vec();
        let remove_path = group_path.to_vec();
        let add_condition_path = group_path.to_vec();
        let add_group_path = group_path.to_vec();
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(Self::panel_text_button(
                combinator_selector,
                combinator.label(),
                cx,
                move |view, _window, cx| {
                    view.cycle_filter_group_combinator(&cycle_path, cx);
                },
            ))
            .child(div().flex_1())
            .child(Self::panel_icon_button(
                remove_selector,
                "×".to_owned(),
                cx,
                move |view, _window, cx| view.remove_filter_group(&remove_path, cx),
            ));
        let mut container = div()
            .id(group_selector.clone())
            .debug_selector(move || group_selector.clone())
            .flex()
            .flex_col()
            .gap_1()
            .ml_3()
            .pl_2()
            .border_l(px(1.0))
            .border_color(theme.border)
            .child(header);
        for (index, child) in filter_node_items(node).iter().enumerate() {
            container =
                container.child(self.render_filter_entry(prefix, index, child, flat_index, cx));
        }
        let actions = div()
            .flex()
            .flex_row()
            .gap_2()
            .child(Self::panel_text_button(
                add_condition_selector,
                t(msg::bases::ADD_FILTER),
                cx,
                move |view, window, cx| {
                    let _ = view.add_filter_condition_in_group(&add_condition_path, cx);
                    view.focus_filter_property_input(window, cx);
                },
            ))
            .child(Self::panel_text_button(
                add_group_selector,
                t(msg::bases::ADD_FILTER_GROUP),
                cx,
                move |view, window, cx| {
                    let _ = view.add_filter_group(&add_group_path, cx);
                    view.focus_filter_property_input(window, cx);
                },
            ));
        container.child(actions).into_any_element()
    }

    /// 组合器行（`base-filter-combinator`）：点击在「所有 / 任一 / 均不成立」间循环。
    fn render_filter_combinator(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        div()
            .id("base-filter-combinator")
            .debug_selector(|| "base-filter-combinator".to_string())
            .h(px(24.0))
            .flex()
            .items_center()
            .gap_1()
            .px_1()
            .rounded_sm()
            .text_size(px(12.0))
            .text_color(theme.text)
            .cursor_pointer()
            .hover(|style| style.bg(theme.hover_bg))
            .child(SharedString::from(self.filter_combinator.label()))
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(theme.text_muted)
                    .child(SharedString::from("⌄")),
            )
            .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
                view.cycle_filter_combinator(cx);
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    /// 一条筛选条件行：`属性 操作符 值 ×`（空值判定隐藏值）。
    fn render_filter_condition(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(condition) = self.filter_conditions.get(index) else {
            return div().into_any_element();
        };
        let row_selector = format!("base-filter-condition-{index}");
        let value_picker_open = self.filter_value_picker == Some(index);
        let mut row = div()
            .id(row_selector.clone())
            .debug_selector(move || row_selector)
            .flex()
            .flex_row()
            .gap_1();
        // 值选择器在值列下方展开：该行改为自适应高度（其它行仍是 24px 单行）。
        if value_picker_open {
            row = row.items_start().min_h(px(24.0));
        } else {
            row = row.items_center().h(px(24.0));
        }
        row = row.child(Self::filter_field_button(
            format!("base-filter-property-{index}"),
            self.filter_property_label(&condition.property),
            false,
            cx,
            move |view, _window, cx| view.toggle_filter_property_picker(index, cx),
        ));
        let operator = condition.operator;
        row = row.child(Self::filter_field_button(
            format!("base-filter-operator-{index}"),
            operator.label(),
            false,
            cx,
            move |view, _window, cx| view.toggle_filter_operator_picker(index, cx),
        ));
        if operator.needs_value() {
            row = row.child(self.render_filter_value_field(index, condition, cx));
        }
        row.child(Self::panel_icon_button(
            format!("base-filter-remove-{index}"),
            "×".to_owned(),
            cx,
            move |view, _window, cx| view.remove_filter_condition(index, cx),
        ))
        .into_any_element()
    }

    /// 值输入（`base-filter-value-{i}`）：未编辑时是按钮，编辑时是 `RenameInput`。
    fn render_filter_value_field(
        &self,
        index: usize,
        condition: &FilterCondition,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = crate::theme::current_theme();
        let selector = format!("base-filter-value-{index}");
        let picker_open = self.filter_value_picker == Some(index);
        if !picker_open && self.filter_value_editor == Some(index) {
            if let Some(input) = &self.filter_value_input {
                return div()
                    .id(selector.clone())
                    .debug_selector(move || selector)
                    .h(px(24.0))
                    .w(px(160.0))
                    .px_2()
                    .rounded_sm()
                    .border(px(1.0))
                    .border_color(theme.accent)
                    .bg(theme.input_bg)
                    .child(input.clone())
                    .into_any_element();
            }
        }
        let choices = self.filter_value_choices(index);
        let has_choices = !choices.is_empty();
        let empty = condition.value.is_empty();
        // 有候选的属性（名称/路径/文件夹/标签/链接…）先给选择器；无候选只能手动输入。
        let label = if !empty {
            condition.value.clone()
        } else if has_choices {
            t(msg::bases::FILTER_VALUE_SELECT)
        } else {
            t(msg::bases::FILTER_VALUE)
        };
        let button =
            Self::filter_field_button(selector, label, empty, cx, move |view, window, cx| {
                if view.filter_value_choices(index).is_empty() {
                    view.open_filter_value_editor(index, cx);
                } else {
                    view.open_filter_value_picker(index, cx);
                }
                view.focus_filter_value_input(window, cx);
            });
        if !picker_open {
            return button;
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(button)
            .child(self.render_filter_value_picker(index, cx))
            .into_any_element()
    }

    /// 值选择器（`base-filter-value-picker`）：搜索框（固定）+ 有界滚动候选列表 +
    /// 底部「手动输入…」。
    fn render_filter_value_picker(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut picker = div()
            .id("base-filter-value-picker")
            .debug_selector(|| "base-filter-value-picker".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .p_1()
            .w(px(240.0))
            .flex_shrink_0()
            .rounded_sm()
            .border(px(1.0))
            .border_color(theme.border)
            .bg(theme.surface_muted);
        if let Some(input) = &self.filter_value_input {
            picker = picker.child(
                div()
                    .id("base-filter-value-search")
                    .debug_selector(|| "base-filter-value-search".to_string())
                    .h(px(24.0))
                    .w(px(220.0))
                    .px_2()
                    .rounded_sm()
                    .border(px(1.0))
                    .border_color(theme.input_border)
                    .bg(theme.input_bg)
                    .child(input.clone()),
            );
        }
        let choices = self.filter_value_visible_choices(index);
        let mut list = div()
            .id("base-filter-value-list")
            .debug_selector(|| "base-filter-value-list".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .max_h(px(200.0))
            .overflow_y_scroll()
            .flex_shrink_0();
        if choices.is_empty() {
            list = list.child(Self::panel_hint(t(msg::bases::FILTER_VALUE_EMPTY)));
        }
        for value in choices {
            let option_selector = format!("base-filter-value-option-{value}");
            // 根目录用空串表示（与求值语义一致），显示成 `/` 才能看见。
            let option_label = if value.is_empty() {
                "/".to_owned()
            } else {
                value.clone()
            };
            let option_value = value.clone();
            list = list.child(
                div()
                    .id(option_selector.clone())
                    .debug_selector(move || option_selector)
                    .h(px(24.0))
                    .flex()
                    .items_center()
                    .px_1()
                    .rounded_sm()
                    .text_size(px(12.0))
                    .text_color(theme.text)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover_bg))
                    .child(SharedString::from(option_label))
                    .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                        view.choose_filter_value(index, option_value.clone(), cx);
                        cx.stop_propagation();
                    })),
            );
        }
        picker
            .child(list)
            .child(Self::panel_text_button(
                "base-filter-value-manual",
                t(msg::bases::FILTER_VALUE_MANUAL),
                cx,
                move |view, window, cx| {
                    view.open_filter_value_editor(index, cx);
                    view.focus_filter_value_input(window, cx);
                },
            ))
            .into_any_element()
    }

    /// 属性弹层（`base-filter-property-picker`）：搜索框固定 + 有界滚动分组列表
    /// （标签左 / 表达式右）。
    fn render_filter_property_picker(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut picker = div()
            .id("base-filter-property-picker")
            .debug_selector(|| "base-filter-property-picker".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .p_1()
            .flex_shrink_0()
            .rounded_sm()
            .border(px(1.0))
            .border_color(theme.border)
            .bg(theme.surface_muted);
        if let Some(input) = &self.filter_property_input {
            picker = picker.child(
                div()
                    .id("base-filter-property-search")
                    .debug_selector(|| "base-filter-property-search".to_string())
                    .h(px(24.0))
                    .w(px(260.0))
                    .px_2()
                    .rounded_sm()
                    .border(px(1.0))
                    .border_color(theme.input_border)
                    .bg(theme.input_bg)
                    .child(input.clone()),
            );
        }
        let mut current_group: Option<String> = None;
        // 列表有界 + 可滚动：属性数量多（全部文件属性 + 笔记属性 + 公式）时不会
        // 一路排到窗口外（搜索框保持固定）。
        let mut list = div()
            .id("base-filter-property-list")
            .debug_selector(|| "base-filter-property-list".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .max_h(px(280.0))
            .overflow_y_scroll()
            .flex_shrink_0();
        for (expr, label) in &self.filter_property_catalog {
            if !self.filter_property_visible(expr, label) {
                continue;
            }
            let group = filter_property_group(expr);
            if current_group.as_deref() != Some(group.as_str()) {
                list = list.child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted)
                        .px_1()
                        .child(SharedString::from(group.clone())),
                );
                current_group = Some(group);
            }
            let option_selector = format!("base-filter-property-option-{expr}");
            let option_label = label.clone();
            let option_expr_label = expr.clone();
            let option_expr = expr.clone();
            list = list.child(
                div()
                    .id(option_selector.clone())
                    .debug_selector(move || option_selector)
                    .h(px(24.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover_bg))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.0))
                            .text_color(theme.text)
                            .child(SharedString::from(option_label)),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_muted)
                            .child(SharedString::from(option_expr_label)),
                    )
                    .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                        view.set_filter_property(index, option_expr.clone(), cx);
                        cx.stop_propagation();
                    })),
            );
        }
        picker.child(list).into_any_element()
    }

    /// 操作符弹层（`base-filter-operator-option-{op}`）：12 种操作符逐条列出（有界可滚动）。
    fn render_filter_operator_picker(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let picker = div()
            .id("base-filter-operator-picker")
            .debug_selector(|| "base-filter-operator-picker".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .p_1()
            .flex_shrink_0()
            .rounded_sm()
            .border(px(1.0))
            .border_color(theme.border)
            .bg(theme.surface_muted);
        let mut list = div()
            .id("base-filter-operator-list")
            .debug_selector(|| "base-filter-operator-list".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .max_h(px(240.0))
            .overflow_y_scroll()
            .flex_shrink_0();
        for operator in FilterOperator::ALL {
            let selector = format!("base-filter-operator-option-{}", operator.id());
            list = list.child(
                div()
                    .id(selector.clone())
                    .debug_selector(move || selector)
                    .h(px(24.0))
                    .flex()
                    .items_center()
                    .px_1()
                    .rounded_sm()
                    .text_size(px(12.0))
                    .text_color(theme.text)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover_bg))
                    .child(SharedString::from(operator.label()))
                    .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                        view.set_filter_operator(index, operator, cx);
                        cx.stop_propagation();
                    })),
            );
        }
        picker.child(list).into_any_element()
    }

    /// 动态 selector 的文字按钮（属性 / 操作符 / 值；`muted` = 空值占位）。
    fn filter_field_button(
        selector: String,
        label: String,
        muted: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let theme = crate::theme::current_theme();
        div()
            .id(selector.clone())
            .debug_selector(move || selector)
            .h(px(24.0))
            .flex()
            .items_center()
            .px_2()
            .rounded_sm()
            .border(px(1.0))
            .border_color(theme.input_border)
            .bg(theme.input_bg)
            .text_size(px(11.0))
            .text_color(if muted { theme.text_muted } else { theme.text })
            .cursor_pointer()
            .hover(|style| style.border_color(theme.accent))
            .child(SharedString::from(label))
            .on_click(cx.listener(move |view, _event: &ClickEvent, window, cx| {
                on_click(view, window, cx);
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    /// Properties 面板：列顺序 ↑/↓/× + 添加属性输入。
    fn render_properties_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut panel = Self::panel_container("base-panel-properties")
            .child(Self::panel_title(t(msg::bases::PANEL_PROPERTIES)));
        let order = self
            .document
            .view()
            .map(|view| view.order.clone())
            .unwrap_or_default();
        if order.is_empty() {
            panel = panel.child(Self::panel_hint(t(msg::bases::PROPERTIES_EMPTY)));
        }
        for (index, expr) in order.iter().enumerate() {
            let row_index = index;
            panel = panel.child(
                div()
                    .id(format!("base-order-row-{index}"))
                    .debug_selector(move || format!("base-order-row-{row_index}"))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .h(px(24.0))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.0))
                            .text_color(theme.text)
                            .child(SharedString::from(expr.clone())),
                    )
                    .child(Self::panel_icon_button(
                        format!("base-order-up-{index}"),
                        "↑".to_owned(),
                        cx,
                        move |view, _window, cx| view.move_column(index, -1, cx),
                    ))
                    .child(Self::panel_icon_button(
                        format!("base-order-down-{index}"),
                        "↓".to_owned(),
                        cx,
                        move |view, _window, cx| view.move_column(index, 1, cx),
                    ))
                    .child(Self::panel_icon_button(
                        format!("base-order-remove-{index}"),
                        "×".to_owned(),
                        cx,
                        move |view, _window, cx| view.remove_column(index, cx),
                    )),
            );
        }
        if let Some(input) = &self.panel_input {
            panel = panel.child(self.render_panel_input(input, "base-order-input"));
        } else {
            panel = panel.child(Self::panel_text_button(
                "base-order-add",
                t(msg::bases::ADD_PROPERTY),
                cx,
                |view, window, cx| view.open_panel_input(window, cx),
            ));
        }
        panel.into_any_element()
    }

    /// Search 面板：输入框 + 清除 + 提示（客户端过滤，不写回）。
    fn render_search_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut panel = Self::panel_container("base-panel-search")
            .child(Self::panel_title(t(msg::bases::PANEL_SEARCH)));
        if let Some(input) = &self.panel_input {
            panel = panel.child(self.render_panel_input(input, "base-search-input"));
        }
        panel = panel.child(Self::panel_text_button(
            "base-search-clear",
            t(msg::bases::CLEAR),
            cx,
            |view, _window, cx| view.clear_search(cx),
        ));
        panel
            .child(Self::panel_hint(t(msg::bases::SEARCH_HINT)))
            .into_any_element()
    }

    /// 一个筛选 chip：语句原文 + 「×」删除按钮。
    fn render_filter_chip(
        &self,
        index: usize,
        statement: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = crate::theme::current_theme();
        div()
            .id(format!("base-filter-chip-{index}"))
            .debug_selector(move || format!("base-filter-chip-{index}"))
            .h(px(24.0))
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .rounded_sm()
            .border(px(1.0))
            .border_color(theme.border)
            .bg(theme.surface)
            .text_size(px(11.0))
            .text_color(theme.text)
            .child(SharedString::from(statement.to_owned()))
            .child(
                div()
                    .id(format!("base-filter-chip-remove-{index}"))
                    .debug_selector(move || format!("base-filter-chip-remove-{index}"))
                    .px_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_color(theme.text_muted)
                    .hover(|style| style.text_color(theme.danger))
                    .child(SharedString::from("×"))
                    .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                        view.remove_filter(index, cx);
                        cx.stop_propagation();
                    })),
            )
            .into_any_element()
    }

    /// 错误条：消息 + `span.start..end` 定位 +「编辑源码」。
    fn render_error_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let error = self.document.error();
        let location = error
            .and_then(|error| error.span.as_ref())
            .map(|span| format!("{}..{}", span.start, span.end))
            .unwrap_or_else(|| "?".to_owned());
        let message = error.map(|error| error.message.clone()).unwrap_or_default();
        div()
            .id("base-error")
            .debug_selector(|| "base-error".to_string())
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .flex_shrink_0()
            .bg(theme.surface)
            .border_b(px(1.0))
            .border_color(theme.danger)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.danger)
                            .child(SharedString::from(t(msg::bases::ERROR_TITLE))),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.text_muted)
                            .child(SharedString::from(format!("{message}（{location}）"))),
                    ),
            )
            .child(Self::panel_text_button(
                "base-error-edit-source",
                t(msg::bases::EDIT_SOURCE),
                cx,
                |view, _window, cx| {
                    view.set_mode(BaseMode::Source, cx);
                    cx.emit(BaseEvent::SetMode(BaseMode::Source));
                },
            ))
            .into_any_element()
    }

    /// 警告条：逐条展示（`code: message`）。
    fn render_warnings(&self) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut bar = div()
            .id("base-warnings")
            .debug_selector(|| "base-warnings".to_string())
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap_1()
            .px_2()
            .py_1()
            .bg(theme.surface)
            .border_b(px(1.0))
            .border_color(theme.border)
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.warning)
                    .child(SharedString::from(t(msg::bases::WARNINGS_TITLE))),
            );
        for (index, warning) in self.document.warnings().iter().enumerate() {
            bar = bar.child(
                div()
                    .id(format!("base-warning-{index}"))
                    .debug_selector(move || format!("base-warning-{index}"))
                    .text_size(px(11.0))
                    .text_color(theme.warning)
                    .child(SharedString::from(format!(
                        "{}: {}",
                        warning.code, warning.message
                    ))),
            );
        }
        bar.into_any_element()
    }

    /// 空态：一行居中提示（`base-empty`）。
    fn empty_state(message: String) -> AnyElement {
        let theme = crate::theme::current_theme();
        div()
            .id("base-empty")
            .debug_selector(|| "base-empty".to_string())
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .items_center()
            .justify_center()
            .text_size(px(13.0))
            .text_color(theme.text_muted)
            .child(SharedString::from(message))
            .into_any_element()
    }

    /// kanban 的分组属性对应的 frontmatter key（不可写回时 `None`）。
    ///
    /// 只接受 `note.<key>` 或裸 `<key>`；`file.*` / `formula.*` / `this.*`（以及带方法链、
    /// 空格的表达式）不写回——拖动只改目标笔记的 frontmatter，不移动文件/公式。
    fn kanban_group_key(&self) -> Option<String> {
        let property = self.document.view()?.group_by.as_ref()?.property.as_str();
        if property.starts_with("file.")
            || property.starts_with("formula.")
            || property.starts_with("this.")
        {
            return None;
        }
        let key = property.strip_prefix("note.").unwrap_or(property);
        if key.is_empty()
            || key.contains('.')
            || key.contains('(')
            || key.contains(')')
            || key.chars().any(char::is_whitespace)
        {
            return None;
        }
        Some(key.to_owned())
    }

    /// 分组原始值 → YAML 标量（只支持文本/数字/布尔；空值/列表/日期不写回）。
    fn kanban_value_yaml(value: &Value) -> Option<String> {
        match value {
            Value::Str(text) => Some(menghunote_markdown::frontmatter::quote_text_if_needed(text)),
            Value::Number(_) => display_value(value).ok(),
            Value::Bool(flag) => Some(flag.to_string()),
            _ => None,
        }
    }

    /// 看板空态：提示「添加列 / 选择用于分组的属性 / 选择属性」。
    ///
    /// 新建看板默认没有 `groupBy`；这里只负责选属性，选完写回 `groupBy` 后由
    /// [`Self::render_kanban`] 正常出列。
    fn render_kanban_setup(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let properties = self.groupable_kanban_properties();
        let mut card = div()
            .id("base-kanban-setup")
            .debug_selector(|| "base-kanban-setup".to_string())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .w(px(420.0))
            .h_full()
            .mx_auto()
            .p_4()
            .rounded_md()
            .border(px(1.0))
            .border_color(theme.border)
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(SharedString::from(t(msg::bases::KANBAN_ADD_GROUP_TITLE))),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(t(msg::bases::KANBAN_ADD_GROUP_HINT))),
            )
            .child(
                div()
                    .id("base-kanban-add-group")
                    .debug_selector(|| "base-kanban-add-group".to_string())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .h(px(28.0))
                    .px_3()
                    .rounded_full()
                    .border(px(1.0))
                    .border_color(theme.border)
                    .text_size(px(12.0))
                    .text_color(theme.text)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover_bg))
                    .child(SharedString::from("☰"))
                    .child(SharedString::from(t(msg::bases::KANBAN_CHOOSE_PROPERTY)))
                    .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
                        view.group_property_picker = !view.group_property_picker;
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        if self.group_property_picker {
            let mut options = div()
                .id("base-kanban-group-options")
                .debug_selector(|| "base-kanban-group-options".to_string())
                .flex()
                .flex_col()
                .gap_px()
                .w_full()
                .max_h(px(260.0))
                .overflow_y_scroll()
                .rounded_sm()
                .border(px(1.0))
                .border_color(theme.border)
                .bg(theme.surface)
                .p_1();
            if properties.is_empty() {
                options = options.child(
                    div()
                        .px_2()
                        .py_1()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(SharedString::from(t(msg::bases::KANBAN_NO_GROUPABLE))),
                );
            }
            for (index, (expr, label)) in properties.into_iter().enumerate() {
                let selector = format!("base-kanban-group-option-{index}");
                options = options.child(
                    div()
                        .id(selector.clone())
                        .debug_selector(move || selector)
                        .h(px(24.0))
                        .flex()
                        .items_center()
                        .px_2()
                        .rounded_sm()
                        .text_size(px(12.0))
                        .text_color(theme.text)
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover_bg))
                        .child(SharedString::from(label))
                        .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                            view.set_group_by_property(&expr, cx);
                            cx.stop_propagation();
                        })),
                );
            }
            card = card.child(options);
        }
        card.into_any_element()
    }

    /// 看板可选的笔记属性（`note.<key>`；只接受可写回 frontmatter 的简单 key）。
    fn groupable_kanban_properties(&self) -> Vec<(String, String)> {
        self.filter_property_catalog
            .iter()
            .filter(|(expr, _)| {
                expr.strip_prefix("note.").is_some_and(|key| {
                    !key.is_empty()
                        && !key.contains('.')
                        && !key.contains('(')
                        && !key.contains(')')
                        && !key.chars().any(char::is_whitespace)
                })
            })
            .cloned()
            .collect()
    }

    /// 选择看板分组属性（写回 `groupBy`，方向默认升序）。
    fn set_group_by_property(&mut self, property: &str, cx: &mut Context<Self>) {
        let index = self.document.view_index();
        self.group_property_picker = false;
        self.emit_doc_change(
            ViewDocChange::SetGroupBy {
                index,
                group_by: Some(GroupBy {
                    property: property.to_owned(),
                    direction: SortDirection::Asc,
                }),
            },
            cx,
        );
        cx.notify();
    }

    /// kanban 主体：按 `groupBy` 的列 + 卡片（横向滚动；卡片可拖到别的列）。
    fn render_kanban(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let Some(table) = self.document.table() else {
            return Self::empty_state(t(msg::bases::EMPTY_NO_ROWS));
        };
        // 新看板 / 分组属性不可写回：先显示「添加列」空态，选完属性才出列。
        if self
            .document
            .view()
            .and_then(|view| view.group_by.as_ref())
            .is_none()
            || self.kanban_group_key().is_none()
        {
            return self.render_kanban_setup(cx);
        }
        if table.rows.is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_NO_ROWS));
        }
        if table.groups.is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_KANBAN_NO_GROUPS));
        }
        let visible = self.visible_row_indices();
        if visible.is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_NO_SEARCH_MATCH));
        }

        let mut board = div()
            .id("base-kanban")
            .debug_selector(|| "base-kanban".to_string())
            .flex()
            .flex_row()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .gap_2()
            .p_2()
            .overflow_x_scroll()
            .bg(theme.window_bg);
        for (column_index, group) in table.groups.iter().enumerate() {
            let cards: Vec<usize> = group
                .row_indices
                .iter()
                .copied()
                .filter(|index| visible.contains(index))
                .collect();
            let mut column = div()
                .id(format!("base-kanban-column-{column_index}"))
                .debug_selector(move || format!("base-kanban-column-{column_index}"))
                .flex()
                .flex_col()
                .flex_shrink_0()
                .w(px(260.0))
                .min_h(px(0.0))
                .h_full()
                .rounded_sm()
                .border(px(1.0))
                .border_color(theme.border)
                .bg(theme.surface)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px_2()
                        .py_1()
                        .border_b(px(1.0))
                        .border_color(theme.border)
                        .text_size(px(12.0))
                        .text_color(theme.text)
                        .child(SharedString::from(group.key.clone()))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme.text_muted)
                                .child(SharedString::from(cards.len().to_string())),
                        ),
                );
            let group_key_for_drop = group.key.clone();
            if let Some(value) = group.raw_value.as_ref().and_then(Self::kanban_value_yaml) {
                let drop_value = value.clone();
                column = column
                    .on_drop(cx.listener(move |view, drag: &KanbanDrag, _window, cx| {
                        view.drop_kanban_card(
                            drag,
                            drop_value.clone(),
                            group_key_for_drop.clone(),
                            cx,
                        );
                    }))
                    .drag_over::<KanbanDrag>(move |style, _drag, _window, _cx| {
                        style.bg(theme.hover_bg)
                    });
            }
            for index in cards {
                column = column.child(self.render_kanban_card(index, cx));
            }
            board = board.child(column);
        }
        board.into_any_element()
    }

    /// kanban 卡片：标题 + 最多两列属性；点击打开笔记，可拖到别的列。
    fn render_kanban_card(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let Some(row) = self
            .document
            .table()
            .and_then(|table| table.rows.get(index))
        else {
            return div().into_any_element();
        };
        let note_id = row.note_id.clone();
        let title = row.title.clone();
        let mut card = div()
            .id(format!("base-kanban-card-{index}"))
            .debug_selector(move || format!("base-kanban-card-{index}"))
            .flex()
            .flex_col()
            .gap_1()
            .mx_2()
            .my_1()
            .p_2()
            .rounded_sm()
            .border(px(1.0))
            .border_color(theme.border)
            .bg(theme.input_bg)
            .cursor_pointer()
            .hover(|style| style.border_color(theme.accent))
            .on_click(
                cx.listener(move |view, _event: &gpui::ClickEvent, _window, cx| {
                    view.click_row(index, cx);
                }),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text)
                    .child(SharedString::from(title.clone())),
            );
        for cell in row.cells.iter().skip(1).take(2) {
            if cell.display.is_empty() {
                continue;
            }
            card = card.child(
                div()
                    .text_size(px(10.0))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(cell.display.clone())),
            );
        }
        if self.kanban_group_key().is_some() {
            card = card.on_drag(
                KanbanDrag {
                    note_id: note_id.clone(),
                    title: row.title.clone(),
                },
                |drag, _window, _cx, cx| cx.new(|_| drag.clone()),
            );
        }
        card.into_any_element()
    }

    /// 卡片落到另一列：发 `MoveCard` 给宿主（写目标笔记 frontmatter）。
    pub fn drop_kanban_card(
        &mut self,
        drag: &KanbanDrag,
        value: String,
        target: String,
        cx: &mut Context<Self>,
    ) {
        let Some(property) = self.kanban_group_key() else {
            return;
        };
        if drag.note_id.is_empty() || value.is_empty() {
            return;
        }
        cx.emit(BaseEvent::MoveCard {
            note_id: drag.note_id.clone(),
            property,
            value,
            target,
        });
        cx.notify();
    }

    /// cards 主体：卡片网格（标题 + 最多两个非空属性），点击打开目标笔记。
    ///
    /// 有 `groupBy` 时按组渲染（组头 + 组内卡片网格）；组内行仍受搜索过滤。
    fn render_cards(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let Some(table) = self.document.table() else {
            return Self::empty_state(t(msg::bases::EMPTY_NO_ROWS));
        };
        if table.rows.is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_NO_ROWS));
        }
        let visible = self.visible_row_indices();
        if visible.is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_NO_SEARCH_MATCH));
        }

        let mut container = div()
            .id("base-cards")
            .debug_selector(|| "base-cards".to_string())
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .gap_2()
            .p_2()
            .overflow_y_scroll()
            .bg(theme.window_bg);
        if table.groups.is_empty() {
            container = container.flex_row().flex_wrap();
            for index in visible {
                container = container.child(self.render_card(index, cx));
            }
        } else {
            container = container.flex_col();
            for group in &table.groups {
                let rows: Vec<usize> = group
                    .row_indices
                    .iter()
                    .copied()
                    .filter(|index| visible.contains(index))
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                container = container.child(self.render_group_header(&group.key, cx));
                let mut grid = div().flex().flex_row().flex_wrap().gap_2().w_full();
                for index in rows {
                    grid = grid.child(self.render_card(index, cx));
                }
                container = container.child(grid);
            }
        }
        container.into_any_element()
    }

    /// 一张卡片（`base-card-{i}`；标题 + 最多两个非空单元格），点击打开笔记。
    fn render_card(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let Some(row) = self
            .document
            .table()
            .and_then(|table| table.rows.get(index))
        else {
            return div().into_any_element();
        };
        let title = row.title.clone();
        let mut card = div()
            .id(format!("base-card-{index}"))
            .debug_selector(move || format!("base-card-{index}"))
            .flex()
            .flex_col()
            .gap_1()
            .w(px(230.0))
            .p_2()
            .rounded_sm()
            .border(px(1.0))
            .border_color(theme.border)
            .bg(theme.surface)
            .cursor_pointer()
            .hover(|style| style.border_color(theme.accent))
            .on_click(
                cx.listener(move |view, _event: &gpui::ClickEvent, _window, cx| {
                    view.click_row(index, cx);
                }),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.accent)
                    .child(SharedString::from(title)),
            );
        for cell in row.cells.iter().skip(1).take(2) {
            if cell.display.is_empty() {
                continue;
            }
            card = card.child(
                div()
                    .text_size(px(10.0))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(cell.display.clone())),
            );
        }
        card.into_any_element()
    }

    /// list 主体：紧凑行列表（标题 + 最多三个非空属性），点击打开目标笔记。
    ///
    /// 有 `groupBy` 时按组渲染（组头 + 组内行）；组内行仍受搜索过滤。
    fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let Some(table) = self.document.table() else {
            return Self::empty_state(t(msg::bases::EMPTY_NO_ROWS));
        };
        if table.rows.is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_NO_ROWS));
        }
        let visible = self.visible_row_indices();
        if visible.is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_NO_SEARCH_MATCH));
        }

        let mut container = div()
            .id("base-list")
            .debug_selector(|| "base-list".to_string())
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_y_scroll()
            .bg(theme.window_bg);
        if table.groups.is_empty() {
            for index in visible {
                container = container.child(self.render_list_row(index, cx));
            }
        } else {
            for group in &table.groups {
                let rows: Vec<usize> = group
                    .row_indices
                    .iter()
                    .copied()
                    .filter(|index| visible.contains(index))
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                container = container.child(self.render_group_header(&group.key, cx));
                for index in rows {
                    container = container.child(self.render_list_row(index, cx));
                }
            }
        }
        container.into_any_element()
    }

    /// 列表一行（`base-list-row-{i}`；标题占满剩余宽度 + 最多三个属性），点击打开笔记。
    fn render_list_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let Some(row) = self
            .document
            .table()
            .and_then(|table| table.rows.get(index))
        else {
            return div().into_any_element();
        };
        let title = row.title.clone();
        let mut element = div()
            .id(format!("base-list-row-{index}"))
            .debug_selector(move || format!("base-list-row-{index}"))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            // 会话内行高（低 24 / 中 32 / 高 40）。
            .h(px(self.row_height.height()))
            .border_b(px(1.0))
            .border_color(theme.border)
            .cursor_pointer()
            .hover(|style| style.bg(theme.hover_bg))
            .on_click(
                cx.listener(move |view, _event: &gpui::ClickEvent, _window, cx| {
                    view.click_row(index, cx);
                }),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.0))
                    .text_color(theme.accent)
                    .child(SharedString::from(title)),
            );
        for cell in row.cells.iter().skip(1).take(3) {
            if cell.display.is_empty() {
                continue;
            }
            element = element.child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(cell.display.clone())),
            );
        }
        element.into_any_element()
    }

    /// 表格主体：空态判定 → 表头 → 分组/行（按搜索过滤）→ 汇总行。
    fn render_body(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.document.views().is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_NO_VIEWS));
        }
        let Some(table) = self.document.table() else {
            return Self::empty_state(t(msg::bases::EMPTY_NO_ROWS));
        };
        if let Some(kind) = &table.unsupported {
            return Self::empty_state(t_with(msg::bases::EMPTY_UNSUPPORTED, &[("name", kind)]));
        }
        if self.document.is_kanban() {
            return self.render_kanban(cx);
        }
        if self
            .document
            .view()
            .is_some_and(|view| view.view_type == ViewType::Cards)
        {
            return self.render_cards(cx);
        }
        if self
            .document
            .view()
            .is_some_and(|view| view.view_type == ViewType::List)
        {
            return self.render_list(cx);
        }
        if table.rows.is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_NO_ROWS));
        }
        let visible = self.visible_row_indices();
        if visible.is_empty() {
            return Self::empty_state(t(msg::bases::EMPTY_NO_SEARCH_MATCH));
        }

        let theme = crate::theme::current_theme();
        let mut root = div()
            .id("base-table")
            .debug_selector(|| "base-table".to_string())
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .bg(theme.table_bg)
            .on_mouse_move(
                cx.listener(|view, event: &gpui::MouseMoveEvent, _window, cx| {
                    view.update_column_resize(event.position.x.as_f32(), cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _event: &gpui::MouseUpEvent, _window, cx| {
                    view.finish_column_resize(cx);
                }),
            );
        // 表头固定在滚动区外（吸顶）；数据行/分组/汇总在下面的滚动区里。
        root = root.child(self.render_header_row(table, cx));
        let mut body = div()
            .id("base-table-body")
            .debug_selector(|| "base-table-body".to_string())
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_y_scroll()
            .on_mouse_move(
                cx.listener(|view, event: &gpui::MouseMoveEvent, _window, cx| {
                    view.update_column_resize(event.position.x.as_f32(), cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _event: &gpui::MouseUpEvent, _window, cx| {
                    view.finish_column_resize(cx);
                }),
            );
        if table.groups.is_empty() {
            for index in &visible {
                body = body.child(self.render_row(*index, cx));
            }
        } else {
            for group in &table.groups {
                let rows: Vec<usize> = group
                    .row_indices
                    .iter()
                    .copied()
                    .filter(|index| visible.contains(index))
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                body = body.child(self.render_group_header(&group.key, cx));
                if self.group_collapse.is_collapsed(&group.key) {
                    continue;
                }
                for index in rows {
                    body = body.child(self.render_row(index, cx));
                }
            }
        }
        if !table.summaries.is_empty() {
            body = body.child(Self::render_summaries(table));
        }
        root.child(body).into_any_element()
    }

    /// 表头行（列展示名 + 排序箭头；点击 cycle sort）。
    fn render_header_row(&self, table: &TableResult, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut row = div()
            .id("base-header-row")
            .debug_selector(|| "base-header-row".to_string())
            .flex()
            .flex_row()
            .flex_shrink_0()
            .bg(theme.table_header_bg)
            .border_b(px(1.0))
            .border_color(theme.table_border);
        for column in &table.columns {
            row = row.child(self.render_header_cell(column, cx));
        }
        row.into_any_element()
    }

    /// 一个表头单元格（`ⓘ` 菜单 + 列名 + 排序箭头 + 右缘拖拽列宽；`base-header-{expr}`）。
    fn render_header_cell(&self, column: &Column, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let property = column.expr.clone();
        let info_for_debug = column.expr.clone();
        let menu_expr = column.expr.clone();
        let drag_expr = column.expr.clone();
        let drag_title = column.display_name.clone();
        let drop_expr = column.expr.clone();
        let resize_expr = column.expr.clone();
        let resize_for_debug = resize_expr.clone();
        let custom_width = self.column_widths.is_custom(&column.expr);
        let width = self.column_widths.width(&column.expr);
        let arrow = self
            .document
            .sort_specs()
            .iter()
            .find(|spec| spec.property == column.expr)
            .map_or(SORT_NONE_ARROW, |spec| sort_arrow(spec.direction));
        div()
            .id(format!("base-header-{}", column.expr))
            .debug_selector({
                let expr = column.expr.clone();
                move || format!("base-header-{expr}")
            })
            .when(custom_width, |this| this.w(px(width)).flex_none())
            .when(!custom_width, |this| this.flex_1().min_w(px(80.0)))
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .text_size(px(12.0))
            .text_color(theme.text)
            .cursor_pointer()
            .hover(|style| style.bg(theme.hover_bg))
            .child(
                div()
                    .id(format!("base-header-info-{}", column.expr))
                    .debug_selector(move || format!("base-header-info-{info_for_debug}"))
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .cursor_pointer()
                    // ⓘ 只做视觉提示；列菜单改为**右键列头**（Obsidian 习惯）。
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_view, _event: &MouseDownEvent, _window, cx| {
                            cx.stop_propagation();
                        }),
                    )
                    .child(SharedString::from("ⓘ")),
            )
            .child(
                div()
                    .flex_1()
                    .child(SharedString::from(column.display_name.clone())),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(arrow)),
            )
            .child(
                div()
                    .id(format!("base-header-resize-{}", column.expr))
                    .debug_selector(move || format!("base-header-resize-{resize_for_debug}"))
                    .w(px(6.0))
                    .h_full()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |view, event: &MouseDownEvent, _window, cx| {
                            view.begin_column_resize(&resize_expr, event.position.x.as_f32(), cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |view, event: &MouseDownEvent, _window, cx| {
                    view.open_column_menu_at(&menu_expr, event.position, cx);
                    cx.stop_propagation();
                }),
            )
            .on_click(
                cx.listener(move |view, _event: &gpui::ClickEvent, _window, cx| {
                    view.click_header(&property, cx);
                    cx.stop_propagation();
                }),
            )
            .on_drag(
                HeaderDrag {
                    expr: drag_expr.clone(),
                    title: drag_title.clone(),
                },
                |drag, _window, _cx, cx| cx.new(|_| drag.clone()),
            )
            .on_drop(cx.listener(move |view, drag: &HeaderDrag, _window, cx| {
                view.drop_header(&drag.expr, &drop_expr, cx);
            }))
            .into_any_element()
    }

    /// 列头菜单（表头下方一行；对齐 Obsidian 的隐藏列/汇总/排序/编辑属性）。
    fn render_header_menu(&self, expr: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let sort_direction = self
            .document
            .sort_specs()
            .iter()
            .find(|spec| spec.property == expr)
            .map(|spec| spec.direction);
        let summary = self.summary_expression(expr);
        let items = column_menu_items(summary.is_some(), sort_direction);
        let mut menu = div()
            .id("base-column-menu")
            .debug_selector(|| "base-column-menu".to_string())
            .flex()
            .flex_col()
            .gap_px()
            .w(px(200.0))
            .p_1()
            .rounded_md()
            .border(px(1.0))
            .border_color(theme.border)
            .bg(theme.surface)
            .occlude();
        for item in items {
            let label = match item {
                ColumnMenuItem::HideColumn => t(msg::bases::COLUMN_HIDE).to_owned(),
                ColumnMenuItem::Summaries => match summary {
                    Some(expression) => t_with(
                        msg::bases::COLUMN_SUMMARIES_CURRENT,
                        &[("name", expression)],
                    ),
                    None => t(msg::bases::COLUMN_SUMMARIES).to_owned(),
                },
                ColumnMenuItem::SortAsc => t(msg::bases::COLUMN_SORT_ASC).to_owned(),
                ColumnMenuItem::SortDesc => t(msg::bases::COLUMN_SORT_DESC).to_owned(),
                ColumnMenuItem::ClearSort => t(msg::bases::COLUMN_CLEAR_SORT).to_owned(),
                ColumnMenuItem::EditProperties => t(msg::bases::COLUMN_EDIT_PROPERTIES).to_owned(),
            };
            let checked = item.checked(sort_direction);
            let danger = matches!(item, ColumnMenuItem::ClearSort);
            let selector = format!("base-column-menu-{}", item.id());
            menu = menu.child(
                div()
                    .id(selector.clone())
                    .debug_selector(move || selector)
                    .h(px(24.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .text_size(px(12.0))
                    .text_color(if danger { theme.danger } else { theme.text })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover_bg))
                    .child(SharedString::from(if checked { "✓" } else { " " }))
                    .child(SharedString::from(label))
                    .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                        view.apply_column_menu_item(item, cx);
                        cx.stop_propagation();
                    })),
            );
        }
        if self.column_menu.is_summary_submenu_open() {
            let mut submenu = div()
                .id("base-summary-menu")
                .debug_selector(|| "base-summary-menu".to_string())
                .flex()
                .flex_col()
                .gap_px()
                .pt_1()
                .mt_1()
                .border_t(px(1.0))
                .border_color(theme.border)
                .bg(theme.surface);
            for choice in summary_choices(summary) {
                let checked = choice.checked(summary);
                let label = if choice == SummaryChoice::None {
                    t(msg::bases::COLUMN_SUMMARY_NONE).to_owned()
                } else {
                    choice.display().to_owned()
                };
                let selector = format!("base-summary-choice-{}", choice.id());
                let expr_for_choice = expr.to_owned();
                submenu = submenu.child(
                    div()
                        .id(selector.clone())
                        .debug_selector(move || selector)
                        .h(px(24.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .text_size(px(12.0))
                        .text_color(theme.text)
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover_bg))
                        .child(SharedString::from(if checked { "✓" } else { " " }))
                        .child(SharedString::from(label))
                        .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                            view.set_summary(
                                &expr_for_choice,
                                if choice == SummaryChoice::None {
                                    None
                                } else {
                                    Some(choice)
                                },
                                cx,
                            );
                            cx.stop_propagation();
                        })),
                );
            }
            menu = menu.child(submenu);
        }
        menu.into_any_element()
    }

    /// 一行（`base-row-{i}`；`i` 是 `table.rows` 下标，分组渲染也用它）。    /// 一行（`base-row-{i}`；`i` 是 `table.rows` 下标，分组渲染也用它）。    /// 一行（`base-row-{i}`；`i` 是 `table.rows` 下标，分组渲染也用它）。
    fn render_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let Some(row) = self
            .document
            .table()
            .and_then(|table| table.rows.get(index))
        else {
            return div().into_any_element();
        };
        let mut element = div()
            .id(format!("base-row-{index}"))
            .debug_selector(move || format!("base-row-{index}"))
            .flex()
            .flex_row()
            .flex_shrink_0()
            .items_center()
            // 会话内行高（低 24 / 中 32 / 高 40；表头不变）。
            .h(px(self.row_height.height()))
            .border_b(px(1.0))
            .border_color(theme.border)
            .cursor_pointer()
            .hover(|style| style.bg(theme.hover_bg))
            .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                view.click_row(index, cx);
                cx.stop_propagation();
            }));
        for (column_index, cell) in row.cells.iter().enumerate() {
            // 第一列是文件名（Obsidian 风格：强调色链接）。
            let color = if column_index == 0 {
                theme.accent
            } else {
                theme.text
            };
            let column = self
                .document
                .table()
                .and_then(|table| table.columns.get(column_index));
            let custom_width =
                column.is_some_and(|column| self.column_widths.is_custom(&column.expr));
            let width = column.map_or(160.0, |column| self.column_widths.width(&column.expr));
            element = element.child(
                div()
                    .when(custom_width, |this| this.w(px(width)).flex_none())
                    .when(!custom_width, |this| this.flex_1().min_w(px(80.0)))
                    .px_2()
                    .py_1()
                    .text_size(px(12.0))
                    .text_color(color)
                    .child(SharedString::from(cell.display.clone())),
            );
        }
        element.into_any_element()
    }

    /// 分组标题行（`base-group-{key}`）：点击折叠/展开组内行。
    fn render_group_header(&self, key: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::current_theme();
        let collapsed = self.group_collapse.is_collapsed(key);
        let key_for_click = key.to_owned();
        div()
            .id(format!("base-group-{key}"))
            .debug_selector({
                let key = key.to_owned();
                move || format!("base-group-{key}")
            })
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .text_size(px(11.0))
            .text_color(theme.text_muted)
            .bg(theme.surface)
            .border_b(px(1.0))
            .border_color(theme.border)
            .cursor_pointer()
            .hover(|style| style.bg(theme.hover_bg))
            .child(SharedString::from(if collapsed { "▸" } else { "▾" }))
            .child(SharedString::from(key.to_owned()))
            .on_click(cx.listener(move |view, _event: &ClickEvent, _window, cx| {
                view.toggle_group_collapse(&key_for_click, cx);
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    /// 汇总行（`base-summary-{column}`）。
    fn render_summaries(table: &TableResult) -> AnyElement {
        let theme = crate::theme::current_theme();
        let mut row = div()
            .id("base-summary-row")
            .debug_selector(|| "base-summary-row".to_string())
            .flex()
            .flex_row()
            .flex_shrink_0()
            .bg(theme.surface_muted)
            .border_t(px(1.0))
            .border_color(theme.table_border);
        for summary in &table.summaries {
            row = row.child(
                div()
                    .id(format!("base-summary-{}", summary.column))
                    .debug_selector({
                        let column = summary.column.clone();
                        move || format!("base-summary-{column}")
                    })
                    .flex_1()
                    .min_w(px(80.0))
                    .px_2()
                    .py_1()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!(
                        "{}: {}",
                        summary.column, summary.display
                    ))),
            );
        }
        row.into_any_element()
    }
}

impl EventEmitter<BaseEvent> for BaseView {}

impl Render for BaseView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = crate::theme::current_theme();
        // 源码模式 / 解析失败：只渲染工具条（+ 错误条），高度自适应（shell 在下面叠
        // 普通编辑器）；表格模式占满正文区（shell 用 `flex_1` 容器包住本视图）。
        let toolbar_only =
            self.document.mode() == BaseMode::Source || self.document.error().is_some();
        let mut root = div()
            .id("base-view")
            .debug_selector(|| "base-view".to_string())
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .when(toolbar_only, |this| this.flex_shrink_0())
            .when(!toolbar_only, |this| this.h_full())
            .bg(theme.window_bg)
            .text_color(theme.text)
            .child(self.render_toolbar(cx));
        if self.document.error().is_some() {
            root = root.child(self.render_error_bar(cx));
        }
        if !self.document.warnings().is_empty() {
            root = root.child(self.render_warnings());
        }
        // 源码模式：只渲染工具条（表格由 shell 叠 EditorView）；解析失败同样不渲染表格。
        if toolbar_only {
            return root;
        }
        root = root.child(self.render_body(cx));
        if let Some(expr) = self.column_menu.expr().map(str::to_owned) {
            let position = self
                .column_menu_position
                .unwrap_or_else(|| point(px(24.0), px(24.0)));
            let menu = self.render_header_menu(&expr, cx);
            root = root.child(
                div()
                    .id("bases-column-menu-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_x, _event: &MouseDownEvent, _window, cx| {
                            cx.stop_propagation();
                        }),
                    )
                    .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
                        view.close_column_menu(cx);
                    }))
                    .child(
                        anchored()
                            .position(position)
                            .snap_to_window_with_margin(px(8.0))
                            .child(menu),
                    ),
            );
        }
        root
    }
}

/// 排序方向箭头（表头 / 排序面板；`ASC` = `↑`，`DESC` = `↓`）。
fn sort_arrow(direction: SortDirection) -> &'static str {
    match direction {
        SortDirection::Asc => "↑",
        SortDirection::Desc => "↓",
    }
}

/// 未排序时的表头提示箭头（Obsidian 风格「可排序」）。
const SORT_NONE_ARROW: &str = "⌄";

/// 路径的父目录（`/` 分隔；根笔记返回空串，对齐求值侧 `file.folder`）。
fn path_parent_folder(path: &str) -> String {
    path.rsplit_once('/')
        .map_or_else(String::new, |(folder, _)| folder.to_owned())
}

/// 标题的扩展名（无 `.` 或点在末尾时返回 `None`，对齐求值侧 `file.ext`）。
fn title_extension(title: &str) -> Option<String> {
    title
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_owned())
        .filter(|ext| !ext.is_empty())
}

/// 视图重命名校验失败的原因（映射到 i18n 文案）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewRenameError {
    /// trim 后为空。
    Empty,
    /// 超过 [`MAX_VIEW_NAME_CHARS`] 个字符。
    TooLong,
    /// 与其它视图名大小写不敏感重复。
    Duplicate,
}

impl ViewRenameError {
    /// 对应的固定文案 id。
    const fn message_id(self) -> &'static str {
        match self {
            Self::Empty => msg::bases::VIEW_RENAME_EMPTY,
            Self::TooLong => msg::bases::VIEW_RENAME_TOO_LONG,
            Self::Duplicate => msg::bases::VIEW_RENAME_DUPLICATE,
        }
    }
}

/// 校验新视图名：trim 非空 / 字符数 ≤ [`MAX_VIEW_NAME_CHARS`] / 与**其它**视图名
/// 大小写不敏感不重复（`exclude` 是被重命名的视图下标，自身不参与去重）。
///
/// 成功返回 trim 后的名称；无名视图（`None` / 空白名）不参与去重，与
/// [`super::view_manage`] 的名称规则保持一致。
fn validate_view_rename(
    existing: &[Option<String>],
    exclude: usize,
    raw: &str,
) -> Result<String, ViewRenameError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ViewRenameError::Empty);
    }
    if name.chars().count() > MAX_VIEW_NAME_CHARS {
        return Err(ViewRenameError::TooLong);
    }
    // Unicode 小写比较：中文不受影响，英文/其它大小写按用户直觉去重。
    let folded = name.to_lowercase();
    for (index, candidate) in existing.iter().enumerate() {
        if index == exclude {
            continue;
        }
        let Some(candidate) = candidate.as_deref() else {
            continue;
        };
        let candidate = candidate.trim();
        if !candidate.is_empty() && candidate.to_lowercase() == folded {
            return Err(ViewRenameError::Duplicate);
        }
    }
    Ok(name.to_owned())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{px, Context, Entity, Modifiers, TestAppContext, VisualTestContext};
    use menghunote_bases_core::context::{FixedClock, FixedRng};
    use menghunote_bases_query::{FilterNode, NotesView, SortDirection, SortSpec, ViewChange};
    use menghunote_storage::{
        LinkKindView, LinkRefView, NoteRecordRaw, RawProperty, TagRef, TagSourceView,
    };

    use super::{
        BaseEvent, BasePanel, BaseSnapshot, BaseView, ColumnMenuItem, FilterCombinator,
        FilterCondition, FilterOperator, KanbanDrag, MouseButton, RowHeight, SummaryChoice,
        ViewDocChange, ViewType, ViewTypeOption,
    };
    use crate::bases::model::{BaseDocument, BaseMode};

    const CLOCK: &str = "2026-11-23T08:00:00+08:00";
    const TODAY: &str = "2026-11-23";

    /// 一个 table 视图（列 + 汇总）。
    const TABLE: &str = "\
views:
  - type: table
    name: \"书单\"
    order:
      - file.name
      - note.status
      - note.price
    summaries:
      note.price: Sum
";

    /// 两个视图（按名称 / 按状态）。
    const TWO_VIEWS: &str = "\
views:
  - type: table
    name: \"按名称\"
    order:
      - file.name
  - type: table
    name: \"按状态\"
    order:
      - note.status
";

    /// 一个 cards 视图（标题 + 状态两列）。
    const CARDS: &str = "\
views:
  - type: cards
    name: \"卡片\"
    order:
      - file.name
      - note.status
";

    /// 一个 list 视图（标题 + 状态 + 价格三列）。
    const LIST: &str = "\
views:
  - type: list
    name: \"列表\"
    order:
      - file.name
      - note.status
      - note.price
";

    /// 构造一条 M1 raw 记录（`properties` 为原始 frontmatter 文本）。
    fn raw(id: &str, title: &str, path: &str, properties: &[(&str, &str)]) -> NoteRecordRaw {
        NoteRecordRaw {
            note_id: id.to_owned(),
            title: title.to_owned(),
            path: path.to_owned(),
            body_md: format!("{title} 正文"),
            properties: properties
                .iter()
                .map(|(key, raw_value)| RawProperty {
                    key: (*key).to_owned(),
                    raw_value: (*raw_value).to_owned(),
                    key_range: Default::default(),
                    value_range: Default::default(),
                    line_range: Default::default(),
                })
                .collect(),
            ..NoteRecordRaw::default()
        }
    }

    /// 构造一条带标签/链接的 M1 raw 记录（值选择器候选测试用）。
    fn raw_with_links(
        id: &str,
        title: &str,
        path: &str,
        tags: &[&str],
        links: &[&str],
        embeds: &[&str],
        backlinks: &[&str],
    ) -> NoteRecordRaw {
        fn link_view(target: &str, kind: LinkKindView) -> LinkRefView {
            LinkRefView {
                target: target.to_owned(),
                to_note_id: None,
                span: Default::default(),
                kind,
            }
        }
        let mut record = raw(id, title, path, &[]);
        record.tags = tags
            .iter()
            .map(|name| TagRef {
                name: (*name).to_owned(),
                span: Default::default(),
                source: TagSourceView::Crdt,
            })
            .collect();
        record.links = links
            .iter()
            .map(|target| link_view(target, LinkKindView::Wiki))
            .collect();
        record.embeds = embeds
            .iter()
            .map(|target| link_view(target, LinkKindView::Embed))
            .collect();
        record.backlinks = backlinks
            .iter()
            .map(|target| link_view(target, LinkKindView::Wiki))
            .collect();
        record
    }

    /// 值选择器候选夹具：标题 / 路径（含根）/ 扩展名（标题带 `.md`）/ 标签 / 链接。
    fn picker_notes() -> NotesView {
        NotesView::from_raw(vec![
            raw_with_links(
                "n1",
                "Alpha",
                "books/Alpha",
                &["a", "shared"],
                &["Beta"],
                &["封面.png"],
                &["Index"],
            ),
            raw_with_links(
                "n2",
                "Beta.md",
                "books/Beta.md",
                &["shared"],
                &["Alpha"],
                &[],
                &[],
            ),
            raw_with_links("n3", "Gamma", "Gamma", &[], &[], &[], &[]),
        ])
    }

    /// 两本书 + 一个 `.base` 文档（`.base` 不进行源）。
    fn books() -> NotesView {
        NotesView::from_raw(vec![
            raw(
                "n1",
                "Alpha",
                "books/Alpha",
                &[("status", "\"Done\""), ("price", "12.5")],
            ),
            raw(
                "n2",
                "Beta",
                "books/Beta",
                &[("status", "\"Todo\""), ("price", "8")],
            ),
            raw("base", "Books.base", "books/Books.base", &[]),
        ])
    }

    /// 用内联 YAML + 固定时钟装配文档（`body_seq = 7`）。
    fn document(source: &str) -> BaseDocument {
        document_at(source, 0)
    }

    /// 用内联 YAML + 指定视图下标装配文档（`body_seq = 7`）。
    fn document_at(source: &str, view_index: usize) -> BaseDocument {
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = FixedRng;
        BaseDocument::load(
            source.to_owned(),
            books(),
            None,
            7,
            view_index,
            &clock,
            &mut rng,
        )
    }

    /// 用内联 YAML + 指定笔记集合装配文档（值选择器候选用）。
    fn document_with_notes(source: &str, notes: NotesView) -> BaseDocument {
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = FixedRng;
        BaseDocument::load(source.to_owned(), notes, None, 7, 0, &clock, &mut rng)
    }

    /// 独立挂载视图（无 shell；只验证视图自身行为）。
    fn mount<'a>(
        cx: &'a mut TestAppContext,
        source: &str,
    ) -> (Entity<BaseView>, &'a mut VisualTestContext) {
        cx.add_window_view(move |_window, cx| BaseView::new(document(source), cx))
    }

    /// 用已装配的文档独立挂载视图（自定义笔记集合用）。
    fn mount_document(
        cx: &mut TestAppContext,
        document: BaseDocument,
    ) -> (Entity<BaseView>, &mut VisualTestContext) {
        cx.add_window_view(move |_window, cx| BaseView::new(document, cx))
    }

    /// 更新视图状态（`VisualTestContext` 没有直接的 `Entity::update` 入口）。
    fn update_view<R>(
        cx: &mut VisualTestContext,
        view: &Entity<BaseView>,
        f: impl FnOnce(&mut BaseView, &mut Context<BaseView>) -> R,
    ) -> R {
        cx.update(|_window, app| view.update(app, f))
    }

    /// 订阅视图事件（订阅必须由调用方持有，否则立即失效）。
    fn subscribe(
        cx: &mut VisualTestContext,
        view: &Entity<BaseView>,
    ) -> (Rc<RefCell<Vec<BaseEvent>>>, gpui::Subscription) {
        let events: Rc<RefCell<Vec<BaseEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&events);
        let subscription = cx.update(|_window, app| {
            app.subscribe(view, move |_view, event: &BaseEvent, _app| {
                sink.borrow_mut().push(event.clone());
            })
        });
        (events, subscription)
    }

    /// 视图快照（headless 断言用）。
    fn view_snapshot(cx: &VisualTestContext, view: &Entity<BaseView>) -> BaseSnapshot {
        cx.read(|app| view.read(app).snapshot())
    }

    /// 把 `sort` 写回预览应用到视图（模拟 shell 的写回 + 重建）。
    fn apply_sort(cx: &mut VisualTestContext, view: &Entity<BaseView>, sort: Vec<SortSpec>) {
        let preview = cx.read(|app| {
            let document = view.read(app).document();
            let plan = document.plan_sort(sort.clone()).expect("写回计划");
            document
                .preview_writeback(&plan, &ViewChange::Sort(sort))
                .expect("预览必须通过门禁")
        });
        update_view(cx, view, |view, cx| {
            view.replace_document(document(&preview), cx)
        });
    }

    /// 把表头 cycle 出来的排序写回预览应用到视图。
    fn apply_sort_writeback(cx: &mut VisualTestContext, view: &Entity<BaseView>, property: &str) {
        let preview = cx.read(|app| {
            let document = view.read(app).document();
            let sort = document.cycle_sort(property).expect("有视图时返回新排序");
            let plan = document.plan_sort(sort.clone()).expect("写回计划");
            document
                .preview_writeback(&plan, &ViewChange::Sort(sort))
                .expect("预览必须通过门禁")
        });
        update_view(cx, view, |view, cx| {
            view.replace_document(document(&preview), cx)
        });
    }

    /// 把 `order` 写回预览应用到视图（模拟 shell 的写回 + 重建）。
    fn apply_order(cx: &mut VisualTestContext, view: &Entity<BaseView>, order: Vec<String>) {
        let preview = cx.read(|app| {
            let document = view.read(app).document();
            let plan = document.plan_order(order.clone()).expect("写回计划");
            document
                .preview_writeback(&plan, &ViewChange::Order(order))
                .expect("预览必须通过门禁")
        });
        update_view(cx, view, |view, cx| {
            view.replace_document(document(&preview), cx)
        });
    }

    /// 把 `filters` 写回预览应用到视图（模拟 shell 的写回 + 重建）。
    fn apply_filters_writeback(
        cx: &mut VisualTestContext,
        view: &Entity<BaseView>,
        statements: Vec<String>,
    ) {
        let preview = cx.read(|app| {
            let document = view.read(app).document();
            let node = document.filter_node_from_statements(statements);
            let plan = document.plan_filters(node.clone()).expect("写回计划");
            document
                .preview_writeback(&plan, &ViewChange::Filters(node))
                .expect("预览必须通过门禁")
        });
        update_view(cx, view, |view, cx| {
            view.replace_document(document(&preview), cx)
        });
    }

    /// 把任意 `filters` 节点写回预览应用到视图（组合器 / 空值判定用）。
    fn apply_filters_node(
        cx: &mut VisualTestContext,
        view: &Entity<BaseView>,
        node: Option<FilterNode>,
    ) {
        let preview = cx.read(|app| {
            let document = view.read(app).document();
            let plan = document.plan_filters(node.clone()).expect("写回计划");
            document
                .preview_writeback(&plan, &ViewChange::Filters(node))
                .expect("预览必须通过门禁")
        });
        update_view(cx, view, |view, cx| {
            view.replace_document(document(&preview), cx)
        });
    }

    #[test]
    fn sort_arrow_maps_directions() {
        assert_eq!(super::sort_arrow(SortDirection::Asc), "↑");
        assert_eq!(super::sort_arrow(SortDirection::Desc), "↓");
        assert_eq!(super::SORT_NONE_ARROW, "⌄");
    }

    #[gpui::test]
    fn snapshot_reports_columns_rows_and_summaries(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.mode, BaseMode::Table, "默认表格视图");
        assert!(snapshot.error.is_none());
        assert!(snapshot.warnings.is_empty());
        assert_eq!(snapshot.view_tabs, vec!["书单".to_owned()]);
        assert_eq!(snapshot.active_view, 0);
        assert_eq!(
            snapshot.columns,
            vec!["name".to_owned(), "status".to_owned(), "price".to_owned()],
            "列展示名去掉 file./note. 前缀"
        );
        assert_eq!(snapshot.rows.len(), 2, ".base 自身不进行源");
        assert_eq!(
            snapshot.rows[0],
            vec!["Alpha".to_owned(), "Done".to_owned(), "12.5".to_owned()]
        );
        assert_eq!(
            snapshot.rows[1],
            vec!["Beta".to_owned(), "Todo".to_owned(), "8".to_owned()]
        );
        assert_eq!(snapshot.summaries.len(), 1);
        assert_eq!(snapshot.summaries[0].0, "note.price");
        assert_eq!(snapshot.summaries[0].1, "20.5", "Sum(12.5, 8)");
        assert!(
            snapshot.kanban_columns.is_empty(),
            "table 视图没有 kanban 列"
        );
        assert!(snapshot.unsupported.is_none());
        assert!(snapshot.filter_chips.is_empty());
        assert!(snapshot.sort.is_empty());
        // task-10 新增字段。
        assert_eq!(snapshot.result_count, 2, "结果计数 = 可见行数");
        assert!(snapshot.search.is_empty(), "默认无搜索词");
        assert!(snapshot.group_by.is_none(), "默认不分组");
        assert_eq!(
            snapshot.order,
            vec![
                "file.name".to_owned(),
                "note.status".to_owned(),
                "note.price".to_owned()
            ],
            "列顺序来自 view.order"
        );
        assert!(snapshot.panel.is_none(), "默认无展开面板");
    }

    #[gpui::test]
    fn toolbar_renders_all_actions_and_result_count(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        cx.run_until_parked();
        for selector in [
            "base-toolbar",
            "base-view-selector",
            "base-result-count",
            "base-action-sort",
            "base-action-group",
            "base-action-filter",
            "base-action-properties",
            "base-action-search",
            "base-action-new-note",
        ] {
            assert!(cx.debug_bounds(selector).is_some(), "工具条缺少 {selector}");
        }
        assert!(cx.debug_bounds("base-panel-sort").is_none(), "默认无面板");
        let _ = view;
    }

    #[gpui::test]
    fn view_selector_opens_view_panel_and_switches_view(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-panel-view").is_some(), "视图面板展开");
        assert!(cx.debug_bounds("base-tab-0").is_some());
        assert!(cx.debug_bounds("base-tab-1").is_some());
        assert!(
            cx.debug_bounds("base-source-toggle").is_some(),
            "视图面板含「编辑源码」"
        );

        update_view(cx, &view, |view, cx| view.click_view_tab(1, cx));
        assert_eq!(events.borrow().as_slice(), &[BaseEvent::SwitchView(1)]);
        // 模拟 shell 切换视图（重建文档）。
        update_view(cx, &view, |view, cx| {
            view.replace_document(document_at(TWO_VIEWS, 1), cx)
        });
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.active_view, 1);
        assert_eq!(snapshot.columns, vec!["status".to_owned()]);
        assert!(snapshot.panel.is_none(), "切换视图后收起面板");
    }

    #[gpui::test]
    fn header_click_cycles_sort_and_emits_write_back(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    name: \"书单\"
    sort:
      - property: note.price
        direction: ASC
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);

        // ASC → DESC。
        update_view(cx, &view, |view, cx| view.click_header("note.price", cx));
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Sort(sort),
            } => {
                assert_eq!(
                    sort,
                    &vec![SortSpec {
                        property: "note.price".to_owned(),
                        direction: SortDirection::Desc,
                    }]
                );
            }
            other => panic!("期望 WriteBack(Sort)，实际 {other:?}"),
        }

        // DESC → 无（移除该键）。
        apply_sort_writeback(cx, &view, "note.price");
        update_view(cx, &view, |view, cx| view.click_header("note.price", cx));
        match &events.borrow()[1] {
            BaseEvent::WriteBack {
                change: ViewChange::Sort(sort),
                ..
            } => assert!(sort.is_empty(), "DESC 再点 = 移除排序：{sort:?}"),
            other => panic!("期望 WriteBack(Sort)，实际 {other:?}"),
        }

        // 无该属性 → 单键 ASC。
        apply_sort_writeback(cx, &view, "note.price");
        update_view(cx, &view, |view, cx| view.click_header("note.price", cx));
        match &events.borrow()[2] {
            BaseEvent::WriteBack {
                change: ViewChange::Sort(sort),
                ..
            } => {
                assert_eq!(sort.len(), 1);
                assert_eq!(sort[0].direction, SortDirection::Asc);
            }
            other => panic!("期望 WriteBack(Sort)，实际 {other:?}"),
        }
        assert_eq!(events.borrow().len(), 3);
    }

    #[gpui::test]
    fn header_click_without_config_emits_nothing(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, "views: 42\n");
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.click_header("note.price", cx));
        assert!(events.borrow().is_empty(), "解析失败不可写回");
    }

    #[gpui::test]
    fn header_renders_info_icon_and_sort_arrow(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    sort:
      - property: note.price
        direction: DESC
    order:
      - file.name
      - note.price
";
        let (view, cx) = mount(cx, source);
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-header-row").is_some());
        assert!(
            cx.debug_bounds("base-header-file.name").is_some(),
            "表头单元格 selector 带属性名"
        );
        assert!(
            cx.debug_bounds("base-header-info-file.name").is_some(),
            "ⓘ 信息图标 selector 带属性名"
        );
        assert!(cx.debug_bounds("base-header-info-note.price").is_some());
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(
            snapshot.sort,
            vec![("note.price".to_owned(), SortDirection::Desc)],
            "箭头方向来自 sort"
        );
    }

    #[gpui::test]
    fn view_tab_click_emits_switch_view(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.click_view_tab(1, cx));
        assert_eq!(events.borrow().as_slice(), &[BaseEvent::SwitchView(1)]);
        update_view(cx, &view, |view, cx| view.click_view_tab(9, cx));
        assert_eq!(events.borrow().len(), 1, "越界不发事件");
        assert_eq!(
            view_snapshot(cx, &view).view_tabs,
            vec!["按名称".to_owned(), "按状态".to_owned()]
        );
    }

    #[gpui::test]
    fn row_click_emits_open_note(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.click_row(0, cx));
        assert_eq!(
            events.borrow().as_slice(),
            &[BaseEvent::OpenNote {
                note_id: "n1".to_owned()
            }]
        );
        update_view(cx, &view, |view, cx| view.click_row(99, cx));
        assert_eq!(events.borrow().len(), 1, "越界不发事件");
    }

    // ==================== cards / list 只读布局（ADR 0027 §6.3-E） ====================

    #[gpui::test]
    fn cards_view_renders_cards_and_click_opens_note(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, CARDS);
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-cards").is_some(),
            "cards 视图必须渲染卡片容器"
        );
        assert!(
            cx.debug_bounds("base-card-0").is_some(),
            "第一张卡片必须可见"
        );
        assert!(
            cx.debug_bounds("base-card-1").is_some(),
            "第二张卡片必须可见"
        );
        assert!(
            cx.debug_bounds("base-table").is_none(),
            "cards 视图不渲染表格"
        );
        assert!(
            cx.debug_bounds("base-header-row").is_none(),
            "cards 视图没有表头"
        );
        assert!(cx.debug_bounds("base-row-0").is_none());
        assert!(cx.debug_bounds("base-list").is_none());

        let (events, _subscription) = subscribe(cx, &view);
        let bounds = cx.debug_bounds("base-card-0").expect("卡片 0 必须可见");
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            events.borrow().as_slice(),
            &[BaseEvent::OpenNote {
                note_id: "n1".to_owned()
            }],
            "点击卡片必须打开对应笔记"
        );
    }

    #[gpui::test]
    fn list_view_renders_rows_and_click_opens_note(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, LIST);
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-list").is_some(),
            "list 视图必须渲染行列表"
        );
        assert!(cx.debug_bounds("base-list-row-0").is_some());
        assert!(cx.debug_bounds("base-list-row-1").is_some());
        assert!(
            cx.debug_bounds("base-table").is_none(),
            "list 视图不渲染表格"
        );
        assert!(cx.debug_bounds("base-header-row").is_none());
        assert!(cx.debug_bounds("base-row-0").is_none());
        assert!(cx.debug_bounds("base-card-0").is_none());

        let (events, _subscription) = subscribe(cx, &view);
        let bounds = cx
            .debug_bounds("base-list-row-0")
            .expect("列表行 0 必须可见");
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            events.borrow().as_slice(),
            &[BaseEvent::OpenNote {
                note_id: "n1".to_owned()
            }],
            "点击列表行必须打开对应笔记"
        );
    }

    #[gpui::test]
    fn table_view_does_not_render_cards_or_list(cx: &mut TestAppContext) {
        let (_view, cx) = mount(cx, TABLE);
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-table").is_some());
        assert!(
            cx.debug_bounds("base-cards").is_none(),
            "table 视图不渲染 cards"
        );
        assert!(cx.debug_bounds("base-card-0").is_none());
        assert!(
            cx.debug_bounds("base-list").is_none(),
            "table 视图不渲染 list"
        );
        assert!(cx.debug_bounds("base-list-row-0").is_none());
    }

    #[gpui::test]
    fn cards_grouped_renders_group_headers(cx: &mut TestAppContext) {
        let (view, cx) = mount(
            cx,
            "views:\n  - type: cards\n    groupBy:\n      property: note.status\n",
        );
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-cards").is_some());
        assert!(
            cx.debug_bounds("base-group-Done").is_some(),
            "cards 分组必须先渲染组头"
        );
        assert!(cx.debug_bounds("base-group-Todo").is_some());
        assert!(cx.debug_bounds("base-card-0").is_some());
        assert!(cx.debug_bounds("base-card-1").is_some());
        assert!(cx.debug_bounds("base-table").is_none());

        // 搜索过滤掉一组时，该组组头不渲染（组内行仍受搜索过滤）。
        update_view(cx, &view, |view, cx| {
            view.set_search("Alpha".to_owned(), cx)
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-group-Done").is_some(),
            "Alpha 所在组仍渲染"
        );
        assert!(
            cx.debug_bounds("base-group-Todo").is_none(),
            "无命中的组不渲染"
        );
        assert!(cx.debug_bounds("base-card-1").is_none());
    }

    #[gpui::test]
    fn new_note_button_emits_new_note(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.click_new_note(cx));
        assert_eq!(events.borrow().as_slice(), &[BaseEvent::NewNote]);
        // 新建不发写回（不碰正文）。
        assert!(
            events
                .borrow()
                .iter()
                .all(|event| !matches!(event, BaseEvent::WriteBack { .. })),
            "新建不写回"
        );
    }

    #[gpui::test]
    fn source_toggle_emits_set_mode_and_updates_snapshot(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.click_source_toggle(cx));
        assert_eq!(
            events.borrow().as_slice(),
            &[BaseEvent::SetMode(BaseMode::Source)]
        );
        assert_eq!(view_snapshot(cx, &view).mode, BaseMode::Source);
        update_view(cx, &view, |view, cx| view.click_source_toggle(cx));
        assert_eq!(
            events.borrow().as_slice(),
            &[
                BaseEvent::SetMode(BaseMode::Source),
                BaseEvent::SetMode(BaseMode::Table)
            ]
        );
        assert_eq!(view_snapshot(cx, &view).mode, BaseMode::Table);
    }

    #[gpui::test]
    fn sort_panel_direction_toggle_emits_write_back(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.add_sort("note.price", cx));
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Sort(sort),
            } => {
                assert_eq!(
                    sort,
                    &vec![SortSpec {
                        property: "note.price".to_owned(),
                        direction: SortDirection::Asc,
                    }]
                );
            }
            other => panic!("期望 WriteBack(Sort)，实际 {other:?}"),
        }

        // 应用写回后切方向：ASC → DESC。
        apply_sort(
            cx,
            &view,
            vec![SortSpec {
                property: "note.price".to_owned(),
                direction: SortDirection::Asc,
            }],
        );
        update_view(cx, &view, |view, cx| {
            view.click_sort_direction("note.price", cx)
        });
        match &events.borrow()[1] {
            BaseEvent::WriteBack {
                change: ViewChange::Sort(sort),
                ..
            } => assert_eq!(sort[0].direction, SortDirection::Desc),
            other => panic!("期望 WriteBack(Sort)，实际 {other:?}"),
        }

        // 未知属性：不发事件。
        update_view(cx, &view, |view, cx| {
            view.click_sort_direction("note.missing", cx)
        });
        assert_eq!(events.borrow().len(), 2);
    }

    #[gpui::test]
    fn sort_panel_remove_and_clear_emit_write_back(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        apply_sort(
            cx,
            &view,
            vec![
                SortSpec {
                    property: "note.price".to_owned(),
                    direction: SortDirection::Asc,
                },
                SortSpec {
                    property: "file.name".to_owned(),
                    direction: SortDirection::Desc,
                },
            ],
        );
        update_view(cx, &view, |view, cx| view.remove_sort("note.price", cx));
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Sort(sort),
                ..
            } => {
                assert_eq!(sort.len(), 1);
                assert_eq!(sort[0].property, "file.name");
            }
            other => panic!("期望 WriteBack(Sort)，实际 {other:?}"),
        }

        // 移除不存在的属性：不发事件。
        update_view(cx, &view, |view, cx| view.remove_sort("note.missing", cx));
        assert_eq!(events.borrow().len(), 1);

        // 清除全部排序。
        update_view(cx, &view, |view, cx| view.clear_sort(cx));
        assert_eq!(
            events.borrow()[1],
            BaseEvent::WriteBack {
                change: ViewChange::Sort(Vec::new()),
            }
        );

        // 空排序时清除：不发事件。
        apply_sort(cx, &view, Vec::new());
        update_view(cx, &view, |view, cx| view.clear_sort(cx));
        assert_eq!(events.borrow().len(), 2);
    }

    #[gpui::test]
    fn sort_panel_add_rejects_duplicates_and_blank(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.add_sort("  ", cx));
        assert!(events.borrow().is_empty(), "空属性不发事件");
        update_view(cx, &view, |view, cx| view.add_sort("note.price", cx));
        assert_eq!(events.borrow().len(), 1);
        apply_sort(
            cx,
            &view,
            vec![SortSpec {
                property: "note.price".to_owned(),
                direction: SortDirection::Asc,
            }],
        );
        update_view(cx, &view, |view, cx| view.add_sort("note.price", cx));
        assert_eq!(events.borrow().len(), 1, "重复属性不发事件");
    }

    #[gpui::test]
    fn sort_panel_renders_rows_and_input(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    sort:
      - property: note.price
        direction: ASC
    order:
      - file.name
";
        let (view, cx) = mount(cx, source);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::Sort, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-panel-sort").is_some());
        assert!(cx.debug_bounds("base-sort-row-note.price").is_some());
        assert!(
            cx.debug_bounds("base-sort-direction-note.price").is_some(),
            "方向切换按钮"
        );
        assert!(
            cx.debug_bounds("base-sort-remove-note.price").is_some(),
            "删除按钮"
        );
        assert!(cx.debug_bounds("base-sort-add").is_some(), "添加输入入口");
        assert!(cx.debug_bounds("base-sort-clear").is_some(), "清除按钮");
    }

    #[gpui::test]
    fn properties_panel_move_and_remove_emit_write_back(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);

        // 上移：file.name 与 note.status 交换。
        update_view(cx, &view, |view, cx| view.move_column(1, -1, cx));
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Order(order),
            } => {
                assert_eq!(
                    order,
                    &vec![
                        "note.status".to_owned(),
                        "file.name".to_owned(),
                        "note.price".to_owned()
                    ]
                );
            }
            other => panic!("期望 WriteBack(Order)，实际 {other:?}"),
        }

        // 应用写回后下移：note.status 回到第 2 位。
        apply_order(
            cx,
            &view,
            vec![
                "note.status".to_owned(),
                "file.name".to_owned(),
                "note.price".to_owned(),
            ],
        );
        update_view(cx, &view, |view, cx| view.move_column(0, 1, cx));
        match &events.borrow()[1] {
            BaseEvent::WriteBack {
                change: ViewChange::Order(order),
                ..
            } => assert_eq!(
                order,
                &vec![
                    "file.name".to_owned(),
                    "note.status".to_owned(),
                    "note.price".to_owned()
                ]
            ),
            other => panic!("期望 WriteBack(Order)，实际 {other:?}"),
        }

        // 越界不发事件。
        update_view(cx, &view, |view, cx| view.move_column(9, 1, cx));
        update_view(cx, &view, |view, cx| view.move_column(0, -1, cx));
        update_view(cx, &view, |view, cx| view.move_column(2, 1, cx));
        assert_eq!(events.borrow().len(), 2);

        // 应用第二次写回后删除第 1 列（note.status）。
        apply_order(
            cx,
            &view,
            vec![
                "file.name".to_owned(),
                "note.status".to_owned(),
                "note.price".to_owned(),
            ],
        );
        update_view(cx, &view, |view, cx| view.remove_column(1, cx));
        match &events.borrow()[2] {
            BaseEvent::WriteBack {
                change: ViewChange::Order(order),
                ..
            } => assert_eq!(
                order,
                &vec!["file.name".to_owned(), "note.price".to_owned()]
            ),
            other => panic!("期望 WriteBack(Order)，实际 {other:?}"),
        }
        update_view(cx, &view, |view, cx| view.remove_column(9, cx));
        assert_eq!(events.borrow().len(), 3, "越界删除不发事件");
    }

    #[gpui::test]
    fn properties_panel_add_column_emits_write_back(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.add_column("  note.title  ".to_owned(), cx)
        });
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Order(order),
                ..
            } => {
                assert_eq!(order.len(), 4);
                assert_eq!(order[3], "note.title", "追加到末尾并 trim");
            }
            other => panic!("期望 WriteBack(Order)，实际 {other:?}"),
        }
        // 空 / 重复不发事件。
        update_view(cx, &view, |view, cx| view.add_column("   ".to_owned(), cx));
        update_view(cx, &view, |view, cx| {
            view.add_column("file.name".to_owned(), cx)
        });
        assert_eq!(events.borrow().len(), 1);
    }

    #[gpui::test]
    fn properties_panel_renders_rows_and_input(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Properties, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-panel-properties").is_some());
        assert!(cx.debug_bounds("base-order-row-0").is_some());
        assert!(cx.debug_bounds("base-order-row-2").is_some());
        assert!(cx.debug_bounds("base-order-up-0").is_some());
        assert!(cx.debug_bounds("base-order-down-0").is_some());
        assert!(cx.debug_bounds("base-order-remove-0").is_some());
        assert!(cx.debug_bounds("base-order-add").is_some());
    }

    #[gpui::test]
    fn search_filters_rows_and_clear_restores(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        assert_eq!(view_snapshot(cx, &view).result_count, 2);

        update_view(cx, &view, |view, cx| view.set_search("beta".to_owned(), cx));
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.result_count, 1, "大小写不敏感命中 Beta");
        assert_eq!(snapshot.rows.len(), 1);
        assert_eq!(snapshot.rows[0][0], "Beta");
        assert_eq!(snapshot.search, "beta");
        assert!(events.borrow().is_empty(), "搜索不写回");

        // 无命中 → 空态（工具条仍在）。
        update_view(cx, &view, |view, cx| {
            view.set_search("不存在的笔记".to_owned(), cx)
        });
        cx.run_until_parked();
        assert_eq!(view_snapshot(cx, &view).result_count, 0);
        assert!(cx.debug_bounds("base-empty").is_some());
        assert!(cx.debug_bounds("base-toolbar").is_some());

        // 清除恢复全部行。
        update_view(cx, &view, |view, cx| view.clear_search(cx));
        cx.run_until_parked();
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.result_count, 2);
        assert!(snapshot.search.is_empty());
        assert!(events.borrow().is_empty(), "清除搜索也不写回");
    }

    #[gpui::test]
    fn search_panel_renders_input_and_clear(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Search, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-panel-search").is_some());
        assert!(cx.debug_bounds("base-search-input").is_some());
        assert!(cx.debug_bounds("base-search-clear").is_some());
    }

    #[gpui::test]
    fn group_panel_shows_group_by_read_only_hint(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    groupBy:
      property: note.status
      direction: DESC
    order:
      - file.name
      - note.status
";
        let (view, cx) = mount(cx, source);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Group, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-panel-group").is_some());
        assert_eq!(
            view_snapshot(cx, &view).group_by,
            Some(("note.status".to_owned(), SortDirection::Desc))
        );
        // 未分组视图也能打开（显示「未分组」）。
        let (plain, cx) = mount(cx, TABLE);
        update_view(cx, &plain, |view, cx| {
            view.toggle_panel(BasePanel::Group, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-panel-group").is_some());
        assert!(view_snapshot(cx, &plain).group_by.is_none());
    }

    #[gpui::test]
    fn panels_are_mutually_exclusive(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::Sort, cx));
        cx.run_until_parked();
        assert_eq!(view_snapshot(cx, &view).panel, Some(BasePanel::Sort));
        assert!(cx.debug_bounds("base-panel-sort").is_some());

        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Properties, cx)
        });
        cx.run_until_parked();
        assert_eq!(view_snapshot(cx, &view).panel, Some(BasePanel::Properties));
        assert!(
            cx.debug_bounds("base-panel-sort").is_none(),
            "同时只开一个面板"
        );
        assert!(cx.debug_bounds("base-panel-properties").is_some());

        // 再点同一动作：收起。
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Properties, cx)
        });
        cx.run_until_parked();
        assert_eq!(view_snapshot(cx, &view).panel, None);
        assert!(cx.debug_bounds("base-panel-properties").is_none());
    }

    #[gpui::test]
    fn filter_chips_add_and_remove_emit_write_back(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    name: \"筛选\"
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);

        update_view(cx, &view, |view, cx| {
            view.add_filter("file.hasTag(\"book\")".to_owned(), cx);
        });
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
            } => {
                assert_eq!(items.len(), 1);
                match &items[0] {
                    FilterNode::Stmt { source, .. } => {
                        assert_eq!(source, "file.hasTag(\"book\")");
                    }
                    other => panic!("期望 Stmt，实际 {other:?}"),
                }
            }
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }

        // 应用写回后再追加一条：chips 变成两条。
        apply_filters_writeback(cx, &view, vec!["file.hasTag(\"book\")".to_owned()]);
        update_view(cx, &view, |view, cx| {
            view.add_filter("note.price > 2".to_owned(), cx)
        });
        assert_eq!(
            view_snapshot(cx, &view).filter_chips.len(),
            1,
            "视图未应用写回前仍是旧 chips"
        );
        match &events.borrow()[1] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
                ..
            } => {
                assert_eq!(items.len(), 2, "追加到 and 列表末尾");
                match &items[1] {
                    FilterNode::Stmt { source, .. } => assert_eq!(source, "note.price > 2"),
                    other => panic!("期望 Stmt，实际 {other:?}"),
                }
            }
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }

        // 删除第 0 条 → 只剩一条。
        apply_filters_writeback(
            cx,
            &view,
            vec![
                "file.hasTag(\"book\")".to_owned(),
                "note.price > 2".to_owned(),
            ],
        );
        update_view(cx, &view, |view, cx| view.remove_filter(0, cx));
        match &events.borrow()[2] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
                ..
            } => {
                assert_eq!(items.len(), 1);
                match &items[0] {
                    FilterNode::Stmt { source, .. } => assert_eq!(source, "note.price > 2"),
                    other => panic!("期望 Stmt，实际 {other:?}"),
                }
            }
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }

        // 删空 → Filters(None)（删除整个字段）。
        apply_filters_writeback(cx, &view, vec!["note.price > 2".to_owned()]);
        update_view(cx, &view, |view, cx| view.remove_filter(0, cx));
        assert_eq!(
            events.borrow()[3],
            BaseEvent::WriteBack {
                change: ViewChange::Filters(None),
            }
        );
        // 越界 / 空语句不发事件。
        update_view(cx, &view, |view, cx| view.remove_filter(9, cx));
        update_view(cx, &view, |view, cx| view.add_filter("   ".to_owned(), cx));
        assert_eq!(events.borrow().len(), 4);
    }

    #[gpui::test]
    fn filter_draft_commit_adds_statement(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.set_filter_draft("  note.status == \"Done\"  ".to_owned(), cx);
        });
        update_view(cx, &view, |view, cx| view.commit_filter_draft(cx));
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
                ..
            } => match &items[0] {
                FilterNode::Stmt { source, .. } => assert_eq!(source, "note.status == \"Done\""),
                other => panic!("期望 Stmt，实际 {other:?}"),
            },
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }
        // 空白草稿不提交。
        update_view(cx, &view, |view, cx| {
            view.set_filter_draft("   ".to_owned(), cx)
        });
        update_view(cx, &view, |view, cx| view.commit_filter_draft(cx));
        assert_eq!(events.borrow().len(), 1);
    }

    #[gpui::test]
    fn filter_panel_renders_condition_rows_and_add_entry(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.folder == \"00_Inbox\"'
";
        let (view, cx) = mount(cx, source);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-panel-filter").is_some());
        assert!(cx.debug_bounds("base-filter-combinator").is_some());
        assert!(cx.debug_bounds("base-filter-condition-0").is_some());
        assert!(cx.debug_bounds("base-filter-property-0").is_some());
        assert!(cx.debug_bounds("base-filter-operator-0").is_some());
        assert!(cx.debug_bounds("base-filter-value-0").is_some());
        assert!(cx.debug_bounds("base-filter-remove-0").is_some());
        assert!(cx.debug_bounds("base-filter-add").is_some());
        // 可解析 → 转成条件行，不再渲染只读 chips。
        assert!(cx.debug_bounds("base-filter-chip-0").is_none());
        assert!(cx.debug_bounds("base-filters-read-only").is_none());
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.filter_combinator, FilterCombinator::All);
        assert_eq!(
            snapshot.filter_conditions,
            vec![FilterCondition {
                property: "file.folder".to_owned(),
                operator: FilterOperator::Is,
                value: "00_Inbox".to_owned(),
            }]
        );
    }

    #[gpui::test]
    fn nested_filter_groups_render_hierarchy(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"Alpha\"'
        - or:
            - 'note.price > 2'
            - 'file.tags.contains(\"a\")'
";
        let (view, cx) = mount(cx, source);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        cx.run_until_parked();
        // 组层级：根组合器 + 子组容器 + 子组组合器行 + 组内条件行。
        assert!(cx.debug_bounds("base-filter-combinator").is_some());
        assert!(cx.debug_bounds("base-filter-group-1").is_some());
        assert!(cx.debug_bounds("base-filter-group-combinator-1").is_some());
        assert!(cx.debug_bounds("base-filter-group-remove-1").is_some());
        assert!(
            cx.debug_bounds("base-filter-group-add-condition-1")
                .is_some(),
            "子组内可加条件"
        );
        assert!(cx.debug_bounds("base-filter-group-add-group-1").is_some());
        assert!(cx.debug_bounds("base-filter-condition-0").is_some());
        assert!(cx.debug_bounds("base-filter-condition-1").is_some());
        assert!(cx.debug_bounds("base-filter-condition-2").is_some());
        assert!(cx.debug_bounds("base-filter-add").is_some());
        assert!(cx.debug_bounds("base-filter-add-group").is_some());
        assert!(cx.debug_bounds("base-filters-read-only").is_none());

        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.filter_combinator, FilterCombinator::All);
        assert_eq!(
            snapshot.filter_condition_paths,
            vec![vec![0], vec![1, 0], vec![1, 1]],
            "根条件 + 组内两条条件按 DFS 文档序"
        );
        assert_eq!(snapshot.filter_conditions.len(), 3);
        match snapshot.filter_tree.as_ref().expect("嵌套筛选树") {
            FilterNode::And { items, .. } => {
                assert_eq!(items.len(), 2);
                assert!(
                    matches!(&items[1], FilterNode::Or { items, .. } if items.len() == 2),
                    "第二项是 or 子组"
                );
            }
            other => panic!("期望根 and，实际 {other:?}"),
        }
    }

    #[gpui::test]
    fn cycle_nested_group_combinator_emits_tree(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"Alpha\"'
        - or:
            - 'file.name == \"Beta\"'
            - 'file.name == \"Gamma\"'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.cycle_filter_group_combinator(&[1], cx)
        });
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
            } => {
                assert_eq!(items.len(), 2);
                match &items[0] {
                    FilterNode::Stmt { source, .. } => assert_eq!(source, "file.name == \"Alpha\""),
                    other => panic!("期望根条件，实际 {other:?}"),
                }
                match &items[1] {
                    FilterNode::Not { items, .. } => {
                        assert_eq!(items.len(), 2, "ANY → NOT 保留组内条件");
                    }
                    other => panic!("期望 not 子组，实际 {other:?}"),
                }
            }
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }
        // 条件路径不变，选择器仍按扁平下标定位。
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(
            snapshot.filter_condition_paths,
            vec![vec![0], vec![1, 0], vec![1, 1]]
        );
        assert_eq!(snapshot.filter_combinator, FilterCombinator::All);
    }

    #[gpui::test]
    fn top_level_combinator_cycles_around_nested_groups(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"Alpha\"'
        - or:
            - 'file.name == \"Beta\"'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.cycle_filter_combinator(cx));
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::Or { items, .. })),
            } => {
                assert_eq!(items.len(), 2, "顶层组合器包住根组全部子节点");
                assert!(matches!(&items[1], FilterNode::Or { .. }));
            }
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }
        assert_eq!(
            view_snapshot(cx, &view).filter_combinator,
            FilterCombinator::Any
        );
    }

    #[gpui::test]
    fn add_filter_group_and_condition_emits_nested_tree(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        // 新建子组：预置一条默认条件（模型不允许空子组序列化）。
        update_view(cx, &view, |view, cx| {
            let _ = view.add_filter_group(&[], cx);
        });
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
            } => match items.as_slice() {
                [FilterNode::And { items, .. }] => match items.as_slice() {
                    [FilterNode::Stmt { source, .. }] => {
                        assert_eq!(source, "file.name == \"\"")
                    }
                    other => panic!("期望默认条件，实际 {other:?}"),
                },
                other => panic!("期望单子组，实际 {other:?}"),
            },
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }
        // 组内再加一条条件 → 仍是单子组、组内两条。
        update_view(cx, &view, |view, cx| {
            let _ = view.add_filter_condition_in_group(&[0], cx);
        });
        match &events.borrow()[1] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
            } => match items.as_slice() {
                [FilterNode::And { items, .. }] => assert_eq!(items.len(), 2),
                other => panic!("期望单子组，实际 {other:?}"),
            },
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }
        // 删组 → 根组为空 → Filters(None)（删除整个字段）。
        update_view(cx, &view, |view, cx| view.remove_filter_group(&[0], cx));
        assert_eq!(
            events.borrow()[2],
            BaseEvent::WriteBack {
                change: ViewChange::Filters(None),
            }
        );
    }

    #[gpui::test]
    fn remove_last_nested_condition_prunes_empty_group(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"Alpha\"'
        - or:
            - 'file.name == \"Beta\"'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.remove_filter_condition(1, cx));
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
            } => {
                assert_eq!(items.len(), 1, "空子组被剔除");
                assert!(matches!(&items[0], FilterNode::Stmt { .. }));
            }
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }
        assert_eq!(
            view_snapshot(cx, &view).filter_condition_paths,
            vec![vec![0]]
        );
    }

    #[gpui::test]
    fn nested_condition_edit_keeps_tree_shape(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"Alpha\"'
        - or:
            - 'file.name == \"Beta\"'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.set_filter_value(1, "Gamma".to_owned(), cx)
        });
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
            } => match &items[1] {
                FilterNode::Or { items, .. } => match &items[0] {
                    FilterNode::Stmt { source, .. } => assert_eq!(source, "file.name == \"Gamma\""),
                    other => panic!("期望组内条件，实际 {other:?}"),
                },
                other => panic!("期望 or 子组，实际 {other:?}"),
            },
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        };
    }

    #[gpui::test]
    fn unsupported_nested_group_stays_read_only(cx: &mut TestAppContext) {
        // 组内语句不可解析（`hasTag` 不是 12 种操作符之一）→ 整体只读。
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"Alpha\"'
        - or:
            - 'file.hasTag(\"book\")'
";
        let (view, cx) = mount(cx, source);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filters-read-only").is_some());
        assert!(cx.debug_bounds("base-filter-group-1").is_none());
        assert!(cx.debug_bounds("base-filter-add").is_none());
        let snapshot = view_snapshot(cx, &view);
        assert!(snapshot.filter_conditions.is_empty());
        assert!(snapshot.filter_tree.is_none());
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.add_filter_group(&[], cx);
            view.cycle_filter_group_combinator(&[0], cx);
            view.remove_filter_condition(0, cx);
        });
        assert!(events.borrow().is_empty(), "只读形态不发写回");
    }

    #[gpui::test]
    fn unparsable_and_filters_render_read_only_chips(cx: &mut TestAppContext) {
        // `file.hasTag(...)` 不是 12 种操作符之一 → 只读 chips + 提示，不丢用户内容。
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.hasTag(\"book\")'
";
        let (view, cx) = mount(cx, source);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-chip-0").is_some());
        assert!(cx.debug_bounds("base-filter-chip-remove-0").is_some());
        assert!(cx.debug_bounds("base-filters-read-only").is_some());
        assert!(cx.debug_bounds("base-filter-add").is_none());
        assert!(cx.debug_bounds("base-filter-condition-0").is_none());
        let snapshot = view_snapshot(cx, &view);
        assert!(snapshot.filter_conditions.is_empty());
        // 只读形态下结构化编辑全部不发事件。
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.add_filter_condition(cx);
            view.cycle_filter_combinator(cx);
            view.remove_filter_condition(0, cx);
        });
        assert!(events.borrow().is_empty(), "只读形态不发写回");
    }

    #[gpui::test]
    fn read_only_filters_hide_add_entry(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      or:
        - 'file.hasTag(\"a\")'
        - 'note.price > 1'
";
        let (view, cx) = mount(cx, source);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filters-read-only").is_some());
        assert!(
            cx.debug_bounds("base-filter-add").is_none(),
            "只读形态无添加入口"
        );
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.add_filter("note.x > 1".to_owned(), cx)
        });
        assert!(events.borrow().is_empty(), "只读形态不发写回");
    }

    #[gpui::test]
    fn parse_error_renders_error_bar_with_span(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, "views: 42\n");
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-error").is_some(), "错误条必须可见");
        assert!(
            cx.debug_bounds("base-toolbar").is_some(),
            "源码视图仍有工具条"
        );
        assert!(
            cx.debug_bounds("base-header-row").is_none(),
            "解析失败不渲染表格"
        );
        let snapshot = view_snapshot(cx, &view);
        assert!(snapshot.error.is_some());
        assert!(snapshot.columns.is_empty());
        assert_eq!(snapshot.result_count, 0);
        cx.read(|app| {
            let error = view.read(app).document().error().expect("错误态");
            assert!(error.span.is_some(), "配置错误必须带源码区间");
        });
    }

    #[gpui::test]
    fn kanban_view_renders_columns(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: kanban
    groupBy:
      property: note.status
";
        let (view, cx) = mount(cx, source);
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-kanban").is_some(),
            "kanban 列必须渲染"
        );
        assert!(cx.debug_bounds("base-empty").is_none());
        assert!(cx.debug_bounds("base-header-row").is_none());
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(
            snapshot
                .kanban_columns
                .iter()
                .map(|column| (column.key.as_str(), column.card_count))
                .collect::<Vec<_>>(),
            vec![("Done", 1), ("Todo", 1)],
            "kanban 按 groupBy 分列"
        );
        assert_eq!(snapshot.view_tabs, vec!["kanban".to_owned()]);
        assert_eq!(
            snapshot.group_by,
            Some(("note.status".to_owned(), SortDirection::Asc)),
            "kanban 的 groupBy 仍可读（配置保留）"
        );
    }

    #[gpui::test]
    fn kanban_drop_emits_move_card_for_note_property(cx: &mut TestAppContext) {
        let (view, cx) = mount(
            cx,
            "views:\n  - type: kanban\n    groupBy:\n      property: note.status\n",
        );
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.drop_kanban_card(
                &KanbanDrag {
                    note_id: "n1".to_owned(),
                    title: "Alpha".to_owned(),
                },
                "Todo".to_owned(),
                "Todo".to_owned(),
                cx,
            );
        });
        let events_ref = events.borrow();
        match &events_ref[0] {
            BaseEvent::MoveCard {
                note_id,
                property,
                value,
                target,
            } => {
                assert_eq!(note_id, "n1");
                assert_eq!(property, "status");
                assert_eq!(value, "Todo");
                assert_eq!(target, "Todo");
            }
            other => panic!("期望 MoveCard，实际 {other:?}"),
        }
    }

    #[gpui::test]
    fn kanban_file_property_is_read_only(cx: &mut TestAppContext) {
        let (view, cx) = mount(
            cx,
            "views:\n  - type: kanban\n    groupBy:\n      property: file.folder\n",
        );
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.drop_kanban_card(
                &KanbanDrag {
                    note_id: "n1".to_owned(),
                    title: "Alpha".to_owned(),
                },
                "books".to_owned(),
                "books".to_owned(),
                cx,
            );
        });
        assert!(events.borrow().is_empty(), "file.* 分组不允许拖拽写回");
    }

    #[gpui::test]
    fn unsupported_view_shows_type_in_empty_state(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, "views:\n  - type: map\n");
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-empty").is_some());
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.unsupported.as_deref(), Some("map"));
        assert!(snapshot.rows.is_empty());
    }

    #[gpui::test]
    fn empty_views_and_no_rows_show_empty_states(cx: &mut TestAppContext) {
        // 无 views。
        let (view, cx) = mount(cx, "# 空 .base\n");
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-empty").is_some());
        assert!(view_snapshot(cx, &view).view_tabs.is_empty());

        // 有视图但被 limit 截断到 0 行。
        let (view, cx) = mount(cx, "views:\n  - type: table\n    limit: 0\n");
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-empty").is_some());
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.view_tabs.len(), 1);
        assert!(snapshot.rows.is_empty());
        assert_eq!(snapshot.result_count, 0);
    }

    #[gpui::test]
    fn warnings_are_exposed_and_rendered(cx: &mut TestAppContext) {
        // `and` / `or` 并存：宽松取 `and` + U-08 警告（§6.3-C）。
        let source = "\
filters:
  and:
    - 'file.hasTag(\"book\")'
  or:
    - 'note.price > 10'
views:
  - type: table
    order:
      - file.name
";
        let (view, cx) = mount(cx, source);
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-warnings").is_some(), "警告条必须可见");
        assert!(cx.debug_bounds("base-warning-0").is_some());
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.warnings.len(), 1);
        assert!(
            snapshot.warnings[0].contains("同时包含"),
            "U-08 并存警告：{:?}",
            snapshot.warnings
        );
    }

    #[gpui::test]
    fn chinese_and_emoji_titles_render_without_panic(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    name: \"📚 书单\"
    order:
      - file.name
      - note.价格
";
        let notes = NotesView::from_raw(vec![
            raw("n1", "中文笔记 📚", "中文/笔记", &[("价格", "42")]),
            raw("base", "书单.base", "书单.base", &[]),
        ]);
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = FixedRng;
        let document = BaseDocument::load(source.to_owned(), notes, None, 3, 0, &clock, &mut rng);
        let (view, cx) = mount_document(cx, document);
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-view").is_some());
        assert!(cx.debug_bounds("base-toolbar").is_some());
        assert!(cx.debug_bounds("base-view-selector").is_some());
        assert!(cx.debug_bounds("base-result-count").is_some());
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.view_tabs, vec!["📚 书单".to_owned()]);
        assert_eq!(snapshot.columns, vec!["name".to_owned(), "价格".to_owned()]);
        assert_eq!(snapshot.rows[0][0], "中文笔记 📚");
        assert_eq!(snapshot.rows[0][1], "42");
        // 中文搜索也不 panic。
        update_view(cx, &view, |view, cx| view.set_search("中文".to_owned(), cx));
        assert_eq!(view_snapshot(cx, &view).result_count, 1);
    }

    #[gpui::test]
    fn view_management_emits_doc_changes(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);

        update_view(cx, &view, |view, cx| view.add_view(cx));
        update_view(cx, &view, |view, cx| view.duplicate_view(cx));
        update_view(cx, &view, |view, cx| view.delete_view(cx));
        update_view(cx, &view, |view, cx| view.cycle_view_type(cx));

        let events_ref = events.borrow();
        assert!(matches!(
            &events_ref[0],
            BaseEvent::WriteBackDoc {
                change: ViewDocChange::Add { .. }
            }
        ));
        assert!(matches!(
            &events_ref[1],
            BaseEvent::WriteBackDoc {
                change: ViewDocChange::Duplicate { .. }
            }
        ));
        assert!(matches!(
            &events_ref[2],
            BaseEvent::WriteBackDoc {
                change: ViewDocChange::Remove { .. }
            }
        ));
        assert!(
            matches!(
                &events_ref[3],
                BaseEvent::WriteBackDoc {
                    change: ViewDocChange::SetType {
                        view_type: ViewType::Cards,
                        ..
                    }
                }
            ),
            "实际事件：{events_ref:?}"
        );
    }

    #[gpui::test]
    fn switching_to_kanban_does_not_default_group_by(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, "views:\n  - type: list\n");
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.cycle_view_type(cx)); // list -> kanban

        let events_ref = events.borrow();
        assert_eq!(events_ref.len(), 1, "只发 SetType，不再自动设 groupBy");
        assert!(matches!(
            &events_ref[0],
            BaseEvent::WriteBackDoc {
                change: ViewDocChange::SetType {
                    view_type: ViewType::Kanban,
                    ..
                }
            }
        ));
    }

    #[gpui::test]
    fn toolbar_action_highlights_enabled_features(cx: &mut TestAppContext) {
        let source = "views:\n  - type: table\n    sort:\n      - property: file.name\n        direction: ASC\n    groupBy:\n      property: note.status\n    filters:\n      and:\n        - 'file.name == \"x\"'\n";
        let (view, cx) = mount(cx, source);
        assert!(
            cx.read(|app| view.read(app).panel_action_active(BasePanel::Sort)),
            "有排序时排序高亮"
        );
        assert!(
            cx.read(|app| view.read(app).panel_action_active(BasePanel::Group)),
            "有 groupBy 时分组高亮"
        );
        assert!(
            cx.read(|app| view.read(app).panel_action_active(BasePanel::Filter)),
            "有 filters 时筛选高亮"
        );
        assert!(
            !cx.read(|app| view.read(app).panel_action_active(BasePanel::Search)),
            "未搜索时不高亮"
        );
        assert!(
            !cx.read(|app| view.read(app).panel_action_active(BasePanel::Properties)),
            "属性面板未展开时不高亮"
        );
        update_view(cx, &view, |view, cx| {
            view.set_search("Alpha".to_owned(), cx)
        });
        assert!(
            cx.read(|app| view.read(app).panel_action_active(BasePanel::Search)),
            "有搜索词时搜索高亮"
        );
    }

    #[gpui::test]
    fn kanban_without_group_shows_setup_and_picks_property(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, "views:\n  - type: kanban\n");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-kanban-setup").is_some(),
            "新看板先显示添加列空态"
        );
        assert!(cx.debug_bounds("base-kanban-add-group").is_some());
        let (events, _subscription) = subscribe(cx, &view);
        let button = cx
            .debug_bounds("base-kanban-add-group")
            .expect("选择属性按钮");
        cx.simulate_click(button.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-kanban-group-options").is_some(),
            "点按钮展开属性列表"
        );
        let option = cx
            .debug_bounds("base-kanban-group-option-0")
            .expect("至少一个可分组的笔记属性");
        cx.simulate_click(option.center(), Modifiers::default());
        cx.run_until_parked();
        let events_ref = events.borrow();
        assert!(
            matches!(
                &events_ref[0],
                BaseEvent::WriteBackDoc {
                    change: ViewDocChange::SetGroupBy {
                        group_by: Some(group),
                        ..
                    }
                } if group.property.starts_with("note.")
            ),
            "实际事件：{events_ref:?}"
        );
    }

    #[gpui::test]
    fn group_panel_cycles_property_direction_and_limit(cx: &mut TestAppContext) {
        // 未分组 → 第一项分组属性。
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.cycle_group_property(cx));
        let events_ref = events.borrow();
        assert!(
            matches!(
                &events_ref[0],
                BaseEvent::WriteBackDoc {
                    change: ViewDocChange::SetGroupBy {
                        group_by: Some(_),
                        ..
                    }
                }
            ),
            "实际事件：{events_ref:?}"
        );
        drop(events_ref);

        // 已分组 → 方向翻转。
        let (view, cx) = mount(
            cx,
            "views:\n  - type: table\n    groupBy:\n      property: note.status\n",
        );
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_group_direction(cx));
        let events_ref = events.borrow();
        match &events_ref[0] {
            BaseEvent::WriteBackDoc {
                change:
                    ViewDocChange::SetGroupBy {
                        group_by: Some(group),
                        ..
                    },
            } => assert_eq!(group.direction, SortDirection::Desc),
            other => panic!("期望方向写回，实际 {other:?}"),
        }
        drop(events_ref);

        // 无 limit → 10。
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.cycle_limit(cx));
        let events_ref = events.borrow();
        assert!(
            matches!(
                &events_ref[0],
                BaseEvent::WriteBackDoc {
                    change: ViewDocChange::SetLimit {
                        limit: Some(10),
                        ..
                    }
                }
            ),
            "实际事件：{events_ref:?}"
        );
    }

    #[gpui::test]
    fn right_click_header_opens_menu_and_info_icon_does_not(cx: &mut TestAppContext) {
        let (_view, cx) = mount(cx, TABLE);
        cx.run_until_parked();

        let info = cx
            .debug_bounds("base-header-info-note.price")
            .expect("ⓘ 图标存在");
        cx.simulate_mouse_down(info.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-column-menu").is_none(),
            "点 ⓘ 不再打开列菜单"
        );

        let header = cx.debug_bounds("base-header-note.price").expect("列头存在");
        cx.simulate_mouse_down(header.center(), MouseButton::Right, Modifiers::default());
        cx.run_until_parked();
        let menu = cx
            .debug_bounds("base-column-menu")
            .expect("右键列头打开列菜单");
        assert!(
            (menu.origin.x - header.center().x).as_f32().abs() < 1.0,
            "菜单贴右键位置弹出：menu={:?} click={:?}",
            menu.origin,
            header.center()
        );

        // 点菜单外：浮层关闭（关闭动作在 mouse-up 的 click 上）。
        cx.simulate_click(gpui::point(px(320.0), px(240.0)), Modifiers::default());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-column-menu").is_none(),
            "点菜单外关闭浮层"
        );
    }

    #[gpui::test]
    fn column_menu_summary_and_sort(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        cx.run_until_parked();
        update_view(cx, &view, |view, cx| {
            view.toggle_column_menu("note.price", cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-column-menu").is_some());
        assert!(cx.debug_bounds("base-column-menu-hide-column").is_some());
        assert!(cx.debug_bounds("base-column-menu-summaries").is_some());
        assert!(cx.debug_bounds("base-column-menu-sort-desc").is_some());

        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.apply_column_menu_item(ColumnMenuItem::SortDesc, cx);
        });
        let events_ref = events.borrow();
        match &events_ref[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Sort(sort),
            } => {
                assert_eq!(sort.len(), 1);
                assert_eq!(sort[0].property, "note.price");
                assert_eq!(sort[0].direction, SortDirection::Desc);
            }
            other => panic!("期望 Sort 写回，实际 {other:?}"),
        }
        drop(events_ref);

        update_view(cx, &view, |view, cx| {
            view.toggle_column_menu("note.price", cx);
            view.apply_column_menu_item(ColumnMenuItem::Summaries, cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-summary-menu").is_some());
        assert!(cx.debug_bounds("base-summary-choice-average").is_some());

        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.set_summary("note.price", Some(SummaryChoice::Average), cx);
        });
        let events_ref = events.borrow();
        match &events_ref[0] {
            BaseEvent::WriteBackDoc {
                change: ViewDocChange::SetSummaries { summaries, .. },
            } => assert_eq!(
                summaries.get("note.price").map(String::as_str),
                Some("Average")
            ),
            other => panic!("期望 SetSummaries，实际 {other:?}"),
        }
    }

    /// 打开「配置视图」面板（视图下拉当前项右侧 `›`）。
    fn open_view_config_panel(cx: &mut VisualTestContext) {
        let bounds = cx
            .debug_bounds("base-view-config-open")
            .expect("当前视图右侧必须有「配置视图」入口");
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.run_until_parked();
    }

    /// 视图下拉：搜索框按名称过滤（忽略大小写），Esc 关闭下拉。
    #[gpui::test]
    fn view_dropdown_search_filters_views(cx: &mut TestAppContext) {
        let (_view, cx) = mount(
            cx,
            "views:\n  - type: table\n    name: Alpha\n    order:\n      - file.name\n  - type: table\n    name: Beta\n    order:\n      - file.name\n",
        );
        let selector = cx
            .debug_bounds("base-view-selector")
            .expect("视图选择器必须可见");
        cx.simulate_click(selector.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-view-search").is_some(),
            "下拉顶部必须有搜索框"
        );
        assert!(cx.debug_bounds("base-tab-0").is_some());
        assert!(cx.debug_bounds("base-tab-1").is_some());

        // 打开下拉即聚焦搜索框：直接键入按名称过滤（忽略大小写）。
        cx.simulate_input("alpha");
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-tab-0").is_some(), "「Alpha」命中");
        assert!(cx.debug_bounds("base-tab-1").is_none(), "「Beta」被过滤");

        // 无匹配 → 空态提示；Esc 关闭下拉并清空搜索。
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("不存在");
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-tab-0").is_none());
        assert!(cx.debug_bounds("base-tab-1").is_none());
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-panel-view").is_none(),
            "Esc 关闭视图下拉"
        );
    }

    /// 「＋ 添加视图」展开 4 种布局；选择看板 → 带 `groupBy: note.status` 的 `Add`。
    #[gpui::test]
    fn view_add_menu_expands_four_layouts(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        let add = cx
            .debug_bounds("base-view-add")
            .expect("「＋ 添加视图」必须可见");
        cx.simulate_click(add.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-view-add-table").is_some());
        assert!(cx.debug_bounds("base-view-add-cards").is_some());
        assert!(cx.debug_bounds("base-view-add-list").is_some());
        assert!(cx.debug_bounds("base-view-add-kanban").is_some());

        let kanban = cx
            .debug_bounds("base-view-add-kanban")
            .expect("看板布局项必须可见");
        cx.simulate_click(kanban.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            events.borrow().as_slice(),
            &[BaseEvent::WriteBackDoc {
                change: ViewDocChange::Add {
                    name: Some("看板 2".to_owned()),
                    view_type: ViewType::Kanban,
                    group_by: None,
                },
            }]
        );
        assert!(
            cx.debug_bounds("base-view-add-kanban").is_none(),
            "选择后布局菜单收起"
        );
    }

    /// 4 种布局各自发 `WriteBackDoc::Add`（名称 = 类型标签 + 去重序号）。
    #[gpui::test]
    fn add_view_of_each_type_emits_add(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        for view_type in ViewTypeOption::ALL {
            update_view(cx, &view, |view, cx| {
                view.add_view_of_type(view_type.clone(), cx)
            });
        }
        let events_ref = events.borrow();
        let adds: Vec<(String, ViewType, bool)> = events_ref
            .iter()
            .filter_map(|event| match event {
                BaseEvent::WriteBackDoc {
                    change:
                        ViewDocChange::Add {
                            name,
                            view_type,
                            group_by,
                        },
                } => Some((
                    name.clone().unwrap_or_default(),
                    view_type.clone(),
                    group_by.is_some(),
                )),
                _ => None,
            })
            .collect();
        assert_eq!(
            adds,
            vec![
                ("表格 2".to_owned(), ViewType::Table, false),
                ("卡片 2".to_owned(), ViewType::Cards, false),
                ("列表 2".to_owned(), ViewType::List, false),
                ("看板 2".to_owned(), ViewType::Kanban, false),
            ],
            "4 种布局各发一次 Add；新看板先不设 groupBy"
        );
    }

    /// 配置视图面板：打开（自动进入名称输入）→ × 关闭整个视图面板。
    #[gpui::test]
    fn view_config_panel_opens_and_closes(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);
        assert!(
            cx.debug_bounds("base-view-config").is_some(),
            "配置视图面板必须打开"
        );
        assert!(
            cx.debug_bounds("base-view-rename-input").is_some(),
            "名称行内输入框必须可见"
        );
        assert!(cx.debug_bounds("base-view-layout").is_some());
        assert!(cx.debug_bounds("base-view-row-height").is_some());

        // `‹ 配置视图` 回到视图下拉（搜索框恢复可用）。
        let back = cx
            .debug_bounds("base-view-config-back")
            .expect("‹ 返回按钮必须可见");
        cx.simulate_click(back.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-view-config").is_none(),
            "返回后收起配置视图"
        );
        assert!(
            cx.debug_bounds("base-panel-view").is_some(),
            "返回后回到视图下拉"
        );
        assert!(
            cx.debug_bounds("base-view-search").is_some(),
            "返回后搜索框恢复"
        );

        // 再进配置视图 → × 关闭整个视图面板。
        open_view_config_panel(cx);
        let close = cx
            .debug_bounds("base-view-config-close")
            .expect("× 必须可见");
        cx.simulate_click(close.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-view-config").is_none());
        assert!(
            cx.debug_bounds("base-panel-view").is_none(),
            "× 关闭整个视图面板"
        );
    }

    /// 布局下拉：4 项，选择卡片 → `SetType { view_type: Cards }`。
    #[gpui::test]
    fn view_config_layout_selection_emits_set_type(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);

        let layout = cx
            .debug_bounds("base-view-layout")
            .expect("布局下拉必须可见");
        cx.simulate_click(layout.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-view-layout-table").is_some());
        assert!(cx.debug_bounds("base-view-layout-cards").is_some());
        assert!(cx.debug_bounds("base-view-layout-list").is_some());
        assert!(cx.debug_bounds("base-view-layout-kanban").is_some());

        let cards = cx
            .debug_bounds("base-view-layout-cards")
            .expect("卡片布局项必须可见");
        cx.simulate_click(cards.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            events.borrow().as_slice(),
            &[BaseEvent::WriteBackDoc {
                change: ViewDocChange::SetType {
                    index: 0,
                    view_type: ViewType::Cards,
                },
            }]
        );
        assert!(
            cx.debug_bounds("base-view-layout-cards").is_none(),
            "选择后收起布局下拉"
        );
    }

    /// 行高：低 24 / 中 32 / 高 40，只改会话内 UI 状态（不发写回事件）。
    #[gpui::test]
    fn view_config_row_height_changes_ui_without_event(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);
        assert_eq!(
            cx.debug_bounds("base-row-0")
                .expect("表格行必须可见")
                .size
                .height,
            px(24.0),
            "默认低行高 24"
        );

        let row_height = cx
            .debug_bounds("base-view-row-height")
            .expect("行高下拉必须可见");
        cx.simulate_click(row_height.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-view-row-height-low").is_some());
        assert!(cx.debug_bounds("base-view-row-height-medium").is_some());
        assert!(cx.debug_bounds("base-view-row-height-high").is_some());

        let high = cx
            .debug_bounds("base-view-row-height-high")
            .expect("高行高项必须可见");
        cx.simulate_click(high.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            cx.debug_bounds("base-row-0")
                .expect("表格行必须可见")
                .size
                .height,
            px(40.0),
            "高行高 40"
        );
        assert!(events.borrow().is_empty(), "行高只改 UI，不发写回事件");
        assert_eq!(view_snapshot(cx, &view).row_height, RowHeight::High);
    }

    /// 行高同样作用于列表行（看板卡片不受影响）。
    #[gpui::test]
    fn row_height_applies_to_list_rows(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, LIST);
        update_view(cx, &view, |view, cx| {
            view.set_row_height(RowHeight::High, cx)
        });
        cx.run_until_parked();
        assert_eq!(
            cx.debug_bounds("base-list-row-0")
                .expect("列表行必须可见")
                .size
                .height,
            px(40.0),
            "列表行高跟随会话内行高"
        );
    }

    /// ⋮ 菜单：复制 / 删除各发一次 `WriteBackDoc`。
    #[gpui::test]
    fn view_config_menu_duplicate_and_delete_emit_events(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);

        let menu = cx
            .debug_bounds("base-view-config-menu")
            .expect("⋮ 菜单按钮必须可见");
        cx.simulate_click(menu.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-view-menu-default").is_some());
        assert!(cx.debug_bounds("base-view-menu-duplicate").is_some());
        assert!(cx.debug_bounds("base-view-menu-delete").is_some());

        let duplicate = cx
            .debug_bounds("base-view-menu-duplicate")
            .expect("复制视图项必须可见");
        cx.simulate_click(duplicate.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            events.borrow().as_slice(),
            &[BaseEvent::WriteBackDoc {
                change: ViewDocChange::Duplicate { index: 0 },
            }]
        );

        // 菜单已收起，重新展开后删除。
        let menu = cx
            .debug_bounds("base-view-config-menu")
            .expect("⋮ 菜单按钮必须可见");
        cx.simulate_click(menu.center(), Modifiers::default());
        cx.run_until_parked();
        let delete = cx
            .debug_bounds("base-view-menu-delete")
            .expect("删除视图项必须可见");
        cx.simulate_click(delete.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            events.borrow().as_slice(),
            &[
                BaseEvent::WriteBackDoc {
                    change: ViewDocChange::Duplicate { index: 0 },
                },
                BaseEvent::WriteBackDoc {
                    change: ViewDocChange::Remove { index: 0 },
                },
            ]
        );
    }

    /// 仅剩 1 个视图时「删除视图」禁用（仍展示，但点击不发事件）。
    #[gpui::test]
    fn view_config_delete_disabled_for_last_view(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);
        let menu = cx
            .debug_bounds("base-view-config-menu")
            .expect("⋮ 菜单按钮必须可见");
        cx.simulate_click(menu.center(), Modifiers::default());
        cx.run_until_parked();
        let delete = cx
            .debug_bounds("base-view-menu-delete")
            .expect("禁用态仍展示「删除视图」");
        cx.simulate_click(delete.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(events.borrow().is_empty(), "最后一个视图不得删除");
    }

    /// 默认视图：只改会话内状态（不发写回事件），菜单项显示 ✓。
    #[gpui::test]
    fn view_config_default_view_is_session_only(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);
        let menu = cx
            .debug_bounds("base-view-config-menu")
            .expect("⋮ 菜单按钮必须可见");
        cx.simulate_click(menu.center(), Modifiers::default());
        cx.run_until_parked();
        let default = cx
            .debug_bounds("base-view-menu-default")
            .expect("默认视图项必须可见");
        cx.simulate_click(default.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(events.borrow().is_empty(), "默认视图不写回 `.base`");
        assert_eq!(view_snapshot(cx, &view).default_view, Some(0));
        assert!(
            cx.debug_bounds("base-view-menu-default").is_none(),
            "选择后菜单收起"
        );
    }

    #[test]
    fn view_rename_validation_rules() {
        let names = vec![Some("Books".to_owned()), Some("按状态".to_owned()), None];
        assert_eq!(
            super::validate_view_rename(&names, 0, "  我的视图  "),
            Ok("我的视图".to_owned()),
            "提交前 trim"
        );
        assert_eq!(
            super::validate_view_rename(&names, 0, " \t "),
            Err(super::ViewRenameError::Empty),
            "空白名拒绝"
        );
        assert_eq!(
            super::validate_view_rename(&names, 1, " books "),
            Err(super::ViewRenameError::Duplicate),
            "与其它视图名大小写不敏感重名（trim 后比较）"
        );
        assert_eq!(
            super::validate_view_rename(&names, 1, "按状态"),
            Ok("按状态".to_owned()),
            "排除自身：原名原样提交不算重名"
        );
        assert_eq!(
            super::validate_view_rename(&names, 0, "Books"),
            Ok("Books".to_owned()),
            "排除自身：原名原样提交不算重名"
        );
        let max = "名".repeat(super::MAX_VIEW_NAME_CHARS);
        assert_eq!(
            super::validate_view_rename(&names, 1, &max),
            Ok(max.clone()),
            "80 个字符（Unicode 字符数）允许"
        );
        let too_long = "名".repeat(super::MAX_VIEW_NAME_CHARS + 1);
        assert_eq!(
            super::validate_view_rename(&names, 1, &too_long),
            Err(super::ViewRenameError::TooLong)
        );
        assert_eq!(
            super::validate_view_rename(&names, 0, "table"),
            Ok("table".to_owned()),
            "无名视图（None）不参与去重"
        );
    }

    /// 配置视图「名称」→ 行内输入（全选当前名）→ Enter 发 `WriteBackDoc(Rename)`。
    #[gpui::test]
    fn view_rename_button_commits_new_name(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);
        assert!(
            cx.debug_bounds("base-view-rename-input").is_some(),
            "打开配置视图必须展开名称行内输入框"
        );
        // 初始值 = 当前视图名且全选：直接键入即整体替换。
        cx.simulate_input("我的视图");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        assert_eq!(
            events.borrow().as_slice(),
            &[BaseEvent::WriteBackDoc {
                change: ViewDocChange::Rename {
                    index: 0,
                    name: "我的视图".to_owned(),
                },
            }]
        );
        assert!(
            cx.debug_bounds("base-view-rename-input").is_none(),
            "提交成功后必须关闭输入态"
        );
        assert!(
            cx.debug_bounds("base-view-rename-error").is_none(),
            "成功后不显示错误"
        );
        assert!(
            cx.debug_bounds("base-view-config").is_some(),
            "配置视图面板保持打开"
        );
    }

    /// 空名 / 重名：不写回、显示错误提示、保持输入态。
    #[gpui::test]
    fn view_rename_rejects_empty_and_duplicate_names(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);

        // (a) 空白名。
        cx.simulate_input("   ");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(events.borrow().is_empty(), "空名不得写回");
        assert!(
            cx.debug_bounds("base-view-rename-error").is_some(),
            "空名必须显示错误提示"
        );
        assert!(
            cx.debug_bounds("base-view-rename-input").is_some(),
            "校验失败必须保持输入态"
        );

        // (b) 与另一个视图重名（大小写 / 首尾空白不敏感）。
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input(" 按状态 ");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(events.borrow().is_empty(), "重名不得写回");
        assert!(
            cx.debug_bounds("base-view-rename-error").is_some(),
            "重名必须显示错误提示"
        );
        assert!(cx.debug_bounds("base-view-rename-input").is_some());
    }

    /// Esc 取消：关闭输入态、不写回、无错误提示。
    #[gpui::test]
    fn view_rename_escape_cancels_without_event(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);
        cx.simulate_input("草稿");
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();

        assert!(events.borrow().is_empty(), "Esc 取消不得写回");
        assert!(cx.debug_bounds("base-view-rename-input").is_none());
        assert!(cx.debug_bounds("base-view-rename-error").is_none());
        assert!(
            cx.debug_bounds("base-view-config").is_some(),
            "取消后配置视图面板仍展开"
        );
    }

    /// 写回后重建（`replace_document`）清理输入态与订阅，不残留旧实体。
    #[gpui::test]
    fn replace_document_closes_view_rename_state(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);
        cx.simulate_input("未提交草稿");
        cx.run_until_parked();

        update_view(cx, &view, |view, cx| {
            view.replace_document(document(TWO_VIEWS), cx)
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-view-rename-input").is_none(),
            "重建后输入态必须关闭"
        );
        assert!(cx.debug_bounds("base-view-rename-error").is_none());
        assert!(
            cx.debug_bounds("base-view-config").is_none(),
            "重建后配置视图收起（搜索与展开态清理）"
        );
        assert!(events.borrow().is_empty(), "重建不产生写回事件");
    }

    /// 初始值回退：无名视图用 `view_type` 展示名（与视图 tab 文案一致）。
    #[gpui::test]
    fn view_rename_initial_value_falls_back_to_view_type(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, "views:\n  - type: list\n");
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);
        // 不输入直接 Enter：初始值就是视图类型展示名。
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(
            events.borrow().as_slice(),
            &[BaseEvent::WriteBackDoc {
                change: ViewDocChange::Rename {
                    index: 0,
                    name: "list".to_owned(),
                },
            }]
        );
    }

    /// 失焦取消：点面板里其它动作 = 点输入框外部 → 关闭输入态，不发 `Rename`。
    #[gpui::test]
    fn view_rename_blur_cancels_without_rename_event(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TWO_VIEWS);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        open_view_config_panel(cx);
        cx.simulate_input("草稿");
        cx.run_until_parked();

        // 点 ⋮ 菜单（输入框外部）：先失焦取消，再展开菜单；点「复制视图」执行动作。
        let menu = cx
            .debug_bounds("base-view-config-menu")
            .expect("⋮ 菜单按钮必须可见");
        cx.simulate_click(menu.center(), Modifiers::default());
        cx.run_until_parked();
        let duplicate = cx
            .debug_bounds("base-view-menu-duplicate")
            .expect("「复制视图」项必须可见");
        cx.simulate_click(duplicate.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-view-rename-input").is_none(),
            "点输入框外部必须关闭输入态"
        );
        assert!(
            !events.borrow().iter().any(|event| matches!(
                event,
                BaseEvent::WriteBackDoc {
                    change: ViewDocChange::Rename { .. }
                }
            )),
            "失焦取消不得写回重命名：{:?}",
            events.borrow()
        );
    }

    #[gpui::test]
    fn sticky_header_and_group_collapse(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    order:
      - file.name
    groupBy:
      property: note.status
";
        let (view, cx) = mount(cx, source);
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-header-row").is_some(), "表头必须渲染");
        assert!(
            cx.debug_bounds("base-table-body").is_some(),
            "数据区是独立滚动容器（表头吸顶）"
        );
        assert!(cx.debug_bounds("base-row-0").is_some());

        update_view(cx, &view, |view, cx| {
            view.toggle_group_collapse("Done", cx);
        });
        cx.run_until_parked();
        assert_eq!(
            view_snapshot(cx, &view).collapsed_groups,
            vec!["Done".to_owned()]
        );
        assert!(
            cx.debug_bounds("base-row-0").is_none(),
            "折叠 Done 组后组内行隐藏"
        );
        assert!(cx.debug_bounds("base-row-1").is_some(), "其它组仍显示");

        update_view(cx, &view, |view, cx| {
            view.toggle_group_collapse("Done", cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-row-0").is_some(), "再点一次展开");
    }

    #[gpui::test]
    fn column_resize_updates_header_and_rows(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        cx.run_until_parked();
        update_view(cx, &view, |view, cx| {
            view.begin_column_resize("file.name", 100.0, cx);
            view.update_column_resize(160.0, cx);
            view.finish_column_resize(cx);
        });
        cx.run_until_parked();
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(
            snapshot.column_widths,
            vec![("file.name".to_owned(), 220.0)],
            "默认 160 + 位移 60"
        );
        assert!(cx.debug_bounds("base-header-resize-file.name").is_some());
    }

    #[gpui::test]
    fn header_drag_reorders_columns(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.drop_header("note.price", "file.name", cx);
        });
        let events_ref = events.borrow();
        match &events_ref[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Order(order),
            } => {
                assert_eq!(order[0], "note.price");
                assert_eq!(order[1], "file.name");
            }
            other => panic!("期望 Order 写回，实际 {other:?}"),
        }
    }

    #[gpui::test]
    fn source_mode_renders_toolbar_only(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-header-row").is_some(),
            "表格模式有表头"
        );
        update_view(cx, &view, |view, cx| view.set_mode(BaseMode::Source, cx));
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("base-toolbar").is_some(),
            "源码模式保留工具条"
        );
        assert!(
            cx.debug_bounds("base-header-row").is_none(),
            "源码模式不渲染表格（由 shell 叠编辑器）"
        );
        // 「编辑源码」在 View 面板内（Obsidian 风格视图菜单）。
        update_view(cx, &view, |view, cx| view.toggle_panel(BasePanel::View, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-source-toggle").is_some());
    }

    #[gpui::test]
    fn grouped_table_renders_group_headers_and_summaries(cx: &mut TestAppContext) {
        // `summaries` 只对 `order` 里的列求值（引擎口径），因此 `note.price` 必须在列里。
        let source = "\
views:
  - type: table
    groupBy:
      property: note.status
    order:
      - file.name
      - note.status
      - note.price
    summaries:
      note.price: Sum
";
        let (view, cx) = mount(cx, source);
        cx.run_until_parked();
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.groups.len(), 2, "按状态分两组：{snapshot:?}");
        assert_eq!(snapshot.summaries.len(), 1);
        assert_eq!(snapshot.summaries[0].0, "note.price");
        assert_eq!(snapshot.summaries[0].1, "20.5", "Sum(12.5, 8)");
        assert!(cx.debug_bounds("base-summary-row").is_some());
        assert!(cx.debug_bounds("base-row-0").is_some());
        assert!(cx.debug_bounds("base-header-file.name").is_some());

        // 搜索过滤掉一组时，该组标题不渲染。
        update_view(cx, &view, |view, cx| {
            view.set_search("Alpha".to_owned(), cx)
        });
        cx.run_until_parked();
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.result_count, 1);
        assert_eq!(snapshot.rows.len(), 1);
    }

    // ==================== 结构化筛选构建器（属性 / 操作符 / 值） ====================

    #[test]
    fn filter_condition_expression_maps_all_operators() {
        let cases = [
            (FilterOperator::Is, "Done", "file.name == \"Done\""),
            (FilterOperator::IsNot, "Done", "file.name != \"Done\""),
            (FilterOperator::Contains, "Do", "file.name.contains(\"Do\")"),
            (
                FilterOperator::DoesNotContain,
                "Do",
                "!file.name.contains(\"Do\")",
            ),
            (
                FilterOperator::StartsWith,
                "Do",
                "file.name.startsWith(\"Do\")",
            ),
            (FilterOperator::EndsWith, "ne", "file.name.endsWith(\"ne\")"),
            (FilterOperator::Greater, "2", "file.name > 2"),
            (FilterOperator::Less, "2", "file.name < 2"),
            (FilterOperator::GreaterOrEqual, "2", "file.name >= 2"),
            (FilterOperator::LessOrEqual, "2", "file.name <= 2"),
            (FilterOperator::IsEmpty, "", "file.name == null"),
            (FilterOperator::IsNotEmpty, "", "file.name != null"),
        ];
        assert_eq!(FilterOperator::ALL.len(), cases.len(), "12 种操作符全覆盖");
        for (operator, value, expected) in cases {
            let condition = FilterCondition {
                property: "file.name".to_owned(),
                operator,
                value: value.to_owned(),
            };
            assert_eq!(condition.expression(), expected, "{operator:?}");
        }
        // 稳定 id 不重复（弹层 selector 用）。
        let mut ids: Vec<&str> = FilterOperator::ALL
            .iter()
            .map(|operator| operator.id())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), FilterOperator::ALL.len());
    }

    #[test]
    fn filter_condition_expression_quotes_and_escapes_values() {
        let expression = |value: &str| {
            FilterCondition {
                property: "note.t".to_owned(),
                operator: FilterOperator::Is,
                value: value.to_owned(),
            }
            .expression()
        };
        assert_eq!(expression(""), "note.t == \"\"", "空串");
        assert_eq!(expression("   "), "note.t == \"\"", "空白按空串");
        assert_eq!(expression("true"), "note.t == true");
        assert_eq!(expression("false"), "note.t == false");
        assert_eq!(expression("null"), "note.t == null");
        assert_eq!(expression("42"), "note.t == 42", "数字原样");
        assert_eq!(expression("-3.5"), "note.t == -3.5");
        assert_eq!(expression("00_Inbox"), "note.t == \"00_Inbox\"");
        assert_eq!(expression("NaN"), "note.t == \"NaN\"", "非数字加引号");
        assert_eq!(expression("say \"hi\""), "note.t == \"say \\\"hi\\\"\"");
        assert_eq!(expression("a\\b"), "note.t == \"a\\\\b\"");
        assert_eq!(expression("it's"), "note.t == \"it's\"");
        assert_eq!(expression("中文 😀"), "note.t == \"中文 😀\"");
        assert_eq!(expression("a\nb"), "note.t == \"a\\nb\"", "换行转义");
        assert_eq!(expression("a\tb"), "note.t == \"a\\tb\"", "制表符转义");
    }

    #[gpui::test]
    fn filter_property_choices_include_file_note_and_formula(cx: &mut TestAppContext) {
        let source = "\
formulas:
  总价: note.price * 2
properties:
  status:
    displayName: 状态
views:
  - type: table
    name: \"属性目录\"
";
        let (view, cx) = mount(cx, source);
        let choices = cx.read(|app| view.read(app).filter_property_choices());
        let expressions: Vec<&str> = choices.iter().map(|(expr, _)| expr.as_str()).collect();
        assert_eq!(
            expressions.len(),
            15 + 2 + 1,
            "15 个文件属性 + 2 个笔记属性 + 1 个公式：{expressions:?}"
        );
        assert_eq!(
            &expressions[..15],
            &[
                "file.file",
                "file.name",
                "file.basename",
                "file.fullname",
                "file.path",
                "file.folder",
                "file.ext",
                "file.size",
                "file.ctime",
                "file.mtime",
                "file.tags",
                "file.links",
                "file.embeds",
                "file.backlinks",
                "file.properties",
            ],
            "文件属性固定 15 项"
        );
        assert_eq!(
            &expressions[15..],
            &["note.price", "note.status", "formula.总价"]
        );
        // 标签：文件属性走 i18n，笔记属性优先 displayName，公式用 key。
        assert_eq!(choices[0].1, "文件");
        assert_eq!(choices[1].1, "名称");
        assert_eq!(choices[2].1, "文件名");
        assert_eq!(choices[14].1, "属性");
        assert_eq!(choices[15].1, "price");
        assert_eq!(choices[16].1, "状态");
        assert_eq!(choices[17].1, "总价");
    }

    #[gpui::test]
    fn existing_filters_parse_into_conditions(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      or:
        - 'file.folder == \"00_Inbox\"'
        - 'note.price > 2'
        - 'file.tags.contains(\"a\")'
        - 'note.status != null'
";
        let (view, cx) = mount(cx, source);
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(
            snapshot.filter_combinator,
            FilterCombinator::Any,
            "or → 任一"
        );
        assert_eq!(
            snapshot.filter_conditions,
            vec![
                FilterCondition {
                    property: "file.folder".to_owned(),
                    operator: FilterOperator::Is,
                    value: "00_Inbox".to_owned(),
                },
                FilterCondition {
                    property: "note.price".to_owned(),
                    operator: FilterOperator::Greater,
                    value: "2".to_owned(),
                },
                FilterCondition {
                    property: "file.tags".to_owned(),
                    operator: FilterOperator::Contains,
                    value: "a".to_owned(),
                },
                FilterCondition {
                    property: "note.status".to_owned(),
                    operator: FilterOperator::IsNotEmpty,
                    value: String::new(),
                },
            ]
        );
        assert!(
            cx.read(|app| view.read(app).document().filter_statements())
                .is_none(),
            "or 形态对旧 chips 路径仍是只读（结构化构建器独立工作）"
        );

        // and + 空值判定 / 比较运算。
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == null'
        - 'file.size >= 1024'
";
        let (view, cx) = mount(cx, source);
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.filter_combinator, FilterCombinator::All);
        assert_eq!(
            snapshot.filter_conditions[0].operator,
            FilterOperator::IsEmpty
        );
        assert_eq!(snapshot.filter_conditions[0].value, "");
        assert_eq!(
            snapshot.filter_conditions[1].operator,
            FilterOperator::GreaterOrEqual
        );
        assert_eq!(snapshot.filter_conditions[1].value, "1024");

        // not → 均不成立。
        let source = "\
views:
  - type: table
    filters:
      not:
        - 'file.ext == \"md\"'
";
        let (view, cx) = mount(cx, source);
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.filter_combinator, FilterCombinator::None);
        assert_eq!(snapshot.filter_conditions.len(), 1);
        assert_eq!(snapshot.filter_conditions[0].value, "md");

        // 中文属性 key 也能解析（纯解析路径，不依赖笔记集合）。
        let parsed = super::parse_filter_condition("note.价格 >= 42").expect("中文 key 可解析");
        assert_eq!(parsed.property, "note.价格");
        assert_eq!(parsed.operator, FilterOperator::GreaterOrEqual);
        assert_eq!(parsed.value, "42");
        // 裸标识符值不是字面量 → 不解析（不猜语义）。
        assert!(super::parse_filter_condition("note.price > note.other").is_none());
    }

    #[gpui::test]
    fn filter_condition_edits_emit_write_back(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    name: \"编辑\"
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);

        // 添加：默认 file.name / 是 / 空值。
        update_view(cx, &view, |view, cx| view.add_filter_condition(cx));
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
            } => {
                assert_eq!(items.len(), 1);
                match &items[0] {
                    FilterNode::Stmt { source, .. } => assert_eq!(source, "file.name == \"\""),
                    other => panic!("期望 Stmt，实际 {other:?}"),
                }
            }
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }

        // 改属性 / 操作符 / 值：每次一条 WriteBack，表达式随之变化。
        update_view(cx, &view, |view, cx| {
            view.set_filter_property(0, "note.status".to_owned(), cx)
        });
        update_view(cx, &view, |view, cx| {
            view.set_filter_operator(0, FilterOperator::Contains, cx)
        });
        update_view(cx, &view, |view, cx| {
            view.set_filter_value(0, "  Done  ".to_owned(), cx)
        });
        let expressions: Vec<String> = events
            .borrow()
            .iter()
            .map(|event| match event {
                BaseEvent::WriteBack {
                    change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
                    ..
                } => match &items[0] {
                    FilterNode::Stmt { source, .. } => source.clone(),
                    other => panic!("期望 Stmt，实际 {other:?}"),
                },
                other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
            })
            .collect();
        assert_eq!(
            expressions,
            vec![
                "file.name == \"\"".to_owned(),
                "note.status == \"\"".to_owned(),
                "note.status.contains(\"\")".to_owned(),
                "note.status.contains(\"Done\")".to_owned(),
            ]
        );

        // 写回门禁：生成的表达式能通过 plan + preview（YAML 往返语义一致）。
        let node = cx.read(|app| view.read(app).filter_node());
        apply_filters_node(cx, &view, node);
        assert_eq!(
            view_snapshot(cx, &view).filter_conditions,
            vec![FilterCondition {
                property: "note.status".to_owned(),
                operator: FilterOperator::Contains,
                value: "Done".to_owned(),
            }]
        );

        // 越界 / 空属性不发事件。
        let before = events.borrow().len();
        update_view(cx, &view, |view, cx| {
            view.set_filter_property(9, "note.x".to_owned(), cx);
            view.set_filter_operator(9, FilterOperator::Less, cx);
            view.set_filter_value(9, "x".to_owned(), cx);
            view.set_filter_property(0, "   ".to_owned(), cx);
        });
        assert_eq!(events.borrow().len(), before);
    }

    #[gpui::test]
    fn filter_combinator_cycle_emits_and_or_not(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'note.price > 2'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        assert_eq!(
            view_snapshot(cx, &view).filter_combinator,
            FilterCombinator::All
        );
        for expected in [
            FilterCombinator::Any,
            FilterCombinator::None,
            FilterCombinator::All,
        ] {
            update_view(cx, &view, |view, cx| view.cycle_filter_combinator(cx));
            assert_eq!(view_snapshot(cx, &view).filter_combinator, expected);
        }
        let kinds: Vec<&'static str> = events
            .borrow()
            .iter()
            .map(|event| match event {
                BaseEvent::WriteBack {
                    change: ViewChange::Filters(Some(node)),
                    ..
                } => node.kind(),
                other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
            })
            .collect();
        assert_eq!(kinds, vec!["or", "not", "and"], "All→Any→None→All");
        // 写回后组合器保持（YAML 往返）。
        let node = cx.read(|app| view.read(app).filter_node());
        apply_filters_node(cx, &view, node);
        assert_eq!(
            view_snapshot(cx, &view).filter_combinator,
            FilterCombinator::All
        );
        // 没有条件时循环只改状态、不发事件（下次添加条件时一起写回）。
        let source = "views:\n  - type: table\n";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.cycle_filter_combinator(cx));
        assert_eq!(
            view_snapshot(cx, &view).filter_combinator,
            FilterCombinator::Any
        );
        assert!(events.borrow().is_empty());
    }

    #[gpui::test]
    fn filter_condition_remove_and_clear_emit_none(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'note.price > 2'
        - 'file.tags.contains(\"a\")'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| view.remove_filter_condition(0, cx));
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
                ..
            } => {
                assert_eq!(items.len(), 1);
                match &items[0] {
                    FilterNode::Stmt { source, .. } => {
                        assert_eq!(source, "file.tags.contains(\"a\")");
                    }
                    other => panic!("期望 Stmt，实际 {other:?}"),
                }
            }
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        }
        // 删空 → Filters(None)（删除整个字段）。
        update_view(cx, &view, |view, cx| view.remove_filter_condition(0, cx));
        assert_eq!(
            events.borrow()[1],
            BaseEvent::WriteBack {
                change: ViewChange::Filters(None),
            }
        );
        // 越界不发事件。
        update_view(cx, &view, |view, cx| view.remove_filter_condition(9, cx));
        assert_eq!(events.borrow().len(), 2);
    }

    #[gpui::test]
    fn filter_property_picker_searches_and_selects(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"x\"'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        update_view(cx, &view, |view, cx| {
            view.toggle_filter_property_picker(0, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-property-picker").is_some());
        assert!(cx.debug_bounds("base-filter-property-search").is_some());
        assert!(cx
            .debug_bounds("base-filter-property-option-file.name")
            .is_some());
        assert!(cx
            .debug_bounds("base-filter-property-option-note.price")
            .is_some());

        // 搜索过滤：标签 / 表达式都参与匹配。
        update_view(cx, &view, |view, cx| {
            view.set_filter_property_search("pri".to_owned(), cx)
        });
        cx.run_until_parked();
        assert!(cx
            .debug_bounds("base-filter-property-option-file.name")
            .is_none());
        assert!(cx
            .debug_bounds("base-filter-property-option-note.price")
            .is_some());

        // 选中 → 收起弹层并发写回。
        update_view(cx, &view, |view, cx| {
            view.set_filter_property(0, "note.price".to_owned(), cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-property-picker").is_none());
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
                ..
            } => match &items[0] {
                FilterNode::Stmt { source, .. } => {
                    assert_eq!(source, "note.price == \"x\"");
                }
                other => panic!("期望 Stmt，实际 {other:?}"),
            },
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        };
    }

    #[gpui::test]
    fn filter_operator_picker_lists_and_selects(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"x\"'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        update_view(cx, &view, |view, cx| {
            view.toggle_filter_operator_picker(0, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-operator-picker").is_some());
        for selector in [
            "base-filter-operator-option-is",
            "base-filter-operator-option-contains",
            "base-filter-operator-option-greater_or_equal",
            "base-filter-operator-option-is_empty",
            "base-filter-operator-option-is_not_empty",
        ] {
            assert!(cx.debug_bounds(selector).is_some(), "缺少 {selector}");
        }
        update_view(cx, &view, |view, cx| {
            view.set_filter_operator(0, FilterOperator::Contains, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-operator-picker").is_none());
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
                ..
            } => match &items[0] {
                FilterNode::Stmt { source, .. } => {
                    assert_eq!(source, "file.name.contains(\"x\")");
                }
                other => panic!("期望 Stmt，实际 {other:?}"),
            },
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        };
    }

    #[gpui::test]
    fn empty_operator_hides_value_field(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == null'
";
        let (view, cx) = mount(cx, source);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-property-0").is_some());
        assert!(cx.debug_bounds("base-filter-operator-0").is_some());
        assert!(
            cx.debug_bounds("base-filter-value-0").is_none(),
            "空值判定隐藏值输入"
        );
        // 切回「是」→ 值输入出现；打开值编辑框（IME 走同一路径）。
        update_view(cx, &view, |view, cx| {
            view.set_filter_operator(0, FilterOperator::Is, cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-value-0").is_some());
        update_view(cx, &view, |view, cx| view.open_filter_value_editor(0, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-value-0").is_some());
    }

    #[gpui::test]
    fn chinese_and_emoji_filter_values_escape(cx: &mut TestAppContext) {
        // 中文 / emoji / 引号 / 反斜杠值：生成 → 解析往返一致（不 panic、不破坏 YAML）。
        let condition = FilterCondition {
            property: "note.价格".to_owned(),
            operator: FilterOperator::Is,
            value: "中文 \"引号\" 😀 \\ 反斜杠".to_owned(),
        };
        let expression = condition.expression();
        assert_eq!(
            super::parse_filter_condition(&expression).as_ref(),
            Some(&condition),
            "表达式：{expression}"
        );

        // 真实写回门禁（plan + preview + 重新解析）同样通过。
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'note.status == \"中文 😀\"'
";
        let (view, cx) = mount(cx, source);
        assert_eq!(
            view_snapshot(cx, &view).filter_conditions[0].value,
            "中文 😀"
        );
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.set_filter_value(0, condition.value.clone(), cx)
        });
        assert_eq!(events.borrow().len(), 1);
        let node = cx.read(|app| view.read(app).filter_node());
        apply_filters_node(cx, &view, node);
        assert_eq!(
            view_snapshot(cx, &view).filter_conditions[0].value,
            condition.value
        );
    }

    #[gpui::test]
    fn filter_property_picker_long_list_reaches_backlinks(cx: &mut TestAppContext) {
        // 用户截图问题 1：属性列表一路排到窗口外、没有滚动条。
        // 修复后列表在有界滚动容器里：选项数量 > 10 时靠后选项仍可命中。
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"x\"'
";
        let (view, cx) = mount(cx, source);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        update_view(cx, &view, |view, cx| {
            view.toggle_filter_property_picker(0, cx)
        });
        cx.run_until_parked();
        let picker = cx
            .debug_bounds("base-filter-property-picker")
            .expect("属性弹层必须可见");
        assert!(
            picker.size.height <= px(340.0),
            "弹层必须有界（max_h + 滚动），实际高度 {:?}",
            picker.size.height
        );
        assert!(
            cx.debug_bounds("base-filter-property-list").is_some(),
            "选项列表必须包在滚动容器里"
        );
        // 目录里文件属性 15 项 + 笔记属性 2 项：靠后的 `file.backlinks` 仍必须命中。
        assert!(
            cx.debug_bounds("base-filter-property-option-file.backlinks")
                .is_some(),
            "靠后选项必须可命中（滚动容器）"
        );
        assert!(cx
            .debug_bounds("base-filter-property-option-file.name")
            .is_some());
    }

    #[gpui::test]
    fn filter_value_choices_follow_property(cx: &mut TestAppContext) {
        // 用户截图问题 2：`file.name` 只能手打。值选择器按属性给出候选。
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"x\"'
        - 'file.path == \"x\"'
        - 'file.folder == \"x\"'
        - 'file.ext == \"x\"'
        - 'file.tags == \"x\"'
        - 'file.links == \"x\"'
        - 'file.embeds == \"x\"'
        - 'file.backlinks == \"x\"'
        - 'note.status == \"x\"'
        - 'formula.budget == \"x\"'
";
        let (view, cx) = mount_document(cx, document_with_notes(source, picker_notes()));
        let expected: [(&str, &[&str]); 10] = [
            ("file.name", &["Alpha", "Beta.md", "Gamma"]),
            ("file.path", &["Gamma", "books/Alpha", "books/Beta.md"]),
            ("file.folder", &["", "books"]),
            ("file.ext", &["md"]),
            ("file.tags", &["a", "shared"]),
            ("file.links", &["Alpha", "Beta"]),
            ("file.embeds", &["封面.png"]),
            ("file.backlinks", &["Index"]),
            ("note.status", &[]),
            ("formula.budget", &[]),
        ];
        for (index, (property, values)) in expected.iter().enumerate() {
            let choices = cx.read(|app| view.read(app).filter_value_choices(index));
            assert_eq!(&choices, values, "属性 {property} 的值候选（去重排序）");
            assert_eq!(
                cx.read(|app| view.read(app).filter_conditions()[index].property.clone()),
                *property
            );
        }
        // 越界下标返回空（不 panic）。
        assert!(cx
            .read(|app| view.read(app).filter_value_choices(99))
            .is_empty());
    }

    #[gpui::test]
    fn filter_value_picker_search_and_choose_writes_back(cx: &mut TestAppContext) {
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"x\"'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        update_view(cx, &view, |view, cx| view.open_filter_value_picker(0, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-value-picker").is_some());
        assert!(cx.debug_bounds("base-filter-value-search").is_some());
        assert!(cx.debug_bounds("base-filter-value-manual").is_some());
        assert!(cx.debug_bounds("base-filter-value-option-Alpha").is_some());
        assert!(cx
            .debug_bounds("base-filter-value-option-Books.base")
            .is_some());
        assert_eq!(
            view_snapshot(cx, &view).filter_value_choices,
            vec![
                "Alpha".to_owned(),
                "Beta".to_owned(),
                "Books.base".to_owned()
            ]
        );

        // 搜索实时过滤（大小写不敏感）。
        update_view(cx, &view, |view, cx| {
            view.set_filter_value_search("be".to_owned(), cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-value-option-Alpha").is_none());
        assert!(cx.debug_bounds("base-filter-value-option-Beta").is_some());
        assert_eq!(
            view_snapshot(cx, &view).filter_value_choices,
            vec!["Beta".to_owned()]
        );

        // 点击选项 → 写回 + 收起选择器。
        let bounds = cx
            .debug_bounds("base-filter-value-option-Beta")
            .expect("Beta 选项必须可见");
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-value-picker").is_none());
        assert_eq!(view_snapshot(cx, &view).filter_conditions[0].value, "Beta");
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
                ..
            } => match &items[0] {
                FilterNode::Stmt { source, .. } => {
                    assert_eq!(source, "file.name == \"Beta\"");
                }
                other => panic!("期望 Stmt，实际 {other:?}"),
            },
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        };
    }

    #[gpui::test]
    fn filter_value_manual_entry_still_works_with_choices(cx: &mut TestAppContext) {
        // 有候选的属性仍保留「手动输入…」：点击后收起选择器、展开 RenameInput。
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"x\"'
";
        let (view, cx) = mount(cx, source);
        let (events, _subscription) = subscribe(cx, &view);
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        update_view(cx, &view, |view, cx| view.open_filter_value_picker(0, cx));
        cx.run_until_parked();
        let bounds = cx
            .debug_bounds("base-filter-value-manual")
            .expect("手动输入入口必须可见");
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-value-picker").is_none());
        assert!(
            cx.debug_bounds("base-filter-value-0").is_some(),
            "手动输入框必须展开"
        );
        // Enter 提交语义（Cell 模式允许空串）。
        update_view(cx, &view, |view, cx| {
            view.set_filter_value(0, "手写值".to_owned(), cx)
        });
        assert_eq!(events.borrow().len(), 1);
        assert_eq!(
            view_snapshot(cx, &view).filter_conditions[0].value,
            "手写值"
        );
    }

    #[gpui::test]
    fn note_filter_candidates_and_typed_value_normalization(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, TABLE);
        update_view(cx, &view, |view, cx| view.add_filter_condition(cx));
        update_view(cx, &view, |view, cx| {
            view.set_filter_property(0, "note.status".to_owned(), cx)
        });
        assert_eq!(
            cx.read(|app| view.read(app).filter_value_choices(0)),
            vec!["Done".to_owned(), "Todo".to_owned()],
            "note.* 也应有全库候选"
        );

        update_view(cx, &view, |view, cx| {
            view.set_filter_property(0, "note.price".to_owned(), cx)
        });
        update_view(cx, &view, |view, cx| {
            view.set_filter_value(0, "12.50".to_owned(), cx)
        });
        let snapshot = view_snapshot(cx, &view);
        assert_eq!(snapshot.filter_conditions[0].value, "12.5", "数字归一化");
    }

    #[gpui::test]
    fn chinese_and_emoji_value_choices_do_not_panic(cx: &mut TestAppContext) {
        let notes = NotesView::from_raw(vec![
            raw_with_links(
                "n1",
                "中文😀",
                "笔记/中文😀",
                &["标签😀"],
                &["目标📚"],
                &[],
                &[],
            ),
            raw_with_links("n2", "普通", "笔记/普通", &[], &[], &[], &[]),
        ]);
        let source = "\
views:
  - type: table
    filters:
      and:
        - 'file.name == \"x\"'
        - 'file.tags == \"x\"'
        - 'file.links == \"x\"'
";
        let (view, cx) = mount_document(cx, document_with_notes(source, notes));
        let (events, _subscription) = subscribe(cx, &view);
        assert_eq!(
            cx.read(|app| view.read(app).filter_value_choices(1)),
            vec!["标签😀".to_owned()]
        );
        assert_eq!(
            cx.read(|app| view.read(app).filter_value_choices(2)),
            vec!["目标📚".to_owned()]
        );
        update_view(cx, &view, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx)
        });
        update_view(cx, &view, |view, cx| view.open_filter_value_picker(0, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-value-option-中文😀").is_some());
        update_view(cx, &view, |view, cx| {
            view.set_filter_value_search("😀".to_owned(), cx)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("base-filter-value-option-普通").is_none());
        update_view(cx, &view, |view, cx| {
            view.choose_filter_value(0, "中文😀".to_owned(), cx)
        });
        assert_eq!(
            view_snapshot(cx, &view).filter_conditions[0].value,
            "中文😀"
        );
        match &events.borrow()[0] {
            BaseEvent::WriteBack {
                change: ViewChange::Filters(Some(FilterNode::And { items, .. })),
                ..
            } => match &items[0] {
                FilterNode::Stmt { source, .. } => {
                    assert_eq!(source, "file.name == \"中文😀\"");
                }
                other => panic!("期望 Stmt，实际 {other:?}"),
            },
            other => panic!("期望 WriteBack(Filters)，实际 {other:?}"),
        };
    }
}
