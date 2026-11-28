//! Bases「视图管理 + 视图配置」的**纯状态/校验层**（无 GPUI、无 IO，可单测）。
//!
//! 本模块只回答两件事：
//!
//! 1. **视图管理弹窗**（[`ViewManageKind`] / [`ViewManageDialog`]）：新建 / 重命名 /
//!    复制 / 删除 / 改类型 / 分组 / 汇总 / 行数上限的**动作、目标与名称校验**；
//! 2. **视图配置草稿**（[`ViewConfigDraft`]）：`groupBy` / `summaries` / `limit` 三个
//!    字段的编辑态、归一化结果与「与视图当前值是否有差异」（[`ViewConfigDraft::is_dirty`]）。
//!
//! # 边界
//!
//! 校验只产出**意图值**（`Option<GroupBy>` / `BTreeMap<String, String>` / `Option<usize>`），
//! **不拼 YAML、不生成文本编辑区间、不读写任何外部状态**。`.base` 的结构化写回
//! （视图增删改的文本区间替换）属于 `menghunote-bases-query` 的写回层、由宿主
//! （`shell.rs`）接线；本模块**不依赖**写回 API，因此写回实现调整不会牵动这里的
//! 校验语义。
//!
//! # 依赖方向
//!
//! `view.rs` → `view_manage` → `menghunote-bases-query` + `std`。
//! 不依赖 GPUI / storage / 文件系统，可在无窗口环境单测；错误一律用 [`ViewManageError`]
//! 表达，业务路径无 `unwrap`。

use std::collections::BTreeMap;
use std::fmt;

use menghunote_bases_query::{BaseView, GroupBy, SortDirection, ViewType};

/// 视图名长度上限（按 Unicode **字符数**计，不是字节数）。
pub const MAX_VIEW_NAME_CHARS: usize = 80;

/// 行数上限（`limit:`）的最大值；超过视为非法输入。
pub const MAX_VIEW_LIMIT: usize = 10_000;

/// 视图管理 / 视图配置的校验错误。
///
/// 消息面向用户（中文），携带出错的具体值，便于 UI 直接展示；实现 [`std::error::Error`]，
/// 宿主可 `?` 到 `anyhow`。（`app` crate 没有直接依赖 `thiserror`，这里手写 [`fmt::Display`]。）
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewManageError {
    /// 视图名为空或纯空白。
    EmptyName,
    /// 视图名超过 [`MAX_VIEW_NAME_CHARS`] 个字符。
    NameTooLong {
        /// 实际字符数。
        len: usize,
    },
    /// 与现有视图重名（trim 后 Unicode 小写比较；`Rename` 排除自身）。
    DuplicateName {
        /// 冲突的现有视图名（已 trim）。
        name: String,
    },
    /// 删除最后一个视图（视图列表必须至少保留一个）。
    LastView,
    /// 动作需要目标视图下标，但弹窗未提供。
    MissingViewIndex,
    /// 目标视图下标越界。
    ViewIndexOutOfBounds {
        /// 目标下标。
        index: usize,
        /// 现有视图数量。
        len: usize,
    },
    /// 汇总的属性表达式为空/纯空白。
    EmptySummaryKey,
    /// 汇总公式为空/纯空白。
    EmptySummaryValue {
        /// 对应的属性表达式（已 trim）。
        key: String,
    },
    /// 行数上限不是合法的正整数（含负数、小数、非数字、溢出）。
    InvalidLimit {
        /// 用户输入的原文（已 trim）。
        raw: String,
    },
    /// 行数上限为 0（0 行没有意义，按错误处理而不是「不限制」）。
    ZeroLimit,
    /// 行数上限超过 [`MAX_VIEW_LIMIT`]。
    LimitTooLarge {
        /// 用户输入的上限值。
        limit: usize,
    },
}

impl fmt::Display for ViewManageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => formatter.write_str("视图名不能为空"),
            Self::NameTooLong { len } => write!(
                formatter,
                "视图名过长：{len} 个字符（最多 {MAX_VIEW_NAME_CHARS} 个）"
            ),
            Self::DuplicateName { name } => {
                write!(formatter, "已存在同名视图「{name}」（名称不区分大小写）")
            }
            Self::LastView => formatter.write_str("不能删除最后一个视图（至少保留一个视图）"),
            Self::MissingViewIndex => formatter.write_str("未指定目标视图"),
            Self::ViewIndexOutOfBounds { index, len } => {
                write!(formatter, "视图下标越界：{index}（共 {len} 个视图）")
            }
            Self::EmptySummaryKey => formatter.write_str("汇总的属性名不能为空"),
            Self::EmptySummaryValue { key } => {
                write!(formatter, "汇总公式不能为空（属性「{key}」）")
            }
            Self::InvalidLimit { raw } => {
                write!(formatter, "行数上限必须是正整数（当前「{raw}」）")
            }
            Self::ZeroLimit => formatter.write_str("行数上限必须大于 0"),
            Self::LimitTooLarge { limit } => {
                write!(formatter, "行数上限过大：{limit}（最多 {MAX_VIEW_LIMIT}）")
            }
        }
    }
}

impl std::error::Error for ViewManageError {}

