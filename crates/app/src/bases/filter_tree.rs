//! Bases 筛选器构建器的**嵌套条件组编辑模型**（纯 Rust，不依赖 GPUI）。
//!
//! # 职责
//!
//! 把 `menghunote_bases_query::FilterNode`（Stmt / And / Or / Not 递归树）收拢成
//! 「根组 + 可编辑子组」的编辑器模型，供筛选面板后续接入 [`crate::bases::view`]：
//!
//! - [`FilterTree::from_filter_node`]：从查询层节点**递归载入**（Stmt 原文逐字保留）；
//! - [`FilterTree::to_filter_node`]：序列化回查询层节点（**span 全部重置为 0**，写回层
//!   会按新布局重新定位；空根返回 `None`，表示删除 `filters`）；
//! - 编辑操作全部走 **路径**（`Vec<usize>`）定位：添加条件 / 添加子组 / 删除 / 切换组
//!   组合器 / 移动兄弟节点 / 替换条件原文。
//!
//! 本模块只做**纯模型**：不渲染、不读写文件、不碰 storage，也不重复实现求值语义
//! （filters 求值仍由 `bases-query` 负责）。所有编辑操作返回新节点路径，UI 层据此
//! 展开/定位，不需要自己拼下标。
//!
//! # 根组不变式
//!
//! [`FilterTree`] 的根组**恒为 `and`**（[`FilterCombinator::All`]）：`.base` 的
//! `filters` 顶层 `or` / `not` 在载入时被包进根 `and` 的**唯一子组**
//! （`and: [ or: [...] ]`），语义等价（`and` 只有一个子项时等于该子项）。这样编辑器
//! 永远有稳定的「根是 and」结构，UI 不需要特判顶层形态；代价是顶层 `or` / `not`
//! 首次载入后再序列化会多一层 `and`（语义不变，第二次往返即稳定）。
//!
//! # 路径约定
//!
//! 路径是 `Vec<usize>`，**0 基**，从根组的子节点开始数：
//!
//! - `[]`：根组本身；
//! - `[i]`：根组的第 `i` 个子节点（条件或子组）；
//! - `[i, j]`：第 `i` 个子组（必须是组节点）的第 `j` 个子节点，依此类推。
//!
//! 组路径（[`FilterTree::add_condition`] / [`FilterTree::add_group`] /
//! [`FilterTree::group_children`] 的参数）与节点路径（[`FilterTree::remove`] /
//! [`FilterTree::set_combinator`] 等）共用同一套编号。
//!
//! # 校验
//!
//! - **深度上限** [`MAX_FILTER_DEPTH`]（含根组，最多 8 层筛选组；组里的条件不占层）；
//! - **空语句拒绝**：`source.trim()` 为空的条件既不能新增，也不能留在树里
//!   （载入时遇到直接报错，UI 应退回只读形态）；
//! - **空子组拒绝**：非根组没有任何子节点时写不成合法 YAML，序列化报错
//!   （先加条件，或删掉该组）；
//! - **空根合法**：根组没有子节点表示「没有筛选」，[`FilterTree::to_filter_node`]
//!   返回 `Ok(None)`。
//!
//! # 错误类型
//!
//! [`FilterTreeError`] 手写 [`fmt::Display`] + [`std::error::Error`]：`app` crate
//! **没有直接依赖 `thiserror`**（与 `view_manage` / `summaries_ui` 的既有做法一致），
//! 本切片写作用域也不含 `Cargo.toml`，因此不引入新依赖；错误消息面向用户（中文）。

use std::fmt;

use menghunote_bases_query::{ByteSpan, FilterNode};

/// 筛选组最大嵌套深度（**含根组**，根组算第 1 层）。
///
/// 组里的条件语句不占层级；即最多 `MAX_FILTER_DEPTH - 1` 层子组。上限与 UI 缩进
/// 可读性对齐（比 `bases-query` 的 YAML 深度上限 64 小得多），超出的 `.base` 按
/// 「不可结构化编辑」处理，由调用方退回源码/只读形态。
pub const MAX_FILTER_DEPTH: usize = 8;

/// 组合器：映射 `.base` 的 `and` / `or` / `not`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterCombinator {
    /// 全部为真（`and`，也是根组的固定组合器）。
    #[default]
    All,
    /// 任一为真（`or`）。
    Any,
    /// 全部为假（`not`，官方「None of the following are true」）。
    None,
}

impl FilterCombinator {
    /// `.base` 中的键名（`and` / `or` / `not`）。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "and",
            Self::Any => "or",
            Self::None => "not",
        }
    }

    /// 下一个组合器（`All → Any → None → All`，UI 点击循环用）。
    #[must_use]
    pub const fn cycle(self) -> Self {
        match self {
            Self::All => Self::Any,
            Self::Any => Self::None,
            Self::None => Self::All,
        }
    }

    /// 从查询层节点读取组合器；条件语句（`Stmt`）不是组，返回 `None`。
    #[must_use]
    pub fn from_node(node: &FilterNode) -> Option<Self> {
        match node {
            FilterNode::And { .. } => Some(Self::All),
            FilterNode::Or { .. } => Some(Self::Any),
            FilterNode::Not { .. } => Some(Self::None),
            FilterNode::Stmt { .. } => None,
        }
    }

    /// 构造带子节点的查询层组节点（span 重置为 0，写回层会重新定位）。
    fn into_node(self, children: Vec<FilterNode>) -> FilterNode {
        match self {
            Self::All => FilterNode::And {
                items: children,
                span: ByteSpan::default(),
            },
            Self::Any => FilterNode::Or {
                items: children,
                span: ByteSpan::default(),
            },
            Self::None => FilterNode::Not {
                items: children,
                span: ByteSpan::default(),
            },
        }
    }
}

