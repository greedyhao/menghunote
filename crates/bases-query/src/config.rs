//! `.base` YAML 配置模型与 span 定位（ADR 0027 §3.9 / §6.3-B）。
//!
//! 职责边界：
//! - **只读解析**：把 `.base` 正文解析成 [`BaseConfig`]（filters / formulas / properties / views），
//!   供 M3 的 filters 求值、table 查询与视图降级使用；
//! - **span 定位**：为每个视图字段记录**半开字节区间**，供 §6.3-B 的「目标字段最小文本区间替换」
//!   写回使用（只改 `views[i].sort` / `views[i].filters`，其余字节逐字节保留）；
//! - **不写文件**：写回计划（文本编辑）在 `writeback` 模块，本模块不碰 storage / 文件系统。
//!
//! 解析器选型：`marked-yaml 0.8`（span 保留型 YAML，纯 Rust，rust-analyzer 同款用途）。
//! 替代方案与代价见 `crates/bases-query/Cargo.toml` 注释；已知限制：
//! **不支持 YAML 锚点/别名**（marked-yaml 直接拒绝），这类 `.base` 走「源码视图 + 错误提示」，
//! 不丢内容；重复键由解析器拒绝（错误态，不静默取最后一个）。
//!
//! 未知字段/未知视图 type **保留配置、不崩**（§3.9）：未知 type 映射为 [`ViewType::Unknown`]，
//! 未知键忽略但原文不动（写回只替换目标字段，不会重写整段 YAML）。

use std::collections::BTreeMap;

use marked_yaml::types::{MarkedMappingNode, MarkedScalarNode};
use marked_yaml::Node;
use thiserror::Error;

/// YAML 嵌套深度上限（资源预算，ADR §3.8）。
pub const MAX_YAML_DEPTH: usize = 64;
/// 单个列表（views / order / groupOrder / filters 列表）最大元素数。
pub const MAX_CONFIG_LIST_LEN: usize = 1_000;
/// 单个配置字符串（公式 / 摘要 / filter 语句）最大字节数。
pub const MAX_CONFIG_STRING_BYTES: usize = 64 * 1024;

/// 半开字节区间（相对 `.base` 正文）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ByteSpan {
    /// 起始字节（含）。
    pub start: usize,
    /// 结束字节（不含）。
    pub end: usize,
}

impl ByteSpan {
    /// 构造区间。
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// 区间长度（字节）。
    #[must_use]
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// 是否为空区间。
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start >= self.end
    }

    /// 从源码切出区间文本（越界/非 char 边界返回 `None`）。
    #[must_use]
    pub fn slice(self, source: &str) -> Option<&str> {
        source.get(self.start..self.end)
    }
}

/// 视图类型（官方 5 种 + 未知 type 保留原文）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewType {
    /// table（官方 1.9）。
    Table,
    /// cards（官方 1.9）。
    Cards,
    /// list（官方 1.10）。
    List,
    /// kanban（官方 1.14，核心视图；v1 用 table 等价渲染）。
    Kanban,
    /// map（官方 1.10，需 Maps 插件；v1 不做，空态不崩）。
    Map,
    /// 未知 / 插件自定义 type（保留原文、不崩）。
    Unknown(String),
}

impl ViewType {
    /// 官方 type 名（未知类型返回原文）。
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Table => "table",
            Self::Cards => "cards",
            Self::List => "list",
            Self::Kanban => "kanban",
            Self::Map => "map",
            Self::Unknown(raw) => raw,
        }
    }

    /// v1 是否实现该视图（map 与未知 type 只保留配置 + 空态）。
    #[must_use]
    pub const fn is_implemented(&self) -> bool {
        matches!(self, Self::Table | Self::Cards | Self::List | Self::Kanban)
    }
}

impl std::fmt::Display for ViewType {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// 排序方向（官方 `ASC` / `DESC`；缺省 `ASC`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortDirection {
    /// 升序。
    #[default]
    Asc,
    /// 降序。
    Desc,
}

impl SortDirection {
    /// 官方文本（写回用）。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Asc => "ASC",
            Self::Desc => "DESC",
        }
    }
}

/// 一条排序项（`sort:` 列表元素）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortSpec {
    /// 属性表达式（`file.name` / `note.price` / `formula.ppu`）。
    pub property: String,
    /// 方向。
    pub direction: SortDirection,
}

/// `groupBy` 配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupBy {
    /// 分组属性表达式。
    pub property: String,
    /// 分组方向（官方 `direction`，缺省 ASC）。
    pub direction: SortDirection,
}