/// 视图管理 / 视图配置弹窗的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewManageKind {
    /// 新建视图（使用名称草稿，不需要目标下标）。
    New,
    /// 重命名现有视图（使用名称草稿 + 目标下标；重名检查排除自身）。
    Rename,
    /// 复制现有视图（需要目标下标）。
    Duplicate,
    /// 删除现有视图（需要目标下标，且不允许删到 0 个）。
    Delete,
    /// 修改视图类型（使用 [`ViewManageDialog::selected_type`] + 目标下标）。
    Type,
    /// 修改 `groupBy`（使用 [`ViewConfigDraft::group_by`] + 目标下标）。
    GroupBy,
    /// 修改 `summaries`（使用 [`ViewConfigDraft::summaries`] + 目标下标）。
    Summaries,
    /// 修改 `limit`（使用 [`ViewConfigDraft::limit`] + 目标下标）。
    Limit,
}

impl ViewManageKind {
    /// 该动作是否使用名称草稿（[`ViewManageDialog::draft_name`]）。
    pub const fn uses_name(self) -> bool {
        matches!(self, Self::New | Self::Rename)
    }

    /// 该动作是否作用于**已有**视图（需要目标下标）。
    ///
    /// 只有 [`ViewManageKind::New`] 不需要；其余动作都要 `selected_index`。
    pub const fn needs_view_index(self) -> bool {
        !matches!(self, Self::New)
    }

    /// 中文动作名（菜单 / 弹窗标题用）。
    pub const fn label(self) -> &'static str {
        match self {
            Self::New => "新建视图",
            Self::Rename => "重命名视图",
            Self::Duplicate => "复制视图",
            Self::Delete => "删除视图",
            Self::Type => "视图类型",
            Self::GroupBy => "分组",
            Self::Summaries => "汇总",
            Self::Limit => "行数上限",
        }
    }

    /// 稳定 id（菜单项 / UI 测试 selector 用）；不随展示文案变化。
    pub const fn id(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Rename => "rename",
            Self::Duplicate => "duplicate",
            Self::Delete => "delete",
            Self::Type => "type",
            Self::GroupBy => "group-by",
            Self::Summaries => "summaries",
            Self::Limit => "limit",
        }
    }
}

/// 视图管理 / 视图配置弹窗的**纯状态**（无 GPUI、无 IO）。
///
/// 一个弹窗对应一种动作（[`ViewManageKind`]）：`selected_index` 是目标视图下标
/// （`New` 为 `None`，其余动作由调用方给出）。`new` 之后弹窗默认**关闭**，由 UI 调
/// [`ViewManageDialog::open`] 展开；[`ViewManageDialog::close`] 只改可见性、不清草稿
/// （重开时由调用方决定是否重置）。
///
/// `draft_name` / `selected_type` / `selected_index` 是公开字段，UI 直接编辑；提交前调
/// [`ViewManageDialog::validate`]，通过后再交给写回层（本模块不拼 YAML）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewManageDialog {
    /// 弹窗动作（创建时固定，UI 可读 [`ViewManageDialog::kind`]）。
    kind: ViewManageKind,
    /// 是否展开。
    is_open: bool,
    /// 名称草稿（`New` / `Rename` 使用；其它动作忽略）。
    pub draft_name: String,
    /// 类型草稿（`Type` 时的视图类型；其它动作忽略）。
    pub selected_type: ViewType,
    /// 目标视图下标（`New` 为 `None`）。
    pub selected_index: Option<usize>,
}

impl ViewManageDialog {
    /// 创建弹窗状态：默认关闭，名称草稿为空，类型为表格，目标下标来自 `view_index`。
    pub fn new(kind: ViewManageKind, view_index: Option<usize>) -> Self {
        Self {
            kind,
            is_open: false,
            draft_name: String::new(),
            selected_type: ViewType::Table,
            selected_index: view_index,
        }
    }

    /// 弹窗动作。
    pub fn kind(&self) -> ViewManageKind {
        self.kind
    }

    /// 展开弹窗。
    pub fn open(&mut self) {
        self.is_open = true;
    }

    /// 关闭弹窗（草稿字段保留，供下次打开继续编辑）。
    pub fn close(&mut self) {
        self.is_open = false;
    }