/// 一个筛选组：组合器 + 子节点（条件或嵌套子组）。
///
/// 子节点直接复用查询层的 [`FilterNode`]：`Stmt` 是条件，`And` / `Or` / `Not` 是
/// 嵌套子组（其 `items` 即该子组的子节点）。筛选组的组合器与子节点是**分离**的
/// 两个字段，避免把「组」的语义压进 `FilterNode` 的变体里；`FilterNode` 只作为
/// 载入/序列化的交换格式。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterGroup {
    /// 本组组合器。
    pub combinator: FilterCombinator,
    /// 子节点（条件或子组）。
    pub children: Vec<FilterNode>,
}

impl FilterGroup {
    /// 构造一个空组。
    #[must_use]
    pub const fn new(combinator: FilterCombinator) -> Self {
        Self {
            combinator,
            children: Vec::new(),
        }
    }

    /// 组内是否没有任何子节点。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.children.is_empty()
    }
}

/// 筛选组编辑树：根组恒为 `and`，子节点可以是条件或任意组合器的嵌套子组。
///
/// 载入/序列化语义见模块文档；编辑操作全部通过路径定位，错误由
/// [`FilterTreeError`] 表达（业务路径无 `unwrap` / panic）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterTree {
    root: FilterGroup,
}

impl Default for FilterTree {
    fn default() -> Self {
        Self::new()
    }
}