/// 视图字段的字节区间（写回定位；`None` 表示该字段不存在）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewFieldSpans {
    /// `sort` 值区间。
    pub sort: Option<ByteSpan>,
    /// `filters` 值区间。
    pub filters: Option<ByteSpan>,
    /// `order` 值区间。
    pub order: Option<ByteSpan>,
    /// `groupBy` 值区间。
    pub group_by: Option<ByteSpan>,
    /// `groupOrder` 值区间。
    pub group_order: Option<ByteSpan>,
    /// `summaries` 值区间。
    pub summaries: Option<ByteSpan>,
    /// `limit` 值区间。
    pub limit: Option<ByteSpan>,
    /// `sort` 整段区间（key 起点 → 值终点；删除/整体替换用）。
    pub sort_full: Option<ByteSpan>,
    /// `filters` 整段区间（删除用）。
    pub filters_full: Option<ByteSpan>,
    /// `order` 整段区间（整体替换用）。
    pub order_full: Option<ByteSpan>,
}

/// 单个视图配置。
#[derive(Debug, Clone, PartialEq)]
pub struct BaseView {
    /// 视图类型。
    pub view_type: ViewType,
    /// 视图名。
    pub name: Option<String>,
    /// 行数上限。
    pub limit: Option<usize>,
    /// 分组配置。
    pub group_by: Option<GroupBy>,
    /// 分组顺序（只显示列出的组，按此顺序）。
    pub group_order: Vec<String>,
    /// 列顺序（属性表达式）。
    pub order: Vec<String>,
    /// 排序项。
    pub sort: Vec<SortSpec>,
    /// 汇总公式（属性 → 汇总表达式 / 内置名）。
    pub summaries: BTreeMap<String, String>,
    /// 视图级 filters。
    pub filters: Option<FilterNode>,
    /// 视图 mapping 内容区间（追加缺失字段用）。
    pub span: ByteSpan,
    /// 视图 mapping 的缩进（0 基空格数，追加字段用）。
    pub indent: usize,
    /// 各字段值区间。
    pub field_spans: ViewFieldSpans,
}

/// filter 语法树（保留源码与 span，便于警告定位）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterNode {
    /// 单条 filter 语句（字符串）。
    Stmt {
        /// 源码原文。
        source: String,
        /// 源码区间。
        span: ByteSpan,
    },
    /// `and`：全部为真。
    And {
        /// 子条件。
        items: Vec<FilterNode>,
        /// 该 filter object 的区间。
        span: ByteSpan,
    },
    /// `or`：任一为真。
    Or {
        /// 子条件。
        items: Vec<FilterNode>,
        /// 该 filter object 的区间。
        span: ByteSpan,
    },
    /// `not`：全部为假（None of the following are true）。
    Not {
        /// 子条件。
        items: Vec<FilterNode>,
        /// 该 filter object 的区间。
        span: ByteSpan,
    },
}

impl FilterNode {
    /// 该节点的源码区间。
    #[must_use]
    pub const fn span(&self) -> ByteSpan {
        match self {
            Self::Stmt { span, .. }
            | Self::And { span, .. }
            | Self::Or { span, .. }
            | Self::Not { span, .. } => *span,
        }
    }

    /// 节点种类（警告/日志用）。
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Stmt { .. } => "statement",
            Self::And { .. } => "and",
            Self::Or { .. } => "or",
            Self::Not { .. } => "not",
        }
    }
}

/// `properties` 段中的单个属性配置（v1 只读 `displayName`）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PropertyConfig {
    /// 展示名。
    pub display_name: Option<String>,
}

/// `.base` 配置。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BaseConfig {
    /// 全局 filters。
    pub filters: Option<FilterNode>,
    /// 公式（名称 → 表达式源码）。
    pub formulas: BTreeMap<String, String>,
    /// 属性配置（名称 → displayName 等）。
    pub properties: BTreeMap<String, PropertyConfig>,
    /// 视图列表（官方 `views`）。
    pub views: Vec<BaseView>,
    /// 全局 filters 值区间（警告/写回定位）。
    pub filters_span: Option<ByteSpan>,
    /// 顶层 mapping 内容区间（追加缺失顶层字段用）。
    pub span: ByteSpan,
    /// 顶层 mapping 缩进（0 基）。
    pub indent: usize,
}

/// 配置警告（不阻断渲染，UI 需展示）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigWarning {
    /// 冻结编号（U-07 / U-08 等）。
    pub code: &'static str,
    /// 可读说明。
    pub message: String,
    /// 源码区间。
    pub span: ByteSpan,
}

/// 配置解析结果：配置 + 警告。
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedBaseConfig {
    /// 解析出的配置。
    pub config: BaseConfig,
    /// 宽松处理产生的警告（如 `and`/`or`/`not` 并存）。
    pub warnings: Vec<ConfigWarning>,
}

/// 配置错误（带源码区间，UI 进源码视图 + 错误提示）。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct ConfigError {
    /// 错误说明。
    pub message: String,
    /// 源码区间（YAML 语法错误可能没有）。
    pub span: Option<ByteSpan>,
    /// 冻结编号（U-07 等；非冻结错误为 `None`）。
    pub code: Option<&'static str>,
}