    /// 弹窗是否展开。
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// 按 `kind` 校验当前弹窗草稿（通过返回 `Ok(())`，UI 随后取字段交给写回层）。
    ///
    /// - [`ViewManageKind::New`] / [`ViewManageKind::Rename`]：名称 trim 后非空、
    ///   字符数 ≤ [`MAX_VIEW_NAME_CHARS`]、与 `existing` 的视图名（trim 后 Unicode
    ///   小写相等）不重复；`Rename` 排除 `selected_index` 指向的自身；
    /// - [`ViewManageKind::Delete`]：`existing.len() > 1`（不允许删最后一个视图），
    ///   且目标下标必须在界内；
    /// - [`ViewManageKind::Duplicate`] / [`ViewManageKind::Type`] /
    ///   [`ViewManageKind::GroupBy`] / [`ViewManageKind::Summaries`] /
    ///   [`ViewManageKind::Limit`]：目标下标必须存在且在界内。
    ///
    /// `kind` 由调用方给出（而不是只读 `self.kind`）：允许弹窗在场内切换动作后复用同一份
    /// 草稿状态。`New` 不需要目标下标，`selected_index` 被忽略。
    pub fn validate(
        &self,
        existing: &[BaseView],
        kind: ViewManageKind,
    ) -> Result<(), ViewManageError> {
        match kind {
            ViewManageKind::New => self.validate_name(existing, None),
            ViewManageKind::Rename => {
                let index = self.require_index(existing)?;
                self.validate_name(existing, Some(index))
            }
            ViewManageKind::Delete => {
                // 先报「不能删最后一个」：它比「没给下标」更贴近用户意图。
                if existing.len() <= 1 {
                    return Err(ViewManageError::LastView);
                }
                self.require_index(existing)?;
                Ok(())
            }
            ViewManageKind::Duplicate
            | ViewManageKind::Type
            | ViewManageKind::GroupBy
            | ViewManageKind::Summaries
            | ViewManageKind::Limit => {
                self.require_index(existing)?;
                Ok(())
            }
        }
    }

    /// 取校验后的目标下标（`New` 不使用）。
    fn require_index(&self, existing: &[BaseView]) -> Result<usize, ViewManageError> {
        let index = self
            .selected_index
            .ok_or(ViewManageError::MissingViewIndex)?;
        if index >= existing.len() {
            return Err(ViewManageError::ViewIndexOutOfBounds {
                index,
                len: existing.len(),
            });
        }
        Ok(index)
    }

    /// 名称规则：trim 非空、字符数上限、与现有视图名大小写不敏感去重。
    ///
    /// `exclude` 是 `Rename` 的自身下标；无名视图（`name: None` / 空白名）不参与去重。
    fn validate_name(
        &self,
        existing: &[BaseView],
        exclude: Option<usize>,
    ) -> Result<(), ViewManageError> {
        let name = self.draft_name.trim();
        if name.is_empty() {
            return Err(ViewManageError::EmptyName);
        }
        let len = name.chars().count();
        if len > MAX_VIEW_NAME_CHARS {
            return Err(ViewManageError::NameTooLong { len });
        }
        // Unicode 小写比较：中文不受影响，英文/其它大小写按用户直觉去重。
        let folded = name.to_lowercase();
        for (index, view) in existing.iter().enumerate() {
            if exclude == Some(index) {
                continue;
            }
            let Some(existing_name) = view.name.as_deref() else {
                continue;
            };
            let existing_name = existing_name.trim();
            if existing_name.is_empty() {
                continue;
            }
            if existing_name.to_lowercase() == folded {
                return Err(ViewManageError::DuplicateName {
                    name: existing_name.to_owned(),
                });
            }
        }
        Ok(())
    }
}

/// 视图类型的新建选项。
///
/// [`ViewTypeOption::ALL`] 只含 **4 种可新建**的基础视图；`map` 与未知 type 不出现在
/// 新建列表（保留配置、不新建），但 [`ViewTypeOption::label`] 仍能给出中文标签。
#[derive(Debug, Clone, Copy, Default)]
pub struct ViewTypeOption;

impl ViewTypeOption {
    /// 可新建的 4 种视图类型（顺序即 UI 展示顺序）。
    pub const ALL: [ViewType; 4] = [
        ViewType::Table,
        ViewType::Cards,
        ViewType::List,
        ViewType::Kanban,
    ];

    /// 中文标签：表格 / 卡片 / 列表 / 看板；`map` 标「地图」，未知 type 标「未知」。
    ///
    /// 未知 type 的原文（如插件自定义 type）由调用方另行展示，不在这里吞掉。
    pub fn label(view_type: &ViewType) -> &'static str {
        match view_type {
            ViewType::Table => "表格",
            ViewType::Cards => "卡片",
            ViewType::List => "列表",
            ViewType::Kanban => "看板",
            ViewType::Map => "地图",
            ViewType::Unknown(_) => "未知",
        }
    }
}

/// `groupBy` 配置草稿。
///
/// 字段公开、UI 直接写：[`GroupByDraft::from_view`] 用视图当前值初始化，
/// [`GroupByDraft::validate`] 产出**归一化**结果——属性表达式去首尾空白，空串表示
/// 「不分组」（`None`，写回层删除 `groupBy` 字段），方向原样保留。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupByDraft {
    /// 分组属性表达式（空/纯空白 = 不分组）。
    pub property: String,
    /// 分组排序方向。
    pub direction: SortDirection,
}

impl GroupByDraft {
    /// 从视图当前 `groupBy` 初始化草稿；`None` → 空属性 + 升序。
    pub fn from_view(group_by: Option<&GroupBy>) -> Self {
        match group_by {
            Some(group_by) => Self {
                property: group_by.property.clone(),
                direction: group_by.direction,
            },
            None => Self {
                property: String::new(),
                direction: SortDirection::Asc,
            },
        }
    }

    /// 归一化后的分组配置：属性去首尾空白，空 = `None`（不分组）。
    pub fn normalized(&self) -> Option<GroupBy> {
        let property = self.property.trim();
        if property.is_empty() {
            return None;
        }
        Some(GroupBy {
            property: property.to_owned(),
            direction: self.direction,
        })
    }