impl FilterTree {
    /// 空树（根组 `and`、无子节点），对应「没有筛选」。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            root: FilterGroup::new(FilterCombinator::All),
        }
    }

    /// 从查询层节点**递归载入**。
    ///
    /// - `Stmt`：原文逐字保留，包装成「根 `and` + 一个条件」；
    /// - `And`：其 `items` 成为根组子节点（根组恒 `and`）；
    /// - `Or` / `Not`：包成根 `and` 的唯一子组（语义等价，结构与序列化稳定）；
    /// - 载入后立即 [`FilterTree::validate`]：深度超限、空语句、空子组直接报错，
    ///   由调用方退回只读形态（旧 span 不参与校验）。
    pub fn from_filter_node(node: &FilterNode) -> Result<Self, FilterTreeError> {
        let children = match node {
            FilterNode::Stmt { .. } => vec![node.clone()],
            FilterNode::And { items, .. } => items.clone(),
            FilterNode::Or { .. } | FilterNode::Not { .. } => vec![node.clone()],
        };
        let tree = Self {
            root: FilterGroup {
                combinator: FilterCombinator::All,
                children,
            },
        };
        tree.validate()?;
        Ok(tree)
    }

    /// 根组（只读；根组组合器恒为 `and`）。
    #[must_use]
    pub const fn root(&self) -> &FilterGroup {
        &self.root
    }

    /// 是否没有任何筛选（根组无子节点）。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.root.children.is_empty()
    }

    /// 校验整棵树：深度、空语句、空子组。
    ///
    /// 空根（没有任何筛选）是合法状态，不报错。
    pub fn validate(&self) -> Result<(), FilterTreeError> {
        let mut path = Vec::new();
        for (index, child) in self.root.children.iter().enumerate() {
            path.push(index);
            match child {
                FilterNode::Stmt { source, .. } => Self::validate_statement(source, &path)?,
                _ => Self::validate_group(child, 2, &mut path)?,
            }
            path.pop();
        }
        Ok(())
    }

    /// 序列化回查询层节点：空根返回 `Ok(None)`（写回层据此删除 `filters`）。
    ///
    /// 先整体校验；所有节点的 span 重置为 [`ByteSpan::default`]，写回层按新文本布局
    /// 重新定位，不沿用旧 span。
    pub fn to_filter_node(&self) -> Result<Option<FilterNode>, FilterTreeError> {
        self.validate()?;
        if self.root.children.is_empty() {
            return Ok(None);
        }
        let children = self.root.children.iter().map(rebuild_node).collect();
        Ok(Some(self.root.combinator.into_node(children)))
    }

    /// 组路径 → 该组子节点的只读切片（`[]` 返回根组子节点）。
    ///
    /// 路径中途指向条件语句时返回 [`FilterTreeError::NotAGroup`]。
    pub fn group_children(&self, path: &[usize]) -> Result<&[FilterNode], FilterTreeError> {
        let mut children: &[FilterNode] = &self.root.children;
        for (depth, &index) in path.iter().enumerate() {
            let offending = path[..=depth].to_vec();
            let node = children
                .get(index)
                .ok_or(FilterTreeError::PathOutOfBounds {
                    path: offending.clone(),
                })?;
            let (_, items) =
                Self::group_parts(node).ok_or(FilterTreeError::NotAGroup { path: offending })?;
            children = items;
        }
        Ok(children)
    }

    /// 组路径 → 该组组合器（`[]` 返回根组组合器，恒为 `and`）。
    pub fn group_combinator(&self, path: &[usize]) -> Result<FilterCombinator, FilterTreeError> {
        let Some((&index, parent_path)) = path.split_last() else {
            return Ok(self.root.combinator);
        };
        let siblings = self.group_children(parent_path)?;
        let node = siblings
            .get(index)
            .ok_or(FilterTreeError::PathOutOfBounds {
                path: path.to_vec(),
            })?;
        Self::group_parts(node)
            .map(|(combinator, _)| combinator)
            .ok_or(FilterTreeError::NotAGroup {
                path: path.to_vec(),
            })
    }

    /// 在 `group_path`（`[]` = 根组）末尾追加一条条件，返回新条件的路径。
    ///
    /// 语句按 `trim()` 后的文本保存；空/纯空白输入返回
    /// [`FilterTreeError::EmptySource`]，树不变。
    pub fn add_condition(
        &mut self,
        group_path: &[usize],
        source: &str,
    ) -> Result<Vec<usize>, FilterTreeError> {
        let source = source.trim();
        if source.is_empty() {
            return Err(FilterTreeError::EmptySource);
        }
        let children = self.group_children_mut(group_path)?;
        let index = children.len();
        children.push(FilterNode::Stmt {
            source: source.to_owned(),
            span: ByteSpan::default(),
        });
        Ok(pushed_path(group_path, index))
    }

    /// 在 `group_path`（`[]` = 根组）末尾追加一个空子组，返回新子组的路径。
    ///
    /// 新子组在加入条件前**不能序列化**（[`FilterTreeError::EmptyGroup`]），UI 应
    /// 立刻为新组补一条条件或提供删除入口；超过 [`MAX_FILTER_DEPTH`] 直接拒绝。
    pub fn add_group(
        &mut self,
        group_path: &[usize],
        combinator: FilterCombinator,
    ) -> Result<Vec<usize>, FilterTreeError> {
        let depth = group_path.len() + 2;
        if depth > MAX_FILTER_DEPTH {
            return Err(FilterTreeError::DepthExceeded { depth });
        }
        let children = self.group_children_mut(group_path)?;
        let index = children.len();
        children.push(combinator.into_node(Vec::new()));
        Ok(pushed_path(group_path, index))
    }

    /// 删除路径指向的节点，返回被删除的查询层节点（可用于撤销栈）。
    ///
    /// 不能删除根组（[`FilterTreeError::RootNotRemovable`]）；删除后留下的空子组由
    /// 调用方决定继续删组还是补条件（[`FilterTree::to_filter_node`] 会报
    /// [`FilterTreeError::EmptyGroup`]）。
    pub fn remove(&mut self, path: &[usize]) -> Result<FilterNode, FilterTreeError> {
        let Some((&index, parent_path)) = path.split_last() else {
            return Err(FilterTreeError::RootNotRemovable);
        };
        let siblings = self.group_children_mut(parent_path)?;
        if index >= siblings.len() {
            return Err(FilterTreeError::PathOutOfBounds {
                path: path.to_vec(),
            });
        }
        Ok(siblings.remove(index))
    }

    /// 切换路径所指**子组**的组合器，返回旧组合器。
    ///
    /// 根组固定为 `and`，`[]` 返回 [`FilterTreeError::RootCombinatorFixed`]；路径指向
    /// 条件语句时返回 [`FilterTreeError::NotAGroup`]。
    pub fn set_combinator(
        &mut self,
        path: &[usize],
        combinator: FilterCombinator,
    ) -> Result<FilterCombinator, FilterTreeError> {
        let Some((&index, parent_path)) = path.split_last() else {
            return Err(FilterTreeError::RootCombinatorFixed);
        };
        let siblings = self.group_children_mut(parent_path)?;
        let node = siblings
            .get_mut(index)
            .ok_or(FilterTreeError::PathOutOfBounds {
                path: path.to_vec(),
            })?;
        let (previous, children) = match node {
            FilterNode::And { items, .. } => (FilterCombinator::All, std::mem::take(items)),
            FilterNode::Or { items, .. } => (FilterCombinator::Any, std::mem::take(items)),
            FilterNode::Not { items, .. } => (FilterCombinator::None, std::mem::take(items)),
            FilterNode::Stmt { .. } => {
                return Err(FilterTreeError::NotAGroup {
                    path: path.to_vec(),
                });
            }
        };
        *node = combinator.into_node(children);
        Ok(previous)
    }

    /// 替换路径所指**条件**的原文（`trim()` 后保存），空输入返回
    /// [`FilterTreeError::EmptySource`]，树不变。
    ///
    /// 路径指向组节点时返回 [`FilterTreeError::NotAStatement`]。
    pub fn set_condition_source(
        &mut self,
        path: &[usize],
        source: &str,
    ) -> Result<(), FilterTreeError> {
        let source = source.trim();
        if source.is_empty() {
            return Err(FilterTreeError::EmptySource);
        }
        let Some((&index, parent_path)) = path.split_last() else {
            return Err(FilterTreeError::NotAStatement { path: Vec::new() });
        };
        let siblings = self.group_children_mut(parent_path)?;
        let node = siblings
            .get_mut(index)
            .ok_or(FilterTreeError::PathOutOfBounds {
                path: path.to_vec(),
            })?;
        match node {
            FilterNode::Stmt { source: target, .. } => {
                *target = source.to_owned();
                Ok(())
            }
            _ => Err(FilterTreeError::NotAStatement {
                path: path.to_vec(),
            }),
        }
    }

    /// 与前面的兄弟节点交换位置；已在最前返回 `Ok(false)`（UI 据此禁用按钮）。
    pub fn move_up(&mut self, path: &[usize]) -> Result<bool, FilterTreeError> {
        let Some((&index, parent_path)) = path.split_last() else {
            return Err(FilterTreeError::RootNotMovable);
        };
        let siblings = self.group_children_mut(parent_path)?;
        if index >= siblings.len() {
            return Err(FilterTreeError::PathOutOfBounds {
                path: path.to_vec(),
            });
        }
        if index == 0 {
            return Ok(false);
        }
        siblings.swap(index - 1, index);
        Ok(true)
    }

    /// 与后面的兄弟节点交换位置；已在最后返回 `Ok(false)`。
    pub fn move_down(&mut self, path: &[usize]) -> Result<bool, FilterTreeError> {
        let Some((&index, parent_path)) = path.split_last() else {
            return Err(FilterTreeError::RootNotMovable);
        };
        let siblings = self.group_children_mut(parent_path)?;
        if index >= siblings.len() {
            return Err(FilterTreeError::PathOutOfBounds {
                path: path.to_vec(),
            });
        }
        if index + 1 >= siblings.len() {
            return Ok(false);
        }
        siblings.swap(index, index + 1);
        Ok(true)
    }

    /// 组路径 → 可写子节点列表（`[]` 返回根组子节点）。
    fn group_children_mut(
        &mut self,
        path: &[usize],
    ) -> Result<&mut Vec<FilterNode>, FilterTreeError> {
        let Some((&index, parent_path)) = path.split_last() else {
            return Ok(&mut self.root.children);
        };
        let siblings = self.group_children_mut(parent_path)?;
        let node = siblings
            .get_mut(index)
            .ok_or(FilterTreeError::PathOutOfBounds {
                path: path.to_vec(),
            })?;
        match node {
            FilterNode::And { items, .. }
            | FilterNode::Or { items, .. }
            | FilterNode::Not { items, .. } => Ok(items),
            FilterNode::Stmt { .. } => Err(FilterTreeError::NotAGroup {
                path: path.to_vec(),
            }),
        }
    }

    /// 拆分查询层组节点为「组合器 + 子节点」；条件语句返回 `None`。
    fn group_parts(node: &FilterNode) -> Option<(FilterCombinator, &[FilterNode])> {
        match node {
            FilterNode::And { items, .. } => Some((FilterCombinator::All, items)),
            FilterNode::Or { items, .. } => Some((FilterCombinator::Any, items)),
            FilterNode::Not { items, .. } => Some((FilterCombinator::None, items)),
            FilterNode::Stmt { .. } => None,
        }
    }

    /// 校验条件语句：`trim()` 后为空即拒绝。
    fn validate_statement(source: &str, path: &[usize]) -> Result<(), FilterTreeError> {
        if source.trim().is_empty() {
            return Err(FilterTreeError::EmptyStatement {
                path: path.to_vec(),
            });
        }
        Ok(())
    }

    /// 递归校验组节点：`level` 是该组所在的层（根组的直接子组为第 2 层）。
    fn validate_group(
        node: &FilterNode,
        level: usize,
        path: &mut Vec<usize>,
    ) -> Result<(), FilterTreeError> {
        if level > MAX_FILTER_DEPTH {
            return Err(FilterTreeError::DepthExceeded { depth: level });
        }
        let items = match node {
            FilterNode::And { items, .. }
            | FilterNode::Or { items, .. }
            | FilterNode::Not { items, .. } => items,
            FilterNode::Stmt { .. } => {
                return Err(FilterTreeError::NotAGroup { path: path.clone() });
            }
        };
        if items.is_empty() {
            return Err(FilterTreeError::EmptyGroup { path: path.clone() });
        }
        for (index, item) in items.iter().enumerate() {
            path.push(index);
            match item {
                FilterNode::Stmt { source, .. } => Self::validate_statement(source, path)?,
                _ => Self::validate_group(item, level + 1, path)?,
            }
            path.pop();
        }
        Ok(())
    }
}