impl ConfigError {
    fn new(message: impl Into<String>, span: Option<ByteSpan>) -> Self {
        Self {
            message: message.into(),
            span,
            code: None,
        }
    }

    fn unverified(code: &'static str, message: impl Into<String>, span: ByteSpan) -> Self {
        Self {
            message: message.into(),
            span: Some(span),
            code: Some(code),
        }
    }
}

/// 解析 `.base` 正文。
///
/// # Errors
/// YAML 语法错误、顶层不是 mapping、字段类型不符、`U-07` 顶层裸列表 filters、
/// `U-08` 的 `not` 非常规形态、超出资源上限时返回 [`ConfigError`]。
pub fn parse_base_config(source: &str) -> Result<ParsedBaseConfig, ConfigError> {
    let map = SourceMap::new(source);
    let root = marked_yaml::parse_yaml(0, source)
        .map_err(|error| ConfigError::new(format!("YAML 解析失败：{error}"), None))?;
    let mut warnings = Vec::new();

    // 空文件等价于空配置（Obsidian 允许空 .base）。
    let Some(root_map) = root.as_mapping() else {
        if root
            .as_scalar()
            .is_some_and(|scalar| scalar.as_str().trim().is_empty())
        {
            return Ok(ParsedBaseConfig {
                config: BaseConfig::default(),
                warnings,
            });
        }
        return Err(ConfigError::new(
            "`.base` 顶层必须是 mapping",
            map.node_span(&root),
        ));
    };

    let entries = collect_entries(root_map);
    let root_span = map.content_span(root_map, &entries);
    let mut config = BaseConfig {
        span: root_span,
        indent: map.indent_of(&entries),
        ..BaseConfig::default()
    };

    for (index, (key, value)) in entries.iter().enumerate() {
        let next_start = entries.get(index + 1).map(|(key, _)| map.key_start(key));
        let value_span = map.value_span(value, next_start, root_span.end);
        match key.as_str() {
            "filters" => {
                config.filters = Some(parse_filter_node(
                    &map,
                    value,
                    value_span,
                    0,
                    &mut warnings,
                )?);
                config.filters_span = Some(value_span);
            }
            "formulas" => {
                config.formulas = parse_formulas(&map, value, value_span)?;
            }
            "properties" => {
                config.properties = parse_properties(&map, value, value_span)?;
            }
            "views" => {
                config.views = parse_views(&map, value, value_span, &mut warnings)?;
            }
            // 未知顶层键：保留原文、忽略语义（写回不重写整段 YAML）。
            _ => {}
        }
    }

    Ok(ParsedBaseConfig { config, warnings })
}

// ==================== 内部：源码坐标 ====================

/// 源码字符偏移 → 字节偏移（marked-yaml 的 `Marker::character` 是 0 基字符偏移）。
struct SourceMap<'a> {
    source: &'a str,
    /// 第 i 个字符的字节偏移；末尾追加 `source.len()`。
    byte_offsets: Vec<usize>,
}

impl<'a> SourceMap<'a> {
    fn new(source: &'a str) -> Self {
        let mut byte_offsets: Vec<usize> = source.char_indices().map(|(index, _)| index).collect();
        byte_offsets.push(source.len());
        Self {
            source,
            byte_offsets,
        }
    }

    fn byte(&self, char_index: usize) -> usize {
        self.byte_offsets
            .get(char_index)
            .copied()
            .unwrap_or(self.source.len())
    }

    fn node_span(&self, node: &Node) -> Option<ByteSpan> {
        let start = node.span().start()?;
        let end = node.span().end()?;
        Some(ByteSpan::new(
            self.byte(start.character()),
            self.byte(end.character()),
        ))
    }

    /// 节点**值**的起始字节：mapping 的 start marker 指向首个 key 的冒号，
    /// 因此 mapping 取首个 key 的起点；其余节点取自身起点。
    fn value_start(&self, node: &Node) -> Option<usize> {
        match node {
            Node::Mapping(map) => map.iter().next().and_then(|(key, _)| {
                key.span()
                    .start()
                    .map(|marker| self.byte(marker.character()))
            }),
            _ => node
                .span()
                .start()
                .map(|marker| self.byte(marker.character())),
        }
    }

    fn key_start(&self, key: &MarkedScalarNode) -> usize {
        key.span()
            .start()
            .map_or(0, |marker| self.byte(marker.character()))
    }