    /// 校验并返回归一化的 `groupBy`（空 = `None` = 清空分组）。
    ///
    /// 分组没有额外的失败条件（空属性是合法语义），返回 `Result` 是为了与其它草稿的
    /// 提交路径保持一致。
    pub fn validate(&self) -> Result<Option<GroupBy>, ViewManageError> {
        Ok(self.normalized())
    }
}

/// `summaries`（汇总公式）草稿：属性表达式 → 汇总公式 / 内置名。
///
/// 用 [`BTreeMap`] 保证顺序稳定（UI 列表与写回序列化都确定）。[`SummariesDraft::validate`]
/// 返回**归一化**映射（键值去首尾空白、拒绝空白键/值）；空映射表示「清空 summaries」
/// （写回层删除该字段，而不是写空 mapping）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SummariesDraft {
    /// 属性表达式 → 汇总公式（编辑态，允许非法输入）。
    entries: BTreeMap<String, String>,
}

impl SummariesDraft {
    /// 空草稿（提交即「清空 summaries」）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从现有视图的 `summaries` 复制一份草稿（编辑不影响原配置）。
    pub fn from_map(entries: &BTreeMap<String, String>) -> Self {
        Self {
            entries: entries.clone(),
        }
    }

    /// 插入/覆盖一条汇总。
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(key.into(), value.into());
    }

    /// 删除一条汇总（返回被删除的公式；不存在返回 `None`）。
    pub fn remove(&mut self, key: &str) -> Option<String> {
        self.entries.remove(key)
    }

    /// 只读访问全部条目（有序）。
    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.entries
    }

    /// 校验并返回归一化映射：键值去首尾空白；空映射 = 清空（合法）。
    pub fn validate(&self) -> Result<BTreeMap<String, String>, ViewManageError> {
        let mut normalized = BTreeMap::new();
        for (key, value) in &self.entries {
            let key = key.trim();
            if key.is_empty() {
                return Err(ViewManageError::EmptySummaryKey);
            }
            let value = value.trim();
            if value.is_empty() {
                return Err(ViewManageError::EmptySummaryValue {
                    key: key.to_owned(),
                });
            }
            normalized.insert(key.to_owned(), value.to_owned());
        }
        Ok(normalized)
    }
}

/// `limit`（行数上限）草稿：保留用户输入原文，提交时归一化。
///
/// 空串/纯空白 = 不限制（`None`）；只接受正整数且 ≤ [`MAX_VIEW_LIMIT`]。保留原文
/// （而不是解析后回填）是为了让「0」「abc」这类错误输入能原样回显给用户。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LimitDraft {
    /// 用户输入的原始文本（可含空白、负数、非数字）。
    pub raw: String,
}

impl LimitDraft {
    /// 从视图当前 `limit` 初始化草稿（`Some(n)` → `"n"`，`None` → 空串）。
    pub fn from_view(limit: Option<usize>) -> Self {
        Self {
            raw: limit.map(|limit| limit.to_string()).unwrap_or_default(),
        }
    }

    /// 校验并返回归一化上限：空 = `None`（不限制）；非数字 / 0 / 超过上限报错。
    pub fn validate(&self) -> Result<Option<usize>, ViewManageError> {
        let raw = self.raw.trim();
        if raw.is_empty() {
            return Ok(None);
        }
        let limit = raw
            .parse::<usize>()
            .map_err(|_| ViewManageError::InvalidLimit {
                raw: raw.to_owned(),
            })?;
        if limit == 0 {
            return Err(ViewManageError::ZeroLimit);
        }
        if limit > MAX_VIEW_LIMIT {
            return Err(ViewManageError::LimitTooLarge { limit });
        }
        Ok(Some(limit))
    }
}

/// 视图配置弹窗的完整草稿：`groupBy` / `summaries` / `limit`。
///
/// [`ViewConfigDraft::from_view`] 用视图当前值初始化；[`ViewConfigDraft::is_dirty`] 按各
/// 草稿的**归一化口径**与视图当前值比较：
///
/// - 空分组 / 空汇总 / 空上限与视图的 `None`/空映射相等，因此「清空已有字段」判为有改动；
/// - 非法输入（如 `limit` 填 `abc`、汇总值为空白）一律视为有改动——用户确实动了草稿，
///   不能当作「未修改」把输入悄悄丢掉。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewConfigDraft {
    /// 分组草稿。
    pub group_by: GroupByDraft,
    /// 汇总草稿。
    pub summaries: SummariesDraft,
    /// 行数上限草稿。
    pub limit: LimitDraft,
}

impl ViewConfigDraft {
    /// 从视图当前配置初始化草稿。
    pub fn from_view(view: &BaseView) -> Self {
        Self {
            group_by: GroupByDraft::from_view(view.group_by.as_ref()),
            summaries: SummariesDraft::from_map(&view.summaries),
            limit: LimitDraft::from_view(view.limit),
        }
    }