/// 在组路径末尾追加下标，得到新节点路径。
fn pushed_path(group_path: &[usize], index: usize) -> Vec<usize> {
    let mut path = group_path.to_vec();
    path.push(index);
    path
}

/// 深拷贝节点并把 span 重置为 0（写回层会按新文本重新定位）。
fn rebuild_node(node: &FilterNode) -> FilterNode {
    match node {
        FilterNode::Stmt { source, .. } => FilterNode::Stmt {
            source: source.clone(),
            span: ByteSpan::default(),
        },
        FilterNode::And { items, .. } => FilterNode::And {
            items: items.iter().map(rebuild_node).collect(),
            span: ByteSpan::default(),
        },
        FilterNode::Or { items, .. } => FilterNode::Or {
            items: items.iter().map(rebuild_node).collect(),
            span: ByteSpan::default(),
        },
        FilterNode::Not { items, .. } => FilterNode::Not {
            items: items.iter().map(rebuild_node).collect(),
            span: ByteSpan::default(),
        },
    }
}

/// 路径的展示文本（0 基，点号分隔；根组显示「根组」）。
fn path_label(path: &[usize]) -> String {
    if path.is_empty() {
        return "根组".to_owned();
    }
    path.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(".")
}

/// 筛选组编辑模型的校验/定位错误。
///
/// 消息面向用户（中文），携带出错路径（0 基），UI 可直接展示；实现
/// [`std::error::Error`]，宿主可 `?` 到 `anyhow`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterTreeError {
    /// 组嵌套超过 [`MAX_FILTER_DEPTH`] 层（`depth` 为被拒绝的目标层号）。
    DepthExceeded {
        /// 目标层号（根组为第 1 层）。
        depth: usize,
    },
    /// 树里存在空/纯空白语句。
    EmptyStatement {
        /// 该语句的路径（0 基）。
        path: Vec<usize>,
    },
    /// 新增/替换时给出的语句为空或纯空白。
    EmptySource,
    /// 非根组的子组没有任何子节点（写不成合法 YAML）。
    EmptyGroup {
        /// 该子组的路径（0 基）。
        path: Vec<usize>,
    },
    /// 路径中的下标越界（`path` 为越界处的路径前缀）。
    PathOutOfBounds {
        /// 越界处的路径（0 基）。
        path: Vec<usize>,
    },
    /// 路径指向的节点不是组。
    NotAGroup {
        /// 目标路径（0 基）。
        path: Vec<usize>,
    },
    /// 路径指向的节点不是条件语句。
    NotAStatement {
        /// 目标路径（0 基）；空路径表示根组。
        path: Vec<usize>,
    },
    /// 根组组合器固定为 `and`，不允许切换。
    RootCombinatorFixed,
    /// 根组不允许删除。
    RootNotRemovable,
    /// 根组不允许移动。
    RootNotMovable,
}