    /// 值区间：起点用 [`Self::value_start`]；终点优先用 end marker，否则用下一个 key 起点
    /// / 父 mapping 终点，并去掉尾部空白（缩进/换行属于下一个字段）。
    fn value_span(&self, node: &Node, next_start: Option<usize>, parent_end: usize) -> ByteSpan {
        let start = self.value_start(node).unwrap_or(parent_end);
        let mut raw_end = node.span().end().map_or_else(
            || next_start.unwrap_or(parent_end),
            |marker| self.byte(marker.character()),
        );
        // `marked-yaml` 对**空** flow 集合（`[]` / `{}`）的 end marker 指向闭括号本身
        // （半开区间会漏掉闭括号），非空集合才指向闭括号之后。写回替换整个字段时漏掉
        // 闭括号会残留 `]` / `}`，写回后重新解析报 `direction: ASC]`。
        let closing = match node {
            Node::Sequence(_) => self.source.as_bytes().get(raw_end).copied() == Some(b']'),
            Node::Mapping(_) => self.source.as_bytes().get(raw_end).copied() == Some(b'}'),
            Node::Scalar(_) => false,
        };
        if closing {
            raw_end += 1;
        }
        let end = self.trim_end(start, raw_end.max(start));
        ByteSpan::new(start, end)
    }

    /// mapping 内容区间：首个 key 起点 → 最后一个值的终点（去尾空白）。
    fn content_span(
        &self,
        map: &MarkedMappingNode,
        entries: &[(&MarkedScalarNode, &Node)],
    ) -> ByteSpan {
        let Some((first_key, _)) = entries.first() else {
            return ByteSpan::new(0, 0);
        };
        let start = self.key_start(first_key);
        let parent_end = map
            .span()
            .end()
            .map_or(self.source.len(), |marker| self.byte(marker.character()));
        let end = entries
            .last()
            .map(|(_, value)| self.value_span(value, None, parent_end).end)
            .unwrap_or(start);
        ByteSpan::new(start, end)
    }

    /// 缩进（0 基列号）：取 mapping 首个 key 所在行的行首到 key 起点的**全部前缀字符数**
    /// （列表项前缀 `  - ` 也计入，追加字段时与首个 key 对齐）。
    fn indent_of(&self, entries: &[(&MarkedScalarNode, &Node)]) -> usize {
        let Some((first_key, _)) = entries.first() else {
            return 0;
        };
        let start = self.key_start(first_key);
        let line_start = self.source[..start]
            .rfind('\n')
            .map_or(0, |index| index + 1);
        self.source[line_start..start].chars().count()
    }

    fn trim_end(&self, start: usize, end: usize) -> usize {
        let mut trimmed = end.min(self.source.len());
        while trimmed > start {
            let Some(ch) = self.source[..trimmed].chars().next_back() else {
                break;
            };
            if ch.is_whitespace() {
                trimmed -= ch.len_utf8();
            } else {
                break;
            }
        }
        trimmed
    }
}

fn collect_entries(map: &MarkedMappingNode) -> Vec<(&MarkedScalarNode, &Node)> {
    map.iter().collect()
}

// ==================== 内部：字段解析 ====================

fn scalar_text<'a>(
    map: &SourceMap<'_>,
    node: &'a Node,
    field: &str,
) -> Result<&'a str, ConfigError> {
    match node {
        Node::Scalar(scalar) => {
            let text = scalar.as_str();
            if text.len() > MAX_CONFIG_STRING_BYTES {
                return Err(ConfigError::new(
                    format!("{field} 超过 {MAX_CONFIG_STRING_BYTES} 字节上限"),
                    map.node_span(node),
                ));
            }
            Ok(text)
        }
        _ => Err(ConfigError::new(
            format!("{field} 必须是字符串"),
            map.node_span(node),
        )),
    }
}

fn parse_direction(
    map: &SourceMap<'_>,
    node: Option<&Node>,
    field: &str,
) -> Result<SortDirection, ConfigError> {
    let Some(node) = node else {
        return Ok(SortDirection::default());
    };
    let text = scalar_text(map, node, field)?;
    match text.to_ascii_uppercase().as_str() {
        "ASC" => Ok(SortDirection::Asc),
        "DESC" => Ok(SortDirection::Desc),
        other => Err(ConfigError::new(
            format!("{field} 方向必须是 ASC | DESC，实际 {other:?}"),
            map.node_span(node),
        )),
    }
}

fn parse_formulas(
    map: &SourceMap<'_>,
    node: &Node,
    span: ByteSpan,
) -> Result<BTreeMap<String, String>, ConfigError> {
    let Some(mapping) = node.as_mapping() else {
        return Err(ConfigError::new("formulas 必须是 mapping", Some(span)));
    };
    let mut formulas = BTreeMap::new();
    for (key, value) in mapping.iter() {
        let name = key.as_str().to_owned();
        let source = scalar_text(map, value, &format!("formulas.{name}"))?.to_owned();
        formulas.insert(name, source);
    }
    Ok(formulas)
}

fn parse_properties(
    map: &SourceMap<'_>,
    node: &Node,
    span: ByteSpan,
) -> Result<BTreeMap<String, PropertyConfig>, ConfigError> {
    let Some(mapping) = node.as_mapping() else {
        return Err(ConfigError::new("properties 必须是 mapping", Some(span)));
    };
    let mut properties = BTreeMap::new();
    for (key, value) in mapping.iter() {
        let name = key.as_str().to_owned();
        let mut property = PropertyConfig::default();
        if let Some(config) = value.as_mapping() {
            if let Some(display_name) = config.get_node("displayName") {
                property.display_name = Some(
                    scalar_text(map, display_name, &format!("properties.{name}.displayName"))?
                        .to_owned(),
                );
            }
        }
        properties.insert(name, property);
    }
    Ok(properties)
}