    /// 草稿与视图当前配置是否有差异（按 `validate` 的归一化口径；非法输入算有改动）。
    pub fn is_dirty(&self, view: &BaseView) -> bool {
        if self.group_by.normalized() != view.group_by {
            return true;
        }
        let summaries_match = match self.summaries.validate() {
            Ok(summaries) => summaries == view.summaries,
            Err(_) => false,
        };
        if !summaries_match {
            return true;
        }
        match self.limit.validate() {
            Ok(limit) => limit != view.limit,
            Err(_) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GroupByDraft, LimitDraft, SummariesDraft, ViewConfigDraft, ViewManageDialog,
        ViewManageError, ViewManageKind, ViewTypeOption, MAX_VIEW_LIMIT, MAX_VIEW_NAME_CHARS,
    };
    use menghunote_bases_query::{
        BaseView, ByteSpan, GroupBy, SortDirection, ViewFieldSpans, ViewType,
    };
    use std::collections::BTreeMap;

    /// 构造一个最小视图（仅测试用；`name: None` 表示无名视图）。
    fn view_named(name: Option<&str>) -> BaseView {
        BaseView {
            view_type: ViewType::Table,
            name: name.map(str::to_owned),
            limit: None,
            group_by: None,
            group_order: Vec::new(),
            order: vec!["file.name".to_owned()],
            sort: Vec::new(),
            summaries: BTreeMap::new(),
            filters: None,
            span: ByteSpan::default(),
            item_span: ByteSpan::default(),
            indent: 0,
            field_spans: ViewFieldSpans::default(),
        }
    }

    /// 按名称批量造视图。
    fn named_views(names: &[&str]) -> Vec<BaseView> {
        names.iter().map(|name| view_named(Some(name))).collect()
    }

    /// 三个配置字段都非空的视图（`groupBy` + `summaries` + `limit`）。
    fn configured_view() -> BaseView {
        let mut view = view_named(Some("配置"));
        view.group_by = Some(GroupBy {
            property: "note.status".to_owned(),
            direction: SortDirection::Desc,
        });
        view.summaries
            .insert("file.size".to_owned(), "Sum".to_owned());
        view.limit = Some(25);
        view
    }

    // ---- ViewManageDialog：生命周期 ----

    /// 新建弹窗默认关闭，保留动作与目标下标，类型默认表格。
    #[test]
    fn dialog_starts_closed_with_kind_and_index() {
        let dialog = ViewManageDialog::new(ViewManageKind::Rename, Some(2));
        assert!(!dialog.is_open());
        assert_eq!(dialog.kind(), ViewManageKind::Rename);
        assert_eq!(dialog.selected_index, Some(2));
        assert_eq!(dialog.selected_type, ViewType::Table);
        assert!(dialog.draft_name.is_empty());

        let new = ViewManageDialog::new(ViewManageKind::New, None);
        assert_eq!(new.selected_index, None);
        assert!(new.kind().uses_name());
        assert!(!new.kind().needs_view_index());
    }

    /// open/close 只切换可见性，不丢草稿。
    #[test]
    fn open_and_close_keep_draft() {
        let mut dialog = ViewManageDialog::new(ViewManageKind::New, None);
        dialog.open();
        assert!(dialog.is_open());
        dialog.draft_name = "新视图".to_owned();
        dialog.close();
        assert!(!dialog.is_open());
        assert_eq!(dialog.draft_name, "新视图");
    }

    // ---- ViewManageDialog：名称校验 ----

    /// 空名与纯空白名都拒绝。
    #[test]
    fn validate_rejects_empty_and_whitespace_name() {
        let existing = named_views(&["表格"]);
        let mut dialog = ViewManageDialog::new(ViewManageKind::New, None);
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::New),
            Err(ViewManageError::EmptyName)
        );
        dialog.draft_name = "   ".to_owned();
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::New),
            Err(ViewManageError::EmptyName)
        );
        dialog.draft_name = "\t\n ".to_owned();
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::New),
            Err(ViewManageError::EmptyName)
        );
    }

    /// 长度按字符数（不是字节数）：80 个中文字符通过，81 个报错。
    #[test]
    fn validate_name_length_counts_characters() {
        let existing = named_views(&["旧视图"]);
        let mut dialog = ViewManageDialog::new(ViewManageKind::New, None);
        dialog.draft_name = "名".repeat(MAX_VIEW_NAME_CHARS);
        assert_eq!(dialog.validate(&existing, ViewManageKind::New), Ok(()));
        dialog.draft_name = "名".repeat(MAX_VIEW_NAME_CHARS + 1);
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::New),
            Err(ViewManageError::NameTooLong {
                len: MAX_VIEW_NAME_CHARS + 1
            })
        );
    }

    /// 与现有视图重名（trim 后大小写不敏感）拒绝；无名视图不参与去重。
    #[test]
    fn validate_rejects_duplicate_name_case_insensitively() {
        let existing = named_views(&["Books", "Notes"]);
        let mut dialog = ViewManageDialog::new(ViewManageKind::New, None);
        dialog.draft_name = " books ".to_owned();
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::New),
            Err(ViewManageError::DuplicateName {
                name: "Books".to_owned()
            })
        );

        // 无名视图不占用名称，不会误报重名。
        let unnamed = vec![view_named(None)];
        dialog.draft_name = "任意".to_owned();
        assert_eq!(dialog.validate(&unnamed, ViewManageKind::New), Ok(()));
    }

    /// Rename 排除自身（改大小写/加空白不算重名），但仍会与其它视图重名。
    #[test]
    fn validate_rename_excludes_self_but_rejects_other_view() {
        let existing = named_views(&["Books", "Notes"]);
        let mut dialog = ViewManageDialog::new(ViewManageKind::Rename, Some(0));
        dialog.draft_name = " books ".to_owned();
        assert_eq!(dialog.validate(&existing, ViewManageKind::Rename), Ok(()));
        dialog.draft_name = "NOTES".to_owned();
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::Rename),
            Err(ViewManageError::DuplicateName {
                name: "Notes".to_owned()
            })
        );
    }

    /// Rename 需要合法下标：缺失与越界分别报错。
    #[test]
    fn validate_rename_requires_in_bounds_index() {
        let existing = named_views(&["A", "B"]);
        let mut dialog = ViewManageDialog::new(ViewManageKind::Rename, None);
        dialog.draft_name = "C".to_owned();
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::Rename),
            Err(ViewManageError::MissingViewIndex)
        );
        dialog.selected_index = Some(2);
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::Rename),
            Err(ViewManageError::ViewIndexOutOfBounds { index: 2, len: 2 })
        );
    }

    // ---- ViewManageDialog：删除与其它动作 ----

    /// 只剩一个视图（或一个都没有）时不允许删除。
    #[test]
    fn validate_delete_rejects_last_remaining_view() {
        let only = named_views(&["唯一"]);
        let dialog = ViewManageDialog::new(ViewManageKind::Delete, Some(0));
        assert_eq!(
            dialog.validate(&only, ViewManageKind::Delete),
            Err(ViewManageError::LastView)
        );
        let empty: Vec<BaseView> = Vec::new();
        assert_eq!(
            dialog.validate(&empty, ViewManageKind::Delete),
            Err(ViewManageError::LastView)
        );
    }

    /// 多个视图时删除仍要求合法目标下标。
    #[test]
    fn validate_delete_requires_valid_index() {
        let existing = named_views(&["A", "B"]);
        let mut dialog = ViewManageDialog::new(ViewManageKind::Delete, None);
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::Delete),
            Err(ViewManageError::MissingViewIndex)
        );
        dialog.selected_index = Some(9);
        assert_eq!(
            dialog.validate(&existing, ViewManageKind::Delete),
            Err(ViewManageError::ViewIndexOutOfBounds { index: 9, len: 2 })
        );
        dialog.selected_index = Some(1);
        assert_eq!(dialog.validate(&existing, ViewManageKind::Delete), Ok(()));
    }

    /// 复制 / 改类型 / 分组 / 汇总 / 上限都需要合法目标下标。
    #[test]
    fn validate_config_kinds_require_existing_view() {
        let existing = named_views(&["A", "B"]);
        let kinds = [
            ViewManageKind::Duplicate,
            ViewManageKind::Type,
            ViewManageKind::GroupBy,
            ViewManageKind::Summaries,
            ViewManageKind::Limit,
        ];
        for kind in kinds {
            assert!(kind.needs_view_index(), "动作 {kind:?} 需要目标下标");
            let mut dialog = ViewManageDialog::new(kind, None);
            assert_eq!(
                dialog.validate(&existing, kind),
                Err(ViewManageError::MissingViewIndex),
                "动作 {kind:?}"
            );
            dialog.selected_index = Some(2);
            assert_eq!(
                dialog.validate(&existing, kind),
                Err(ViewManageError::ViewIndexOutOfBounds { index: 2, len: 2 }),
                "动作 {kind:?}"
            );
            dialog.selected_index = Some(0);
            assert_eq!(dialog.validate(&existing, kind), Ok(()), "动作 {kind:?}");
        }
    }

    /// New 不需要目标下标（即使传了也不参与校验）。
    #[test]
    fn validate_new_ignores_selected_index() {
        let existing = named_views(&["A"]);
        let mut dialog = ViewManageDialog::new(ViewManageKind::New, Some(99));
        dialog.draft_name = "B".to_owned();
        assert_eq!(dialog.validate(&existing, ViewManageKind::New), Ok(()));
    }

    // ---- ViewTypeOption ----

    /// 可选类型顺序与中文标签；map / 未知类型只给标签、不进新建列表。
    #[test]
    fn view_type_option_all_and_labels() {
        assert_eq!(
            ViewTypeOption::ALL,
            [
                ViewType::Table,
                ViewType::Cards,
                ViewType::List,
                ViewType::Kanban
            ]
        );
        let labels: Vec<&str> = ViewTypeOption::ALL
            .iter()
            .map(ViewTypeOption::label)
            .collect();
        assert_eq!(labels, ["表格", "卡片", "列表", "看板"]);
        assert_eq!(ViewTypeOption::label(&ViewType::Map), "地图");
        assert_eq!(
            ViewTypeOption::label(&ViewType::Unknown("custom".to_owned())),
            "未知"
        );
    }

    // ---- GroupByDraft ----

    /// from_view 往返：属性与方向原样恢复。
    #[test]
    fn group_by_draft_from_view_round_trips() {
        let group = GroupBy {
            property: "note.status".to_owned(),
            direction: SortDirection::Desc,
        };
        let draft = GroupByDraft::from_view(Some(&group));
        assert_eq!(draft.property, "note.status");
        assert_eq!(draft.direction, SortDirection::Desc);
        assert_eq!(draft.validate(), Ok(Some(group)));

        let empty = GroupByDraft::from_view(None);
        assert!(empty.property.is_empty());
        assert_eq!(empty.direction, SortDirection::Asc);
        assert_eq!(empty.validate(), Ok(None));
    }

    /// 空/纯空白属性 = 不分组；非空属性去首尾空白，方向保留。
    #[test]
    fn group_by_draft_blank_clears_and_trims() {
        let mut draft = GroupByDraft {
            property: "  ".to_owned(),
            direction: SortDirection::Desc,
        };
        assert_eq!(draft.validate(), Ok(None));
        draft.property = "  note.status  ".to_owned();
        assert_eq!(
            draft.validate(),
            Ok(Some(GroupBy {
                property: "note.status".to_owned(),
                direction: SortDirection::Desc,
            }))
        );
    }

    // ---- SummariesDraft ----

    /// 插入 / 删除 / entries 访问；空映射 = 清空且合法。
    #[test]
    fn summaries_draft_insert_remove_entries() {
        let mut draft = SummariesDraft::new();
        assert_eq!(draft.validate(), Ok(BTreeMap::new()));
        draft.insert("file.size", "Sum");
        draft.insert("note.price", "Average");
        assert_eq!(draft.entries().len(), 2);
        assert_eq!(draft.remove("note.price"), Some("Average".to_owned()));
        assert_eq!(draft.entries().len(), 1);
        assert_eq!(draft.remove("missing"), None);

        let mut expected = BTreeMap::new();
        expected.insert("file.size".to_owned(), "Sum".to_owned());
        assert_eq!(draft.validate(), Ok(expected));
    }

    /// 空白键与空白值分别报错；合法输入按 trim 后的键值返回。
    #[test]
    fn summaries_draft_rejects_blank_key_or_value() {
        let mut draft = SummariesDraft::new();
        draft.insert("   ", "Sum");
        assert_eq!(draft.validate(), Err(ViewManageError::EmptySummaryKey));
        draft.remove("   ");
        draft.insert(" file.size ", "  ");
        assert_eq!(
            draft.validate(),
            Err(ViewManageError::EmptySummaryValue {
                key: "file.size".to_owned()
            })
        );
        draft.insert(" file.size ", " Sum ");
        let mut expected = BTreeMap::new();
        expected.insert("file.size".to_owned(), "Sum".to_owned());
        assert_eq!(draft.validate(), Ok(expected));
    }

    // ---- LimitDraft ----

    /// from_view 与空输入：None ↔ 空串，空白 = 不限制。
    #[test]
    fn limit_draft_from_view_and_empty_input() {
        let some = LimitDraft::from_view(Some(25));
        assert_eq!(some.raw, "25");
        assert_eq!(some.validate(), Ok(Some(25)));

        let none = LimitDraft::from_view(None);
        assert!(none.raw.is_empty());
        assert_eq!(none.validate(), Ok(None));
        assert_eq!(
            LimitDraft {
                raw: "   ".to_owned()
            }
            .validate(),
            Ok(None)
        );
        assert_eq!(
            LimitDraft {
                raw: " 25 ".to_owned()
            }
            .validate(),
            Ok(Some(25))
        );
    }

    /// 0 / 非数字 / 负数 / 小数 / 超上限分别报错；边界 10000 通过。
    #[test]
    fn limit_draft_rejects_zero_non_number_and_over_limit() {
        assert_eq!(
            LimitDraft {
                raw: "0".to_owned()
            }
            .validate(),
            Err(ViewManageError::ZeroLimit)
        );
        for raw in ["abc", "-3", "1.5"] {
            assert_eq!(
                LimitDraft {
                    raw: raw.to_owned()
                }
                .validate(),
                Err(ViewManageError::InvalidLimit {
                    raw: raw.to_owned()
                }),
                "输入 {raw}"
            );
        }
        assert_eq!(
            LimitDraft {
                raw: "10001".to_owned()
            }
            .validate(),
            Err(ViewManageError::LimitTooLarge {
                limit: MAX_VIEW_LIMIT + 1
            })
        );
        assert_eq!(
            LimitDraft {
                raw: MAX_VIEW_LIMIT.to_string()
            }
            .validate(),
            Ok(Some(MAX_VIEW_LIMIT))
        );
        // 数字超出 usize 范围也按非法输入处理（不 panic）。
        assert_eq!(
            LimitDraft {
                raw: "99999999999999999999999999".to_owned()
            }
            .validate(),
            Err(ViewManageError::InvalidLimit {
                raw: "99999999999999999999999999".to_owned()
            })
        );
    }

    // ---- ViewConfigDraft ----

    /// 从视图原样构造的草稿不是 dirty。
    #[test]
    fn view_config_draft_from_view_is_clean() {
        let view = configured_view();
        let draft = ViewConfigDraft::from_view(&view);
        assert_eq!(draft.group_by.property, "note.status");
        assert_eq!(draft.group_by.direction, SortDirection::Desc);
        assert_eq!(draft.limit.raw, "25");
        assert_eq!(
            draft
                .summaries
                .entries()
                .get("file.size")
                .map(String::as_str),
            Some("Sum")
        );
        assert!(!draft.is_dirty(&view));
    }

    /// 三个字段各自改动都会让 is_dirty 为真；改回原值恢复干净。
    #[test]
    fn view_config_draft_detects_changes() {
        let view = configured_view();
        let mut draft = ViewConfigDraft::from_view(&view);
        draft.limit.raw = "10".to_owned();
        assert!(draft.is_dirty(&view));
        draft.limit.raw = "25".to_owned();
        assert!(!draft.is_dirty(&view));

        draft.group_by.direction = SortDirection::Asc;
        assert!(draft.is_dirty(&view));
        draft.group_by.direction = SortDirection::Desc;
        assert!(!draft.is_dirty(&view));

        draft.summaries.insert("note.price", "Average");
        assert!(draft.is_dirty(&view));
    }

    /// 非法输入算有改动（不能当「未修改」被静默丢弃）。
    #[test]
    fn view_config_draft_invalid_drafts_count_as_dirty() {
        let view = configured_view();
        let mut draft = ViewConfigDraft::from_view(&view);
        draft.limit.raw = "abc".to_owned();
        assert!(draft.is_dirty(&view));

        let mut draft = ViewConfigDraft::from_view(&view);
        draft.summaries.insert("file.size", "   ");
        assert!(draft.is_dirty(&view));

        let mut draft = ViewConfigDraft::from_view(&view);
        draft.summaries.insert("   ", "Sum");
        assert!(draft.is_dirty(&view));
    }

    /// 清空已有配置（分组 / 汇总 / 上限）判为有改动。
    #[test]
    fn view_config_draft_cleared_fields_are_dirty() {
        let view = configured_view();
        let mut draft = ViewConfigDraft::from_view(&view);
        draft.group_by.property.clear();
        assert!(draft.is_dirty(&view));

        let mut draft = ViewConfigDraft::from_view(&view);
        draft.summaries = SummariesDraft::new();
        assert!(draft.is_dirty(&view));

        let mut draft = ViewConfigDraft::from_view(&view);
        draft.limit.raw.clear();
        assert!(draft.is_dirty(&view));
    }

    /// 无配置的空视图：空草稿不是 dirty。
    #[test]
    fn view_config_draft_empty_view_is_clean() {
        let view = view_named(None);
        let draft = ViewConfigDraft::from_view(&view);
        assert_eq!(draft.group_by.validate(), Ok(None));
        assert_eq!(draft.limit.validate(), Ok(None));
        assert!(draft.summaries.entries().is_empty());
        assert!(!draft.is_dirty(&view));
    }

    // ---- ViewManageError ----

    /// 错误消息是中文、带具体值，且实现 std::error::Error。
    #[test]
    fn error_messages_are_chinese_and_specific() {
        assert!(ViewManageError::EmptyName.to_string().contains("视图名"));
        assert!(ViewManageError::NameTooLong { len: 81 }
            .to_string()
            .contains("81"));
        assert!(ViewManageError::DuplicateName {
            name: "Books".to_owned()
        }
        .to_string()
        .contains("Books"));
        assert!(ViewManageError::LastView.to_string().contains("最后一个"));
        assert!(ViewManageError::MissingViewIndex
            .to_string()
            .contains("目标视图"));
        assert!(ViewManageError::ViewIndexOutOfBounds { index: 2, len: 1 }
            .to_string()
            .contains('2'));
        assert!(ViewManageError::EmptySummaryKey
            .to_string()
            .contains("汇总"));
        assert!(ViewManageError::EmptySummaryValue {
            key: "file.size".to_owned()
        }
        .to_string()
        .contains("file.size"));
        assert!(ViewManageError::InvalidLimit {
            raw: "abc".to_owned()
        }
        .to_string()
        .contains("abc"));
        assert!(ViewManageError::ZeroLimit.to_string().contains('0'));
        assert!(ViewManageError::LimitTooLarge { limit: 10001 }
            .to_string()
            .contains("10000"));

        let error: Box<dyn std::error::Error> = Box::new(ViewManageError::EmptyName);
        assert!(!error.to_string().is_empty());
    }

    /// 动作的中文名与稳定 id 完整覆盖 8 种动作（UI 菜单/selector 用）。
    #[test]
    fn kind_labels_and_ids_are_stable() {
        let kinds = [
            (ViewManageKind::New, "新建视图", "new"),
            (ViewManageKind::Rename, "重命名视图", "rename"),
            (ViewManageKind::Duplicate, "复制视图", "duplicate"),
            (ViewManageKind::Delete, "删除视图", "delete"),
            (ViewManageKind::Type, "视图类型", "type"),
            (ViewManageKind::GroupBy, "分组", "group-by"),
            (ViewManageKind::Summaries, "汇总", "summaries"),
            (ViewManageKind::Limit, "行数上限", "limit"),
        ];
        for (kind, label, id) in kinds {
            assert_eq!(kind.label(), label, "动作 {kind:?}");
            assert_eq!(kind.id(), id, "动作 {kind:?}");
        }
    }
}