impl fmt::Display for FilterTreeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DepthExceeded { depth } => write!(
                formatter,
                "筛选组嵌套过深：第 {depth} 层（最多 {MAX_FILTER_DEPTH} 层）"
            ),
            Self::EmptyStatement { path } => {
                write!(formatter, "筛选条件不能为空（位置 {}）", path_label(path))
            }
            Self::EmptySource => formatter.write_str("筛选条件不能为空"),
            Self::EmptyGroup { path } => write!(
                formatter,
                "筛选组不能为空（位置 {}），请先添加条件或删除该组",
                path_label(path)
            ),
            Self::PathOutOfBounds { path } => {
                write!(formatter, "筛选路径越界：{}", path_label(path))
            }
            Self::NotAGroup { path } => {
                write!(formatter, "目标位置不是筛选组：{}", path_label(path))
            }
            Self::NotAStatement { path } => {
                write!(formatter, "目标位置不是筛选条件：{}", path_label(path))
            }
            Self::RootCombinatorFixed => {
                formatter.write_str("根筛选组固定为 and，不能切换组合方式")
            }
            Self::RootNotRemovable => formatter.write_str("不能删除根筛选组"),
            Self::RootNotMovable => formatter.write_str("根筛选组不能移动"),
        }
    }
}

impl std::error::Error for FilterTreeError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造默认 span 的条件语句。
    fn stmt(source: &str) -> FilterNode {
        FilterNode::Stmt {
            source: source.to_owned(),
            span: ByteSpan::default(),
        }
    }

    /// 构造默认 span 的 `and` 组。
    fn and(items: Vec<FilterNode>) -> FilterNode {
        FilterNode::And {
            items,
            span: ByteSpan::default(),
        }
    }

    /// 构造默认 span 的 `or` 组。
    fn or(items: Vec<FilterNode>) -> FilterNode {
        FilterNode::Or {
            items,
            span: ByteSpan::default(),
        }
    }

    /// 构造默认 span 的 `not` 组。
    fn not(items: Vec<FilterNode>) -> FilterNode {
        FilterNode::Not {
            items,
            span: ByteSpan::default(),
        }
    }

    /// 载入（测试用，失败直接失败）。
    fn loaded(node: &FilterNode) -> FilterTree {
        FilterTree::from_filter_node(node).expect("载入筛选树应成功")
    }

    /// 序列化（测试用，空根/失败直接失败）。
    fn serialized(tree: &FilterTree) -> FilterNode {
        tree.to_filter_node()
            .expect("序列化筛选树应成功")
            .expect("应产出非空筛选节点")
    }

    /// 构造 `groups` 层 `and` 嵌套（最外层是根组候选）。
    fn nested_chain(groups: usize) -> FilterNode {
        let mut node = stmt("leaf == 1");
        for _ in 0..groups {
            node = and(vec![node]);
        }
        node
    }

    /// 递归检查所有 span 是否都为默认值。
    fn all_spans_default(node: &FilterNode) -> bool {
        match node {
            FilterNode::Stmt { span, .. } => *span == ByteSpan::default(),
            FilterNode::And { items, span }
            | FilterNode::Or { items, span }
            | FilterNode::Not { items, span } => {
                *span == ByteSpan::default() && items.iter().all(all_spans_default)
            }
        }
    }

    #[test]
    fn empty_tree_serializes_to_none() {
        let tree = FilterTree::new();
        assert!(tree.is_empty());
        assert_eq!(tree.root().combinator, FilterCombinator::All);
        assert_eq!(tree.validate(), Ok(()));
        assert_eq!(tree.to_filter_node(), Ok(None));
    }

    #[test]
    fn default_matches_new() {
        assert_eq!(FilterTree::default(), FilterTree::new());
    }

    #[test]
    fn load_empty_and_gives_empty_root_none() {
        let tree = loaded(&and(Vec::new()));
        assert!(tree.is_empty());
        assert_eq!(tree.to_filter_node(), Ok(None));
    }

    #[test]
    fn load_flat_and_preserves_sources() {
        let node = and(vec![
            stmt("file.hasTag(\"book\")"),
            stmt("note.price > 2.1"),
        ]);
        let tree = loaded(&node);
        assert_eq!(tree.root().combinator, FilterCombinator::All);
        assert_eq!(
            tree.root().children,
            vec![stmt("file.hasTag(\"book\")"), stmt("note.price > 2.1")]
        );
        assert_eq!(tree.to_filter_node(), Ok(Some(node)));
    }

    #[test]
    fn load_single_statement_wraps_into_and() {
        let tree = loaded(&stmt("a == 1"));
        assert_eq!(tree.root().children, vec![stmt("a == 1")]);
        assert_eq!(tree.to_filter_node(), Ok(Some(and(vec![stmt("a == 1")]))));
    }

    #[test]
    fn load_top_level_or_is_wrapped_in_root_and() {
        let node = or(vec![stmt("a == 1"), stmt("b == 2")]);
        let tree = loaded(&node);
        assert_eq!(tree.root().children, vec![node.clone()]);
        assert_eq!(tree.to_filter_node(), Ok(Some(and(vec![node.clone()]))));
        // 第二次往返结构稳定（不再多包一层）。
        let again = loaded(&serialized(&tree));
        assert_eq!(serialized(&again), and(vec![node]));
    }

    #[test]
    fn load_nested_or_not_keeps_structure() {
        let node = and(vec![
            stmt("a == 1"),
            or(vec![stmt("b == 2"), not(vec![stmt("c == 3")])]),
        ]);
        let tree = loaded(&node);
        assert_eq!(
            tree.root().children,
            vec![
                stmt("a == 1"),
                or(vec![stmt("b == 2"), not(vec![stmt("c == 3")])]),
            ]
        );
        assert_eq!(tree.to_filter_node(), Ok(Some(node)));
    }

    #[test]
    fn round_trip_equivalence_ignores_spans() {
        let original = FilterNode::And {
            items: vec![
                FilterNode::Stmt {
                    source: "a == 1".to_owned(),
                    span: ByteSpan::new(10, 20),
                },
                FilterNode::Or {
                    items: vec![FilterNode::Stmt {
                        source: "b == 2".to_owned(),
                        span: ByteSpan::new(30, 40),
                    }],
                    span: ByteSpan::new(25, 45),
                },
            ],
            span: ByteSpan::new(0, 100),
        };
        let tree = loaded(&original);
        let expected = and(vec![stmt("a == 1"), or(vec![stmt("b == 2")])]);
        assert_eq!(tree.to_filter_node(), Ok(Some(expected)));
    }

    #[test]
    fn serialized_spans_are_zeroed() {
        let original = FilterNode::And {
            items: vec![
                FilterNode::Stmt {
                    source: "a == 1".to_owned(),
                    span: ByteSpan::new(10, 20),
                },
                FilterNode::Not {
                    items: vec![FilterNode::Stmt {
                        source: "b == 2".to_owned(),
                        span: ByteSpan::new(30, 40),
                    }],
                    span: ByteSpan::new(25, 45),
                },
            ],
            span: ByteSpan::new(0, 100),
        };
        let node = serialized(&loaded(&original));
        assert!(all_spans_default(&node), "序列化后的 span 应全部为 0");
    }

    #[test]
    fn add_condition_returns_path_and_appends() {
        let mut tree = FilterTree::new();
        assert_eq!(tree.add_condition(&[], "note.price > 2"), Ok(vec![0]));
        assert_eq!(
            tree.add_condition(&[], "file.hasTag(\"book\")"),
            Ok(vec![1])
        );
        assert_eq!(
            serialized(&tree),
            and(vec![stmt("note.price > 2"), stmt("file.hasTag(\"book\")")])
        );
    }

    #[test]
    fn add_condition_trims_source() {
        let mut tree = FilterTree::new();
        assert_eq!(tree.add_condition(&[], "  a == 1  "), Ok(vec![0]));
        assert_eq!(tree.root().children, vec![stmt("a == 1")]);
    }

    #[test]
    fn add_condition_rejects_blank_source() {
        let mut tree = FilterTree::new();
        assert_eq!(
            tree.add_condition(&[], "   "),
            Err(FilterTreeError::EmptySource)
        );
        assert!(tree.is_empty());
    }

    #[test]
    fn add_group_returns_path_and_nests_condition() {
        let mut tree = FilterTree::new();
        let group_path = tree
            .add_group(&[], FilterCombinator::Any)
            .expect("加组应成功");
        assert_eq!(group_path, vec![0]);
        // 空子组暂时不能序列化。
        assert_eq!(
            tree.to_filter_node(),
            Err(FilterTreeError::EmptyGroup { path: vec![0] })
        );
        let condition_path = tree
            .add_condition(&group_path, "a > 1")
            .expect("组内加条件应成功");
        assert_eq!(condition_path, vec![0, 0]);
        assert_eq!(serialized(&tree), and(vec![or(vec![stmt("a > 1")])]));
    }

    #[test]
    fn add_group_under_condition_is_rejected() {
        let mut tree = FilterTree::new();
        tree.add_condition(&[], "a == 1").expect("加条件应成功");
        assert_eq!(
            tree.add_group(&[0], FilterCombinator::Any),
            Err(FilterTreeError::NotAGroup { path: vec![0] })
        );
    }

    #[test]
    fn add_group_rejects_depth_beyond_limit() {
        let mut tree = loaded(&nested_chain(MAX_FILTER_DEPTH));
        // 最深的组路径：根组之后的第 2..=MAX 层组，路径长度 MAX-1。
        let deepest = vec![0; MAX_FILTER_DEPTH - 1];
        assert_eq!(
            tree.add_group(&deepest, FilterCombinator::Any),
            Err(FilterTreeError::DepthExceeded {
                depth: MAX_FILTER_DEPTH + 1
            })
        );
    }

    #[test]
    fn load_accepts_max_depth_chain() {
        let node = nested_chain(MAX_FILTER_DEPTH);
        let tree = loaded(&node);
        assert_eq!(tree.to_filter_node(), Ok(Some(node)));
    }

    #[test]
    fn load_rejects_too_deep_nesting() {
        assert_eq!(
            FilterTree::from_filter_node(&nested_chain(MAX_FILTER_DEPTH + 1)),
            Err(FilterTreeError::DepthExceeded {
                depth: MAX_FILTER_DEPTH + 1
            })
        );
    }

    #[test]
    fn set_combinator_switches_nested_group() {
        let mut tree = loaded(&and(vec![or(vec![stmt("a == 1"), stmt("b == 2")])]));
        assert_eq!(
            tree.set_combinator(&[0], FilterCombinator::None),
            Ok(FilterCombinator::Any)
        );
        assert_eq!(
            serialized(&tree),
            and(vec![not(vec![stmt("a == 1"), stmt("b == 2")])])
        );
        assert_eq!(
            tree.set_combinator(&[0], FilterCombinator::All),
            Ok(FilterCombinator::None)
        );
    }

    #[test]
    fn set_combinator_rejects_root() {
        let mut tree = FilterTree::new();
        assert_eq!(
            tree.set_combinator(&[], FilterCombinator::Any),
            Err(FilterTreeError::RootCombinatorFixed)
        );
    }

    #[test]
    fn set_combinator_rejects_statement_path() {
        let mut tree = FilterTree::new();
        tree.add_condition(&[], "a == 1").expect("加条件应成功");
        assert_eq!(
            tree.set_combinator(&[0], FilterCombinator::Any),
            Err(FilterTreeError::NotAGroup { path: vec![0] })
        );
    }

    #[test]
    fn set_combinator_rejects_out_of_bounds() {
        let mut tree = FilterTree::new();
        assert_eq!(
            tree.set_combinator(&[5], FilterCombinator::Any),
            Err(FilterTreeError::PathOutOfBounds { path: vec![5] })
        );
    }

    #[test]
    fn nested_path_resolution() {
        let tree = loaded(&and(vec![
            stmt("a == 1"),
            or(vec![stmt("b == 2"), not(vec![stmt("c == 3")])]),
        ]));
        assert_eq!(tree.group_children(&[]).map(<[FilterNode]>::len), Ok(2));
        assert_eq!(tree.group_combinator(&[1]), Ok(FilterCombinator::Any));
        assert_eq!(tree.group_combinator(&[1, 1]), Ok(FilterCombinator::None));
        assert_eq!(tree.group_children(&[1, 1]), Ok(&[stmt("c == 3")][..]));
        assert_eq!(
            tree.group_combinator(&[1, 0]),
            Err(FilterTreeError::NotAGroup { path: vec![1, 0] })
        );
        assert_eq!(
            tree.group_children(&[9]),
            Err(FilterTreeError::PathOutOfBounds { path: vec![9] })
        );
        assert_eq!(
            tree.group_children(&[0, 0]),
            Err(FilterTreeError::NotAGroup { path: vec![0] })
        );
    }

    #[test]
    fn remove_root_level_condition() {
        let mut tree = FilterTree::new();
        tree.add_condition(&[], "a == 1").expect("加条件应成功");
        tree.add_condition(&[], "b == 2").expect("加条件应成功");
        assert_eq!(tree.remove(&[0]), Ok(stmt("a == 1")));
        assert_eq!(serialized(&tree), and(vec![stmt("b == 2")]));
    }

    #[test]
    fn remove_nested_condition_by_path() {
        let mut tree = loaded(&and(vec![or(vec![
            stmt("a == 1"),
            stmt("b == 2"),
            stmt("c == 3"),
        ])]));
        assert_eq!(tree.remove(&[0, 1]), Ok(stmt("b == 2")));
        assert_eq!(
            serialized(&tree),
            and(vec![or(vec![stmt("a == 1"), stmt("c == 3")])])
        );
    }

    #[test]
    fn remove_rejects_root_and_bad_path() {
        let mut tree = FilterTree::new();
        assert_eq!(tree.remove(&[]), Err(FilterTreeError::RootNotRemovable));
        assert_eq!(
            tree.remove(&[9]),
            Err(FilterTreeError::PathOutOfBounds { path: vec![9] })
        );
    }

    #[test]
    fn remove_last_condition_leaves_empty_root_none() {
        let mut tree = FilterTree::new();
        tree.add_condition(&[], "a == 1").expect("加条件应成功");
        tree.remove(&[0]).expect("删除应成功");
        assert!(tree.is_empty());
        assert_eq!(tree.to_filter_node(), Ok(None));
    }

    #[test]
    fn remove_from_missing_nested_group_is_rejected() {
        let mut tree = FilterTree::new();
        tree.add_condition(&[], "a == 1").expect("加条件应成功");
        assert_eq!(
            tree.remove(&[0, 0]),
            Err(FilterTreeError::NotAGroup { path: vec![0] })
        );
    }

    #[test]
    fn set_condition_source_replaces_and_validates() {
        let mut tree = FilterTree::new();
        tree.add_condition(&[], "a == 1").expect("加条件应成功");
        assert_eq!(tree.set_condition_source(&[0], "  b == 2  "), Ok(()));
        assert_eq!(serialized(&tree), and(vec![stmt("b == 2")]));
        assert_eq!(
            tree.set_condition_source(&[0], "   "),
            Err(FilterTreeError::EmptySource)
        );
        assert_eq!(tree.root().children, vec![stmt("b == 2")]);
    }

    #[test]
    fn set_condition_source_rejects_group_path() {
        let mut tree = FilterTree::new();
        tree.add_group(&[], FilterCombinator::Any)
            .expect("加组应成功");
        tree.add_condition(&[0], "a == 1")
            .expect("组内加条件应成功");
        assert_eq!(
            tree.set_condition_source(&[0], "b == 2"),
            Err(FilterTreeError::NotAStatement { path: vec![0] })
        );
        assert_eq!(
            tree.set_condition_source(&[], "b == 2"),
            Err(FilterTreeError::NotAStatement { path: Vec::new() })
        );
    }

    #[test]
    fn move_up_and_down_swaps_siblings() {
        let mut tree = loaded(&and(vec![stmt("a"), stmt("b"), stmt("c")]));
        assert_eq!(tree.move_down(&[0]), Ok(true));
        assert_eq!(tree.root().children, vec![stmt("b"), stmt("a"), stmt("c")]);
        assert_eq!(tree.move_up(&[0]), Ok(false));
        assert_eq!(tree.move_up(&[2]), Ok(true));
        assert_eq!(tree.root().children, vec![stmt("b"), stmt("c"), stmt("a")]);
        assert_eq!(tree.move_down(&[2]), Ok(false));
        assert_eq!(tree.move_up(&[]), Err(FilterTreeError::RootNotMovable));
    }

    #[test]
    fn move_nested_group_by_path() {
        let mut tree = loaded(&and(vec![
            stmt("a"),
            or(vec![stmt("b")]),
            not(vec![stmt("c")]),
        ]));
        assert_eq!(tree.move_up(&[2]), Ok(true));
        assert_eq!(
            serialized(&tree),
            and(vec![stmt("a"), not(vec![stmt("c")]), or(vec![stmt("b")])])
        );
    }

    #[test]
    fn validate_rejects_empty_statement_on_load() {
        assert_eq!(
            FilterTree::from_filter_node(&and(vec![stmt("   ")])),
            Err(FilterTreeError::EmptyStatement { path: vec![0] })
        );
    }

    #[test]
    fn validate_rejects_empty_nested_group_on_load() {
        assert_eq!(
            FilterTree::from_filter_node(&and(vec![or(Vec::new())])),
            Err(FilterTreeError::EmptyGroup { path: vec![0] })
        );
    }

    #[test]
    fn combinator_mapping_and_cycle() {
        assert_eq!(FilterCombinator::All.as_str(), "and");
        assert_eq!(FilterCombinator::Any.as_str(), "or");
        assert_eq!(FilterCombinator::None.as_str(), "not");
        assert_eq!(FilterCombinator::default(), FilterCombinator::All);
        assert_eq!(FilterCombinator::All.cycle(), FilterCombinator::Any);
        assert_eq!(FilterCombinator::Any.cycle(), FilterCombinator::None);
        assert_eq!(FilterCombinator::None.cycle(), FilterCombinator::All);
        assert_eq!(
            FilterCombinator::from_node(&and(Vec::new())),
            Some(FilterCombinator::All)
        );
        assert_eq!(
            FilterCombinator::from_node(&or(Vec::new())),
            Some(FilterCombinator::Any)
        );
        assert_eq!(
            FilterCombinator::from_node(&not(Vec::new())),
            Some(FilterCombinator::None)
        );
        assert_eq!(FilterCombinator::from_node(&stmt("a")), None);
    }

    #[test]
    fn error_display_mentions_paths_and_limits() {
        assert_eq!(FilterTreeError::EmptySource.to_string(), "筛选条件不能为空");
        assert_eq!(
            FilterTreeError::DepthExceeded { depth: 9 }.to_string(),
            format!("筛选组嵌套过深：第 9 层（最多 {MAX_FILTER_DEPTH} 层）")
        );
        assert_eq!(
            FilterTreeError::EmptyGroup { path: vec![0, 1] }.to_string(),
            "筛选组不能为空（位置 0.1），请先添加条件或删除该组"
        );
        assert_eq!(
            FilterTreeError::RootCombinatorFixed.to_string(),
            "根筛选组固定为 and，不能切换组合方式"
        );
    }
}