fn parse_views(
    map: &SourceMap<'_>,
    node: &Node,
    span: ByteSpan,
    warnings: &mut Vec<ConfigWarning>,
) -> Result<Vec<BaseView>, ConfigError> {
    let Some(sequence) = node.as_sequence() else {
        return Err(ConfigError::new("views 必须是列表", Some(span)));
    };
    if sequence.len() > MAX_CONFIG_LIST_LEN {
        return Err(ConfigError::new(
            format!("views 超过 {MAX_CONFIG_LIST_LEN} 项上限"),
            Some(span),
        ));
    }
    let mut views = Vec::with_capacity(sequence.len());
    for item in sequence.iter() {
        views.push(parse_view(map, item, warnings)?);
    }
    Ok(views)
}

fn parse_view(
    map: &SourceMap<'_>,
    node: &Node,
    warnings: &mut Vec<ConfigWarning>,
) -> Result<BaseView, ConfigError> {
    let Some(view_map) = node.as_mapping() else {
        return Err(ConfigError::new(
            "views 的元素必须是 mapping",
            map.node_span(node),
        ));
    };
    let entries = collect_entries(view_map);
    let view_span = map.content_span(view_map, &entries);
    let indent = map.indent_of(&entries);
    let mut view = BaseView {
        view_type: ViewType::Unknown(String::new()),
        name: None,
        limit: None,
        group_by: None,
        group_order: Vec::new(),
        order: Vec::new(),
        sort: Vec::new(),
        summaries: BTreeMap::new(),
        filters: None,
        span: view_span,
        indent,
        field_spans: ViewFieldSpans::default(),
    };
    let mut has_type = false;

    for (index, (key, value)) in entries.iter().enumerate() {
        let next_start = entries.get(index + 1).map(|(key, _)| map.key_start(key));
        let value_span = map.value_span(value, next_start, view_span.end);
        match key.as_str() {
            "type" => {
                let raw = scalar_text(map, value, "views[].type")?;
                view.view_type = match raw {
                    "table" => ViewType::Table,
                    "cards" => ViewType::Cards,
                    "list" => ViewType::List,
                    "kanban" => ViewType::Kanban,
                    "map" => ViewType::Map,
                    other => ViewType::Unknown(other.to_owned()),
                };
                has_type = true;
            }
            "name" => {
                view.name = Some(scalar_text(map, value, "views[].name")?.to_owned());
            }
            "limit" => {
                let raw = scalar_text(map, value, "views[].limit")?;
                let limit: usize = raw.parse().map_err(|_| {
                    ConfigError::new(
                        format!("views[].limit 必须是非负整数，实际 {raw:?}"),
                        Some(value_span),
                    )
                })?;
                view.limit = Some(limit);
                view.field_spans.limit = Some(value_span);
            }
            "groupBy" => {
                view.group_by = Some(parse_group_by(map, value, value_span)?);
                view.field_spans.group_by = Some(value_span);
            }
            "groupOrder" => {
                view.group_order = parse_string_list(map, value, "views[].groupOrder")?;
                view.field_spans.group_order = Some(value_span);
            }
            "order" => {
                view.order = parse_string_list(map, value, "views[].order")?;
                view.field_spans.order = Some(value_span);
                view.field_spans.order_full =
                    Some(ByteSpan::new(map.key_start(key), value_span.end));
            }
            "sort" => {
                view.sort = parse_sort_list(map, value, value_span)?;
                view.field_spans.sort = Some(value_span);
                view.field_spans.sort_full =
                    Some(ByteSpan::new(map.key_start(key), value_span.end));
            }
            "summaries" => {
                view.summaries = parse_summaries(map, value, value_span)?;
                view.field_spans.summaries = Some(value_span);
            }
            "filters" => {
                view.filters = Some(parse_filter_node(map, value, value_span, 0, warnings)?);
                view.field_spans.filters = Some(value_span);
                view.field_spans.filters_full =
                    Some(ByteSpan::new(map.key_start(key), value_span.end));
            }
            // 未知视图键（插件自定义）：保留原文、忽略语义。
            _ => {}
        }
    }

    if !has_type {
        return Err(ConfigError::new("views[] 缺少 type", Some(view_span)));
    }
    Ok(view)
}

fn parse_group_by(
    map: &SourceMap<'_>,
    node: &Node,
    span: ByteSpan,
) -> Result<GroupBy, ConfigError> {
    let Some(mapping) = node.as_mapping() else {
        return Err(ConfigError::new("groupBy 必须是 mapping", Some(span)));
    };
    let Some(property) = mapping.get_node("property") else {
        return Err(ConfigError::new("groupBy 缺少 property", Some(span)));
    };
    Ok(GroupBy {
        property: scalar_text(map, property, "groupBy.property")?.to_owned(),
        direction: parse_direction(map, mapping.get_node("direction"), "groupBy.direction")?,
    })
}

fn parse_string_list(
    map: &SourceMap<'_>,
    node: &Node,
    field: &str,
) -> Result<Vec<String>, ConfigError> {
    let Some(sequence) = node.as_sequence() else {
        return Err(ConfigError::new(
            format!("{field} 必须是字符串列表"),
            map.node_span(node),
        ));
    };
    if sequence.len() > MAX_CONFIG_LIST_LEN {
        return Err(ConfigError::new(
            format!("{field} 超过 {MAX_CONFIG_LIST_LEN} 项上限"),
            map.node_span(node),
        ));
    }
    sequence
        .iter()
        .map(|item| scalar_text(map, item, field).map(str::to_owned))
        .collect()
}

fn parse_sort_list(
    map: &SourceMap<'_>,
    node: &Node,
    span: ByteSpan,
) -> Result<Vec<SortSpec>, ConfigError> {
    let Some(sequence) = node.as_sequence() else {
        return Err(ConfigError::new(
            "sort 必须是 { property, direction } 列表",
            Some(span),
        ));
    };
    if sequence.len() > MAX_CONFIG_LIST_LEN {
        return Err(ConfigError::new(
            format!("sort 超过 {MAX_CONFIG_LIST_LEN} 项上限"),
            Some(span),
        ));
    }
    let mut sort = Vec::with_capacity(sequence.len());
    for item in sequence.iter() {
        let Some(mapping) = item.as_mapping() else {
            return Err(ConfigError::new(
                "sort 的元素必须是 mapping",
                map.node_span(item),
            ));
        };
        let Some(property) = mapping.get_node("property") else {
            return Err(ConfigError::new(
                "sort 元素缺少 property",
                map.node_span(item),
            ));
        };
        sort.push(SortSpec {
            property: scalar_text(map, property, "sort.property")?.to_owned(),
            direction: parse_direction(map, mapping.get_node("direction"), "sort.direction")?,
        });
    }
    Ok(sort)
}

fn parse_summaries(
    map: &SourceMap<'_>,
    node: &Node,
    span: ByteSpan,
) -> Result<BTreeMap<String, String>, ConfigError> {
    let Some(mapping) = node.as_mapping() else {
        return Err(ConfigError::new("summaries 必须是 mapping", Some(span)));
    };
    let mut summaries = BTreeMap::new();
    for (key, value) in mapping.iter() {
        let name = key.as_str().to_owned();
        summaries.insert(
            name.clone(),
            scalar_text(map, value, &format!("summaries.{name}"))?.to_owned(),
        );
    }
    Ok(summaries)
}

/// 解析 filter 值（`filters:` 的值 / `and`/`or`/`not` 列表元素）。
fn parse_filter_node(
    map: &SourceMap<'_>,
    node: &Node,
    span: ByteSpan,
    depth: usize,
    warnings: &mut Vec<ConfigWarning>,
) -> Result<FilterNode, ConfigError> {
    if depth > MAX_YAML_DEPTH {
        return Err(ConfigError::new(
            format!("filters 嵌套超过 {MAX_YAML_DEPTH} 层上限"),
            Some(span),
        ));
    }
    match node {
        Node::Scalar(scalar) => {
            let source = scalar.as_str();
            if source.len() > MAX_CONFIG_STRING_BYTES {
                return Err(ConfigError::new(
                    format!("filter 语句超过 {MAX_CONFIG_STRING_BYTES} 字节上限"),
                    Some(span),
                ));
            }
            Ok(FilterNode::Stmt {
                source: source.to_owned(),
                span,
            })
        }
        // 顶层 / 元素位置的裸列表：官方未载明（U-07），不静默按 and。
        Node::Sequence(_) => Err(ConfigError::unverified(
            "U-07",
            "顶层裸列表 filters 官方未载明，按错误态处理（不静默按 and）",
            span,
        )),
        Node::Mapping(mapping) => {
            let entries = collect_entries(mapping);
            let mut and = None;
            let mut or = None;
            let mut not = None;
            for (key, value) in entries {
                let value_span = map.value_span(value, None, span.end);
                match key.as_str() {
                    "and" => {
                        and = Some(parse_filter_list(
                            map,
                            value,
                            value_span,
                            depth + 1,
                            warnings,
                        )?);
                    }
                    "or" => {
                        or = Some(parse_filter_list(
                            map,
                            value,
                            value_span,
                            depth + 1,
                            warnings,
                        )?);
                    }
                    "not" => {
                        not = Some(parse_filter_list(
                            map,
                            value,
                            value_span,
                            depth + 1,
                            warnings,
                        )?);
                    }
                    other => {
                        return Err(ConfigError::new(
                            format!("未知 filter 键：{other}（只允许 and / or / not）"),
                            Some(value_span),
                        ));
                    }
                }
            }
            let present: Vec<&str> = [
                and.as_ref().map(|_| "and"),
                or.as_ref().map(|_| "or"),
                not.as_ref().map(|_| "not"),
            ]
            .into_iter()
            .flatten()
            .collect();
            if present.is_empty() {
                return Err(ConfigError::new(
                    "filter object 必须包含 and / or / not 之一",
                    Some(span),
                ));
            }
            if present.len() > 1 {
                // §6.3-C：宽松，按 and → or → not 顺序取第一个，其余忽略 + 警告。
                warnings.push(ConfigWarning {
                    code: "U-08",
                    message: format!(
                        "filters 同时包含 {}，按 and → or → not 顺序取第一个（其余忽略）",
                        present.join(" / ")
                    ),
                    span,
                });
            }
            if let Some(items) = and {
                return Ok(FilterNode::And { items, span });
            }
            if let Some(items) = or {
                return Ok(FilterNode::Or { items, span });
            }
            Ok(FilterNode::Not {
                items: not.unwrap_or_default(),
                span,
            })
        }
    }
}

fn parse_filter_list(
    map: &SourceMap<'_>,
    node: &Node,
    span: ByteSpan,
    depth: usize,
    warnings: &mut Vec<ConfigWarning>,
) -> Result<Vec<FilterNode>, ConfigError> {
    let Some(sequence) = node.as_sequence() else {
        // U-08：`not` 非常规形态等仍冻结。
        return Err(ConfigError::unverified(
            "U-08",
            "filter 的 and/or/not 值必须是列表（非常规形态未载明，按错误态处理）",
            span,
        ));
    };
    if sequence.len() > MAX_CONFIG_LIST_LEN {
        return Err(ConfigError::new(
            format!("filter 列表超过 {MAX_CONFIG_LIST_LEN} 项上限"),
            Some(span),
        ));
    }
    let entries: Vec<&Node> = sequence.iter().collect();
    let mut items = Vec::with_capacity(entries.len());
    for (index, item) in entries.iter().enumerate() {
        let next_start = entries
            .get(index + 1)
            .and_then(|next| next.span().start())
            .map(|marker| map.byte(marker.character()));
        let item_span = map.value_span(item, next_start, span.end);
        items.push(parse_filter_node(map, item, item_span, depth, warnings)?);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::{
        parse_base_config, FilterNode, SortDirection, ViewType, MAX_CONFIG_LIST_LEN, MAX_YAML_DEPTH,
    };

    fn fixture(name: &str) -> String {
        let path = format!("{}/../../spec/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("读取 {path} 失败：{error}"))
    }

    #[test]
    fn parses_table_fixture() {
        let source = fixture("views/table.base.yaml");
        let parsed = parse_base_config(&source).expect("table fixture 应可解析");
        assert!(parsed.warnings.is_empty());
        let view = &parsed.config.views[0];
        assert_eq!(view.view_type, ViewType::Table);
        assert_eq!(view.name.as_deref(), Some("Books"));
        assert_eq!(view.limit, Some(10));
        let group_by = view.group_by.as_ref().expect("groupBy");
        assert_eq!(group_by.property, "note.status");
        assert_eq!(group_by.direction, SortDirection::Asc);
        assert_eq!(
            view.order,
            vec![
                "file.name".to_owned(),
                "file.ext".to_owned(),
                "note.price".to_owned(),
                "formula.ppu".to_owned()
            ]
        );
        assert_eq!(
            view.summaries.get("formula.ppu").map(String::as_str),
            Some("Average")
        );
        assert_eq!(view.indent, 4, "fixture 的视图键列号为 4（\"  - \" 前缀）");
        // span 必须能切出原文
        let sort_span = view.field_spans.order.expect("order span");
        assert!(sort_span.slice(&source).is_some());
    }

    #[test]
    fn parses_all_view_fixtures() {
        for name in [
            "views/table.base.yaml",
            "views/cards.base.yaml",
            "views/list.base.yaml",
            "views/kanban.base.yaml",
            "views/map.base.yaml",
            "views/unknown.base.yaml",
        ] {
            let source = fixture(name);
            let parsed = parse_base_config(&source).unwrap_or_else(|error| {
                panic!("{name} 应可解析：{error}（span={:?}）", error.span)
            });
            assert_eq!(parsed.config.views.len(), 1, "{name}");
        }
        // 未知 type 保留原文
        let unknown = parse_base_config(&fixture("views/unknown.base.yaml")).expect("unknown");
        assert_eq!(
            unknown.config.views[0].view_type,
            ViewType::Unknown("gantt".to_owned())
        );
        assert!(!unknown.config.views[0].view_type.is_implemented());
    }

    #[test]
    fn parses_filter_fixtures() {
        let single = parse_base_config(&fixture("filters/single-string.yaml")).expect("single");
        assert!(matches!(
            single.config.filters,
            Some(FilterNode::Stmt { .. })
        ));

        let and = parse_base_config(&fixture("filters/and.yaml")).expect("and");
        assert!(matches!(and.config.filters, Some(FilterNode::And { .. })));

        let or = parse_base_config(&fixture("filters/or.yaml")).expect("or");
        assert!(matches!(or.config.filters, Some(FilterNode::Or { .. })));

        let not = parse_base_config(&fixture("filters/not.yaml")).expect("not");
        assert!(matches!(not.config.filters, Some(FilterNode::Not { .. })));

        // 全局 + view filters 都要解析出来
        let combined =
            parse_base_config(&fixture("filters/global-plus-view.yaml")).expect("combined");
        assert!(combined.config.filters.is_some());
        assert!(combined.config.views[0].filters.is_some());
    }

    #[test]
    fn bare_list_filters_is_u07_error() {
        let error = parse_base_config(&fixture("filters/bare-list.yaml")).expect_err("U-07");
        assert_eq!(error.code, Some("U-07"));
        assert!(error.span.is_some());
    }

    #[test]
    fn coexist_filters_take_and_first_with_warning() {
        let parsed = parse_base_config(&fixture("filters/coexist.yaml")).expect("coexist");
        assert_eq!(parsed.warnings.len(), 1);
        assert_eq!(parsed.warnings[0].code, "U-08");
        assert!(matches!(
            parsed.config.filters,
            Some(FilterNode::And { .. })
        ));
    }

    #[test]
    fn malformed_yaml_reports_error() {
        let error = parse_base_config("views: [\n").expect_err("语法错误");
        assert!(error.span.is_none(), "YAML 语法错误可能没有 span");
        assert!(error.message.contains("YAML"));
    }

    #[test]
    fn top_level_must_be_mapping() {
        let error = parse_base_config("- 1\n- 2\n").expect_err("顶层列表");
        assert!(
            error.message.contains("mapping"),
            "顶层列表必须错误态：{}",
            error.message
        );
    }

    #[test]
    fn empty_source_is_default_config() {
        let parsed = parse_base_config("").expect("空配置");
        assert!(parsed.config.views.is_empty());
        assert!(parsed.config.filters.is_none());
    }

    #[test]
    fn view_requires_type_and_valid_limit() {
        let error = parse_base_config("views:\n  - name: x\n").expect_err("缺 type");
        assert!(error.message.contains("type"));
        let error =
            parse_base_config("views:\n  - type: table\n    limit: -1\n").expect_err("负 limit");
        assert!(error.message.contains("limit"));
        let error =
            parse_base_config("views:\n  - type: table\n    limit: 1.5\n").expect_err("小数 limit");
        assert!(error.message.contains("limit"));
    }

    #[test]
    fn sort_and_group_direction_validation() {
        let parsed = parse_base_config(
            "views:\n  - type: table\n    sort:\n      - property: note.price\n        direction: DESC\n",
        )
        .expect("sort");
        assert_eq!(
            parsed.config.views[0].sort[0].direction,
            SortDirection::Desc
        );
        let error = parse_base_config(
            "views:\n  - type: table\n    sort:\n      - property: note.price\n        direction: UP\n",
        )
        .expect_err("非法方向");
        assert!(error.message.contains("ASC | DESC"));
    }

    #[test]
    fn resource_limits_are_enforced() {
        // 构造合法但超深的嵌套 filter（flow style，避免缩进歧义）
        let mut inner = "'true'".to_owned();
        for _ in 0..(MAX_YAML_DEPTH + 2) {
            inner = format!("{{and: [{inner}]}}");
        }
        let source = format!("filters: {inner}\n");
        let error = parse_base_config(&source).expect_err("超深 filters");
        assert!(
            error.message.contains("嵌套") || error.message.contains("深度"),
            "{error}"
        );

        let too_many = format!(
            "views:\n  - type: table\n    order:\n{}",
            (0..=MAX_CONFIG_LIST_LEN)
                .map(|index| format!("      - p{index}\n"))
                .collect::<String>()
        );
        let error = parse_base_config(&too_many).expect_err("超长 order");
        assert!(error.message.contains("上限"));
    }

    #[test]
    fn spans_are_char_boundary_safe_with_chinese() {
        let source = "# 中文注释\nviews:\n  - type: table\n    order:\n      - file.name\n";
        let parsed = parse_base_config(source).expect("中文");
        let view = &parsed.config.views[0];
        let order = view.field_spans.order.expect("order span");
        assert_eq!(order.slice(source), Some("- file.name"));
        assert!(
            view.span
                .slice(source)
                .is_some_and(|text| text.starts_with("type: table")),
            "视图内容区间必须从首个 key 开始：{:?}",
            view.span.slice(source)
        );
    }
}
