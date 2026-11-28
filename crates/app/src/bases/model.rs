//! `.base` 文档模型（M3e，ADR 0027 §6.3-D / §6.3-B）：纯 Rust 状态机，**不依赖 GPUI**。
//!
//! # 职责
//!
//! 把「`.base` 源码 + 全量笔记视图」收拢成一个可单测的文档状态：
//!
//! - **配置解析**：`parse_base_config` 的结果保存为 `Result`——解析失败**不丢内容**，
//!   由 UI 进源码视图 + 顶部错误条（[`BaseDocument::error`] 带消息与字节区间）；
//! - **table 构建**：按当前视图调用 `build_table`；`views` 为空时没有表格（空态），
//!   `map` / 未知 type 走 `table.unsupported` 空态；
//! - **视图切换**：`switch_view` 换下标并重建 table；越界返回 `false` 且不改状态；
//! - **排序循环**：`cycle_sort` 实现表头点击的 `ASC → DESC → 无` 三态，其它排序键保持原顺序；
//! - **筛选语句**：`filter_statements` / `filter_node_from_statements` 在「`and` 列表」
//!   与「语句列表」之间互转；非 `and` 形态（`or` / `not` / 嵌套）只读（返回 `None`）；
//! - **写回**：`plan_sort` / `plan_filters` 产出最小文本区间替换计划
//!   （`plan_view_change`），`preview_writeback` 走 `apply_edit` + `verify_round_trip`
//!   门禁（只读，不改文档），`commit_writeback` 重新解析后替换状态。
//!
//! # 与 bases-query 的边界
//!
//! 本模块**不重复求值语义**：filters / 公式 / 单元格 / 汇总全部由 `menghunote-bases-query`
//! 的 `table` / `filters` 模块求值；写回也只调用 `writeback` 的纯文本计划，不自己拼 YAML。
//! 这里只做**状态编排**：何时解析、何时重建、把哪个视图与 `this` 传给引擎。
//!
//! # kanban
//!
//! kanban 与 table 复用同一份查询结果（[`TableResult`] 的 `groups`/`rows`），
//! UI 按 `groupBy` 渲染列、卡片可拖动改变分组（2026-11-24 用户裁定）。
//!
//! # 并发：正文快照校验由调用方比较
//!
//! 本模块只**保存**最近一次 `load` / `commit_writeback` 的 `body_seq`（durable 水位，
//! 仅诊断）并提供 [`BaseDocument::body_seq`]；**不持锁、不感知事务**。写回前由调用方
//! （shell）比较 [`BaseDocument::source`] 与当前正文是否**逐字节一致**：不一致就丢弃
//! 计划、重新 `load` 后重试（§3.7 目标 2 同一条路径）。不能用 `body_seq`（异步落盘
//! 水位）做该判断——写回成功后它仍是旧值，会把下一次修改误判成外部冲突。
//! 本模块不负责重算区间与冲突提示。
//!
//! # 模式
//!
//! [`BaseMode::Table`]（默认，渲染表格）与 [`BaseMode::Source`]（普通源码编辑器 +
//! 顶部「表格视图」返回）。解析失败时 UI 应强制源码视图 + 错误条。

use menghunote_bases_core::context::{Clock, NoteView, Rng};
use menghunote_bases_query::{
    apply_edit, build_table, parse_base_config, plan_view_change, plan_view_doc_change,
    verify_round_trip, verify_view_doc_round_trip, BaseConfig, BaseView, ByteSpan, ConfigError,
    ConfigWarning, FilterNode, NotesView, SortDirection, SortSpec, TableResult, ViewChange,
    ViewDocChange, ViewType, WriteBackError, WriteBackPlan,
};

/// 文档模式（§6.3-D：默认表格视图，可切到源码视图）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BaseMode {
    /// 表格视图（默认）：渲染 `table` 结果 + 顶部工具条。
    #[default]
    Table,
    /// 源码视图：普通编辑器 + 顶部「表格视图」返回。
    Source,
}

/// `.base` 文档状态机（纯 Rust，无 GPUI）。
#[derive(Debug)]
pub struct BaseDocument {
    /// 正文源码（只读打开不重写；写回只走目标字段最小替换）。
    source: String,
    /// 全量笔记视图（table 行源）。
    notes: NotesView,
    /// `this` 上下文（`.base` 文档自身；`None` 时 `this.*` 落错误态）。
    this_note: Option<NoteView>,
    /// 加载时的 durable 水位（仅诊断；写回校验以 [`Self::source`] 为准）。
    body_seq: u64,
    /// 当前视图下标（越界夹 0）。
    view_index: usize,
    /// 文档模式。
    mode: BaseMode,
    /// 配置解析结果（错误态保留消息与 span）。
    parsed: Result<BaseConfig, ConfigError>,
    /// 配置警告（`and` / `or` / `not` 并存等）。
    warnings: Vec<ConfigWarning>,
    /// 当前视图的 table 结果（空 views / 解析失败时为 `None`；kanban 也构建）。
    table: Option<TableResult>,
}

impl BaseDocument {
    /// 从源码 + 笔记视图装配文档（首次打开 / 重新加载）。
    ///
    /// 语义（§6.3-D）：
    /// - 解析失败 → `parsed = Err`、`table = None`（源码视图 + 错误条由 UI 负责）；
    /// - `views` 为空 → `table = None`（空态）；
    /// - `view_index` 越界 → 夹到 0；
    /// - 有视图 → `build_table`（kanban 也构建，`map` / 未知 type 返回 `unsupported` 空表）。
    #[must_use]
    pub fn load(
        source: String,
        notes: NotesView,
        this_note: Option<NoteView>,
        body_seq: u64,
        view_index: usize,
        clock: &dyn Clock,
        rng: &mut dyn Rng,
    ) -> Self {
        let mut document = Self {
            source,
            notes,
            this_note,
            body_seq,
            view_index,
            mode: BaseMode::default(),
            parsed: Ok(BaseConfig::default()),
            warnings: Vec::new(),
            table: None,
        };
        document.rebuild(clock, rng);
        document
    }

    /// 整体重载源码（新源码 + 新 `body_seq`），保留 [`BaseMode`] 与视图下标（越界夹 0）。
    pub fn replace_source(
        &mut self,
        source: String,
        body_seq: u64,
        clock: &dyn Clock,
        rng: &mut dyn Rng,
    ) {
        self.source = source;
        self.body_seq = body_seq;
        self.rebuild(clock, rng);
    }

    /// 切换视图；越界 / 无视图返回 `false` 且不改状态。
    pub fn switch_view(&mut self, index: usize, clock: &dyn Clock, rng: &mut dyn Rng) -> bool {
        let view_count = match &self.parsed {
            Ok(config) => config.views.len(),
            Err(_) => 0,
        };
        if index >= view_count {
            return false;
        }
        self.view_index = index;
        self.table = self.build_current_table(clock, rng);
        true
    }

    /// 设置文档模式（表格 / 源码）。
    pub fn set_mode(&mut self, mode: BaseMode) {
        self.mode = mode;
    }

    /// 当前文档模式。
    #[must_use]
    pub fn mode(&self) -> BaseMode {
        self.mode
    }

    /// 正文源码。
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// 加载时的 durable 水位（仅诊断；写回校验以 [`Self::source`] 为准）。
    #[must_use]
    pub fn body_seq(&self) -> u64 {
        self.body_seq
    }

    /// 全量笔记视图（table 行源）。
    #[must_use]
    pub fn notes(&self) -> &NotesView {
        &self.notes
    }

    /// `this` 上下文（`.base` 文档自身）。
    #[must_use]
    pub fn this_note(&self) -> Option<&NoteView> {
        self.this_note.as_ref()
    }

    /// 已解析配置（解析失败为 `None`）。
    #[must_use]
    pub fn config(&self) -> Option<&BaseConfig> {
        self.parsed.as_ref().ok()
    }

    /// 配置错误（成功为 `None`）。
    #[must_use]
    pub fn error(&self) -> Option<&ConfigError> {
        self.parsed.as_ref().err()
    }

    /// 配置警告（`and` / `or` / `not` 并存等）。
    #[must_use]
    pub fn warnings(&self) -> &[ConfigWarning] {
        &self.warnings
    }

    /// 当前视图的 table 结果（空 views / 解析失败为 `None`）。
    #[must_use]
    pub fn table(&self) -> Option<&TableResult> {
        self.table.as_ref()
    }

    /// 当前视图（无 views / 解析失败为 `None`）。
    #[must_use]
    pub fn view(&self) -> Option<&BaseView> {
        self.parsed.as_ref().ok()?.views.get(self.view_index)
    }

    /// 全部视图（解析失败为空切片）。
    #[must_use]
    pub fn views(&self) -> &[BaseView] {
        match &self.parsed {
            Ok(config) => &config.views,
            Err(_) => &[],
        }
    }

    /// 当前视图下标。
    #[must_use]
    pub fn view_index(&self) -> usize {
        self.view_index
    }

    /// 当前视图是否为 kanban。
    #[must_use]
    pub fn is_kanban(&self) -> bool {
        self.view()
            .is_some_and(|view| view.view_type == ViewType::Kanban)
    }

    /// 当前视图的排序项（无视图时为空切片）。
    #[must_use]
    pub fn sort_specs(&self) -> &[SortSpec] {
        match self.view() {
            Some(view) => view.sort.as_slice(),
            None => &[],
        }
    }

    /// 表头点击排序的三态循环：无该属性 → `[ASC]`；`ASC` → `[DESC]`；`DESC` → 移除。
    ///
    /// 其它排序键保持原顺序；无配置 / 无视图时返回 `None`（不可写回）。
    #[must_use]
    pub fn cycle_sort(&self, property: &str) -> Option<Vec<SortSpec>> {
        let view = self.view()?;
        let mut sort = view.sort.clone();
        match sort.iter().position(|spec| spec.property == property) {
            None => Some(vec![SortSpec {
                property: property.to_owned(),
                direction: SortDirection::Asc,
            }]),
            Some(index) => {
                match sort[index].direction {
                    SortDirection::Asc => sort[index].direction = SortDirection::Desc,
                    SortDirection::Desc => {
                        sort.remove(index);
                    }
                }
                Some(sort)
            }
        }
    }

    /// 计算 `sort` 字段的写回计划（纯文本，不落盘、不改文档）。
    ///
    /// # Errors
    /// 无已解析配置 / 无视图（不可写回）或引擎拒绝（区间非法 / 序列化超限）时返回
    /// [`WriteBackError`]。
    pub fn plan_sort(&self, sort: Vec<SortSpec>) -> Result<WriteBackPlan, WriteBackError> {
        let config = self.writable_config()?;
        plan_view_change(
            config,
            self.view_index,
            &ViewChange::Sort(sort),
            &self.source,
        )
    }

    /// 计算 `filters` 字段的写回计划（`None` = 删除该字段）。
    ///
    /// # Errors
    /// 同 [`Self::plan_sort`]。
    pub fn plan_filters(
        &self,
        filters: Option<FilterNode>,
    ) -> Result<WriteBackPlan, WriteBackError> {
        let config = self.writable_config()?;
        plan_view_change(
            config,
            self.view_index,
            &ViewChange::Filters(filters),
            &self.source,
        )
    }

    /// 列顺序写回计划（`order`，§6.3-B）。
    ///
    /// # Errors
    /// 无 config / 无当前视图 / 写回计划失败时返回 [`WriteBackError`]。
    pub fn plan_order(&self, order: Vec<String>) -> Result<WriteBackPlan, WriteBackError> {
        let config = self.writable_config()?;
        plan_view_change(
            config,
            self.view_index,
            &ViewChange::Order(order),
            &self.source,
        )
    }

    /// 计算视图管理 / 配置字段的结构化写回计划（`ViewDocChange`）。
    ///
    /// # Errors
    /// 同 [`Self::plan_sort`]；结构性操作（新增/删除/复制）在 flow-style 视图或空
    /// `views:` 键上会被明确拒绝。
    pub fn plan_view_doc(&self, change: &ViewDocChange) -> Result<WriteBackPlan, WriteBackError> {
        let config = self.writable_config()?;
        plan_view_doc_change(config, change, &self.source)
    }

    /// 预览视图管理写回结果（只读）：`apply_edit` + `verify_view_doc_round_trip` 门禁。
    ///
    /// # Errors
    /// 编辑区间非法、写回后无法重新解析、视图数量/字段语义不符、区间外字节被改动。
    pub fn preview_view_doc_writeback(
        &self,
        plan: &WriteBackPlan,
        change: &ViewDocChange,
    ) -> Result<String, WriteBackError> {
        let preview = apply_edit(&self.source, &plan.edit)?;
        verify_view_doc_round_trip(&self.source, &preview, &plan.edit, change)?;
        Ok(preview)
    }

    /// 预览写回结果（只读，不修改文档）：`apply_edit` + `verify_round_trip` 门禁。
    ///
    /// # Errors
    /// 编辑区间非法 / 写回后无法重新解析 / 目标字段语义不符 / 区间外字节被改动时返回
    /// [`WriteBackError`]。
    pub fn preview_writeback(
        &self,
        plan: &WriteBackPlan,
        change: &ViewChange,
    ) -> Result<String, WriteBackError> {
        let preview = apply_edit(&self.source, &plan.edit)?;
        verify_round_trip(&self.source, &preview, &plan.edit, change)?;
        Ok(preview)
    }

    /// 提交写回：先 re-parse，成功才替换状态；失败时**保留新源码**（不丢用户文本）并返回错误。
    ///
    /// 保留 [`BaseMode`] 与视图下标（新配置视图变少时越界夹 0）。
    ///
    /// # Errors
    /// 新源码无法解析（YAML 语法 / 顶层不是 mapping / 字段类型不符等）时返回
    /// [`ConfigError`]；此时 `source` / `body_seq` 已更新、`parsed` 置错误态。
    pub fn commit_writeback(
        &mut self,
        new_source: String,
        body_seq: u64,
        clock: &dyn Clock,
        rng: &mut dyn Rng,
    ) -> Result<(), ConfigError> {
        match parse_base_config(&new_source) {
            Ok(parsed) => {
                self.source = new_source;
                self.body_seq = body_seq;
                self.parsed = Ok(parsed.config);
                self.warnings = parsed.warnings;
                self.clamp_view_index();
                self.table = self.build_current_table(clock, rng);
                Ok(())
            }
            Err(error) => {
                // 写回失败也必须保留用户刚编辑的文本（否则一次误操作丢内容）。
                self.source = new_source;
                self.body_seq = body_seq;
                self.parsed = Err(error.clone());
                self.warnings.clear();
                self.table = None;
                Err(error)
            }
        }
    }

    /// 当前视图 `filters` 的语句列表（只读视图用）。
    ///
    /// - 无配置 / 无视图 → `None`（不可写回）；
    /// - `filters` 缺失 → `Some(vec![])`（可追加）；
    /// - `and` 且全部是语句 → `Some(源码列表)`；
    /// - 其它形态（`or` / `not` / 嵌套）→ `None`（只读，UI 显示「编辑源码」）。
    #[must_use]
    pub fn filter_statements(&self) -> Option<Vec<String>> {
        let view = self.view()?;
        match view.filters.as_ref() {
            None => Some(Vec::new()),
            Some(FilterNode::And { items, .. }) => items
                .iter()
                .map(|item| match item {
                    FilterNode::Stmt { source, .. } => Some(source.clone()),
                    _ => None,
                })
                .collect(),
            Some(_) => None,
        }
    }

    /// 语句列表 → `and` 节点（空列表 → `None`，表示删除 `filters`）。
    ///
    /// 语句的 span 在写回时由序列化重新决定，这里统一用 [`ByteSpan::default`]。
    #[must_use]
    pub fn filter_node_from_statements(&self, statements: Vec<String>) -> Option<FilterNode> {
        if statements.is_empty() {
            return None;
        }
        Some(FilterNode::And {
            items: statements
                .into_iter()
                .map(|source| FilterNode::Stmt {
                    source,
                    span: ByteSpan::default(),
                })
                .collect(),
            span: ByteSpan::default(),
        })
    }

    /// 重新解析 `self.source` 并重建 table（`load` / `replace_source` 共用）。
    fn rebuild(&mut self, clock: &dyn Clock, rng: &mut dyn Rng) {
        match parse_base_config(&self.source) {
            Ok(parsed) => {
                self.parsed = Ok(parsed.config);
                self.warnings = parsed.warnings;
                self.clamp_view_index();
                self.table = self.build_current_table(clock, rng);
            }
            Err(error) => {
                // 解析失败：保留源码、清空 table，UI 进源码视图 + 错误条（§6.3-D）。
                self.parsed = Err(error);
                self.warnings.clear();
                self.table = None;
            }
        }
    }

    /// 视图下标越界时夹到 0（空 views 也落到 0）。
    fn clamp_view_index(&mut self) {
        let view_count = match &self.parsed {
            Ok(config) => config.views.len(),
            Err(_) => 0,
        };
        if self.view_index >= view_count {
            self.view_index = 0;
        }
    }

    /// 按当前视图构建 table；空 views / 解析失败 → `None`。
    fn build_current_table(&self, clock: &dyn Clock, rng: &mut dyn Rng) -> Option<TableResult> {
        let config = self.parsed.as_ref().ok()?;
        let _view = config.views.get(self.view_index)?;
        build_table(
            &self.notes,
            config,
            self.view_index,
            self.this_note.as_ref(),
            clock,
            rng,
        )
        .ok()
    }

    /// 写回前置检查：必须有已解析配置与非空视图。
    fn writable_config(&self) -> Result<&BaseConfig, WriteBackError> {
        let config = self.config().ok_or_else(|| WriteBackError {
            message: "当前 `.base` 无法写回：配置解析失败（先修复源码）".to_owned(),
            span: None,
        })?;
        if self.view().is_none() {
            return Err(WriteBackError {
                message: "当前 `.base` 无法写回：`views` 为空（先添加视图）".to_owned(),
                span: None,
            });
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::{BaseDocument, BaseMode};
    use menghunote_bases_core::context::{FixedClock, FixedRng};
    use menghunote_bases_core::NoteLookup;
    use menghunote_bases_query::{
        ByteSpan, FilterNode, NotesView, SortDirection, SortSpec, ViewChange, ViewType,
    };
    use menghunote_storage::{NoteRecordRaw, RawProperty};

    const CLOCK: &str = "2026-11-23T08:00:00+08:00";
    const TODAY: &str = "2026-11-23";

    /// 两个视图（按名称 / 按状态）的 `.base` 源码。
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

    /// 一个 table 视图 + 一个 kanban 视图（切换用）。
    const TABLE_AND_KANBAN: &str = "\
views:
  - type: table
    order:
      - file.name
  - type: kanban
    groupBy:
      property: note.status
";

    fn clock() -> FixedClock {
        FixedClock::new(CLOCK, TODAY)
    }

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

    /// 读取 `spec/fixtures/` 下的夹具（`CARGO_MANIFEST_DIR` 相对路径）。
    fn fixture(relative: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../spec/fixtures")
            .join(relative);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("读取夹具 {} 失败：{error}", path.display()))
    }

    fn load(source: String, notes: NotesView) -> BaseDocument {
        let clock = clock();
        let mut rng = FixedRng;
        BaseDocument::load(source, notes, None, 1, 0, &clock, &mut rng)
    }

    #[test]
    fn loads_table_fixture_with_columns_rows_and_title() {
        let document = load(fixture("views/table.base.yaml"), books());
        assert!(document.error().is_none());
        assert_eq!(document.mode(), BaseMode::Table, "默认表格视图");
        assert_eq!(document.view_index(), 0);
        assert_eq!(document.notes().len(), 3);
        assert!(document.warnings().is_empty());

        let view = document.view().expect("table 夹具必须有视图");
        assert_eq!(view.view_type, ViewType::Table);
        assert_eq!(view.name.as_deref(), Some("Books"));

        let table = document.table().expect("table 视图必须构建表格");
        assert!(table.unsupported.is_none());
        let columns: Vec<&str> = table
            .columns
            .iter()
            .map(|column| column.expr.as_str())
            .collect();
        assert_eq!(
            columns,
            ["file.name", "file.ext", "note.price", "formula.ppu"]
        );
        let titles: Vec<&str> = table.rows.iter().map(|row| row.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Alpha", "Beta"],
            "行源排除 .base 文档并按 file.name 升序"
        );
        assert_eq!(table.rows[0].cells[2].display, "12.5", "note.price 单元格");
        assert_eq!(table.summaries.len(), 1, "summaries 逐项");
    }

    #[test]
    fn empty_views_have_no_table() {
        let document = load("# 空 .base\n".to_owned(), books());
        assert!(document.error().is_none());
        assert!(document.table().is_none(), "views 为空 → 空态");
        assert!(document.view().is_none());
        assert!(document.views().is_empty());
        assert!(document.sort_specs().is_empty());
        assert!(document.filter_statements().is_none(), "无视图不可写回");
        assert!(!document.is_kanban());
    }

    #[test]
    fn parse_error_keeps_source_and_span() {
        let source = "views: 42\n".to_owned();
        let document = load(source.clone(), books());
        let error = document.error().expect("views 非列表必须错误态");
        assert!(error.span.is_some(), "配置错误必须带源码区间");
        assert!(!error.message.is_empty());
        assert_eq!(document.source(), source, "错误态不丢用户文本");
        assert!(document.table().is_none());
        assert!(document.config().is_none());
        assert!(document.views().is_empty());
        assert!(document.warnings().is_empty());
        assert_eq!(document.mode(), BaseMode::Table);
    }

    #[test]
    fn kanban_view_builds_table() {
        let document = load(fixture("views/kanban.base.yaml"), books());
        assert!(document.error().is_none());
        assert!(document.is_kanban(), "kanban 视图");
        assert_eq!(
            document.view().map(|view| &view.view_type),
            Some(&ViewType::Kanban)
        );
        let table = document
            .table()
            .expect("kanban 也构建 table（分组供列渲染）");
        assert!(!table.rows.is_empty());
        assert_eq!(document.views().len(), 1, "配置原样保留");
    }

    #[test]
    fn map_and_unknown_views_are_unsupported() {
        let map = load(fixture("views/map.base.yaml"), books());
        let table = map.table().expect("map 降级为空表");
        assert_eq!(table.unsupported.as_deref(), Some("map"));
        assert!(table.rows.is_empty());
        assert!(table.columns.is_empty());
        assert!(!map.is_kanban());

        let unknown = load(fixture("views/unknown.base.yaml"), books());
        let table = unknown.table().expect("未知 type 降级为空表");
        assert_eq!(table.unsupported.as_deref(), Some("gantt"));
        assert!(table.rows.is_empty());
    }

    #[test]
    fn switch_view_rebuilds_table_and_rejects_out_of_range() {
        let mut document = load(TWO_VIEWS.to_owned(), books());
        let clock = clock();
        let mut rng = FixedRng;
        assert_eq!(
            document.table().expect("初始表格").columns[0].expr,
            "file.name"
        );

        assert!(document.switch_view(1, &clock, &mut rng));
        assert_eq!(document.view_index(), 1);
        assert_eq!(
            document.view().and_then(|view| view.name.as_deref()),
            Some("按状态")
        );
        assert_eq!(
            document.table().expect("切换后表格").columns[0].expr,
            "note.status"
        );

        assert!(!document.switch_view(9, &clock, &mut rng), "越界返回 false");
        assert_eq!(document.view_index(), 1, "越界不改下标");
    }

    #[test]
    fn switch_view_to_kanban_keeps_table() {
        let mut document = load(TABLE_AND_KANBAN.to_owned(), books());
        let clock = clock();
        let mut rng = FixedRng;
        assert!(document.table().is_some());
        assert!(document.switch_view(1, &clock, &mut rng));
        assert!(document.is_kanban());
        assert!(
            document.table().is_some(),
            "切到 kanban 仍构建分组结果（供列/卡片渲染）"
        );
        assert!(document.switch_view(0, &clock, &mut rng));
        assert!(!document.is_kanban());
        assert!(document.table().is_some(), "切回 table 重建");
    }

    #[test]
    fn cycle_sort_three_states_and_preserves_other_keys() {
        let source = "\
views:
  - type: table
    sort:
      - property: note.a
        direction: ASC
      - property: note.b
        direction: DESC
";
        let document = load(source.to_owned(), books());
        assert_eq!(document.sort_specs().len(), 2);

        // ASC → DESC（其它键保持原顺序）。
        let next = document.cycle_sort("note.a").expect("有视图时返回新排序");
        assert_eq!(
            next,
            vec![
                SortSpec {
                    property: "note.a".to_owned(),
                    direction: SortDirection::Desc,
                },
                SortSpec {
                    property: "note.b".to_owned(),
                    direction: SortDirection::Desc,
                },
            ]
        );

        // DESC → 移除（其它键保持原顺序）。
        let removed = document.cycle_sort("note.b").expect("有视图时返回新排序");
        assert_eq!(
            removed,
            vec![SortSpec {
                property: "note.a".to_owned(),
                direction: SortDirection::Asc,
            }]
        );

        // 无该属性 → 单键 ASC。
        let fresh = document.cycle_sort("note.c").expect("有视图时返回新排序");
        assert_eq!(
            fresh,
            vec![SortSpec {
                property: "note.c".to_owned(),
                direction: SortDirection::Asc,
            }]
        );

        // 无配置 → None（不可写回）。
        let broken = load("views: 42\n".to_owned(), books());
        assert!(broken.cycle_sort("note.a").is_none());
    }

    #[test]
    fn plan_sort_preview_and_commit_round_trip() {
        let source = "\
# 书单 📚
views:
  - type: table
    name: \"书单\"
    sort:
      - property: note.price
        direction: ASC
";
        let mut document = load(source.to_owned(), books());
        let next = document.cycle_sort("note.price").expect("有视图");
        assert_eq!(next[0].direction, SortDirection::Desc);

        let plan = document.plan_sort(next.clone()).expect("写回计划必须成功");
        let preview = document
            .preview_writeback(&plan, &ViewChange::Sort(next.clone()))
            .expect("预览必须通过 round-trip 门禁");
        assert_ne!(preview, source);
        assert!(preview.contains("DESC"));
        assert!(
            preview.contains("# 书单 📚"),
            "编辑区间外字节（含中文/emoji 注释）逐字节保留"
        );
        assert_eq!(document.source(), source, "预览不修改文档");
        assert_eq!(document.body_seq(), 1, "预览不改版本号");

        let clock = clock();
        let mut rng = FixedRng;
        document
            .commit_writeback(preview.clone(), 2, &clock, &mut rng)
            .expect("提交必须成功");
        assert_eq!(document.source(), preview);
        assert_eq!(document.body_seq(), 2, "提交更新 body_seq");
        let view = document.view().expect("提交后仍有视图");
        assert_eq!(view.sort.len(), 1);
        assert_eq!(view.sort[0].property, "note.price");
        assert_eq!(view.sort[0].direction, SortDirection::Desc);
        assert!(document.table().is_some(), "提交后重建 table");
    }

    #[test]
    fn plan_filters_add_and_remove_statements() {
        let source = "\
views:
  - type: table
    name: \"筛选\"
";
        let mut document = load(source.to_owned(), books());
        assert_eq!(document.filter_statements(), Some(Vec::new()));

        let statements = vec![
            "file.hasTag(\"book\")".to_owned(),
            "note.price > 2".to_owned(),
        ];
        let node = document
            .filter_node_from_statements(statements.clone())
            .expect("非空语句 → And");
        let plan = document.plan_filters(Some(node.clone())).expect("写回计划");
        let preview = document
            .preview_writeback(&plan, &ViewChange::Filters(Some(node)))
            .expect("预览必须通过门禁");
        let clock = clock();
        let mut rng = FixedRng;
        document
            .commit_writeback(preview, 2, &clock, &mut rng)
            .expect("提交 filters");
        assert_eq!(document.filter_statements(), Some(statements.clone()));
        match document.view().and_then(|view| view.filters.as_ref()) {
            Some(FilterNode::And { items, .. }) => assert_eq!(items.len(), 2),
            other => panic!("期望 And filters，实际 {other:?}"),
        }

        // 删除 filters（None = 删除该字段）。
        let plan = document.plan_filters(None).expect("删除计划");
        let preview = document
            .preview_writeback(&plan, &ViewChange::Filters(None))
            .expect("删除预览必须通过门禁");
        document
            .commit_writeback(preview, 3, &clock, &mut rng)
            .expect("提交删除");
        assert_eq!(document.filter_statements(), Some(Vec::new()));
        assert!(document.view().expect("视图").filters.is_none());
    }

    #[test]
    fn non_and_filters_are_read_only() {
        let source = "\
views:
  - type: table
    filters:
      or:
        - 'file.hasTag(\"a\")'
        - 'note.price > 1'
";
        let document = load(source.to_owned(), books());
        assert!(
            document.filter_statements().is_none(),
            "or 形态只读（UI 显示编辑源码）"
        );

        let nested = "\
views:
  - type: table
    filters:
      and:
        - or:
            - 'file.hasTag(\"a\")'
            - 'note.price > 1'
";
        let document = load(nested.to_owned(), books());
        assert!(
            document.filter_statements().is_none(),
            "and 内含非语句子节点同样只读"
        );
    }

    #[test]
    fn filter_node_from_statements_builds_and_node() {
        let document = load("views:\n  - type: table\n".to_owned(), books());
        assert!(
            document.filter_node_from_statements(Vec::new()).is_none(),
            "空语句 → None（删除 filters）"
        );
        let node = document
            .filter_node_from_statements(vec!["file.hasTag(\"a\")".to_owned()])
            .expect("非空语句 → And");
        match node {
            FilterNode::And { items, span } => {
                assert_eq!(span, ByteSpan::default());
                assert_eq!(items.len(), 1);
                match &items[0] {
                    FilterNode::Stmt { source, span } => {
                        assert_eq!(source, "file.hasTag(\"a\")");
                        assert_eq!(*span, ByteSpan::default());
                    }
                    other => panic!("期望 Stmt，实际 {other:?}"),
                }
            }
            other => panic!("期望 And，实际 {other:?}"),
        }
    }

    #[test]
    fn body_seq_updates_on_replace_and_commit() {
        let mut document = load("views:\n  - type: table\n".to_owned(), books());
        assert_eq!(document.body_seq(), 1);
        let clock = clock();
        let mut rng = FixedRng;
        document.replace_source("views:\n  - type: table\n".to_owned(), 9, &clock, &mut rng);
        assert_eq!(document.body_seq(), 9);
        document
            .commit_writeback("views:\n  - type: table\n".to_owned(), 11, &clock, &mut rng)
            .expect("合法源码提交成功");
        assert_eq!(document.body_seq(), 11);
    }

    #[test]
    fn replace_source_keeps_mode_and_view_index() {
        let mut document = load(TWO_VIEWS.to_owned(), books());
        let clock = clock();
        let mut rng = FixedRng;
        assert!(document.switch_view(1, &clock, &mut rng));
        document.set_mode(BaseMode::Source);

        document.replace_source(TWO_VIEWS.to_owned(), 7, &clock, &mut rng);
        assert_eq!(document.mode(), BaseMode::Source, "重载保留 mode");
        assert_eq!(document.view_index(), 1, "重载保留视图下标");
        assert_eq!(document.body_seq(), 7);
        assert!(document.table().is_some());

        // 新配置视图变少 → 越界夹 0。
        document.replace_source("views:\n  - type: table\n".to_owned(), 8, &clock, &mut rng);
        assert_eq!(document.view_index(), 0);
        assert_eq!(document.mode(), BaseMode::Source);
    }

    #[test]
    fn this_note_is_injected_into_table() {
        let source = "\
views:
  - type: table
    order:
      - file.name
      - this.path
";
        let notes = books();
        let this_note = notes.note_by_id("base").expect("base 笔记必须存在");
        let clock = clock();
        let mut rng = FixedRng;
        let document = BaseDocument::load(
            source.to_owned(),
            notes,
            Some(this_note),
            1,
            0,
            &clock,
            &mut rng,
        );
        assert!(document.this_note().is_some());
        let table = document.table().expect("table 视图");
        assert_eq!(table.rows.len(), 2, ".base 自身不进行源");
        for row in &table.rows {
            assert_eq!(
                row.cells[1].display, "books/Books.base",
                "this.path 注入 base 文档路径"
            );
        }
    }

    #[test]
    fn load_clamps_out_of_range_view_index() {
        let clock = clock();
        let mut rng = FixedRng;
        let document = BaseDocument::load(
            "views:\n  - type: table\n    order:\n      - file.name\n".to_owned(),
            books(),
            None,
            1,
            9,
            &clock,
            &mut rng,
        );
        assert_eq!(document.view_index(), 0, "越界夹 0");
        assert!(document.table().is_some());
    }

    #[test]
    fn commit_writeback_rejects_invalid_source_without_losing_text() {
        let mut document = load("views:\n  - type: table\n".to_owned(), books());
        let clock = clock();
        let mut rng = FixedRng;
        let broken = "views: [\n".to_owned();
        let error = document
            .commit_writeback(broken.clone(), 5, &clock, &mut rng)
            .expect_err("非法 YAML 必须拒绝");
        assert!(!error.message.is_empty());
        assert_eq!(document.source(), broken, "错误态不丢用户文本");
        assert_eq!(document.body_seq(), 5);
        assert!(document.error().is_some());
        assert!(document.config().is_none());
        assert!(document.table().is_none());
    }

    #[test]
    fn plan_without_config_returns_write_back_error() {
        let document = load("views: 42\n".to_owned(), books());
        let error = document
            .plan_sort(Vec::new())
            .expect_err("解析失败不可写回");
        assert!(
            error.message.contains("配置"),
            "错误消息：{}",
            error.message
        );
        assert!(document.plan_filters(None).is_err());

        let empty = load(String::new(), books());
        let error = empty.plan_sort(Vec::new()).expect_err("空 views 不可写回");
        assert!(
            error.message.contains("views"),
            "错误消息：{}",
            error.message
        );
    }

    #[test]
    fn chinese_and_emoji_source_writeback_keeps_offsets() {
        let source = "\
# 中文注释 😀 emoji
views:
  - type: table
    name: \"📚 书单\"
    sort:
      - property: note.价格
        direction: ASC
    order:
      - file.name
";
        let mut document = load(source.to_owned(), books());
        let next = document.cycle_sort("note.价格").expect("中文属性名可循环");
        let plan = document.plan_sort(next.clone()).expect("写回计划");
        let preview = document
            .preview_writeback(&plan, &ViewChange::Sort(next))
            .expect("中文/emoji 偏移必须通过门禁");
        let clock = clock();
        let mut rng = FixedRng;
        document
            .commit_writeback(preview.clone(), 2, &clock, &mut rng)
            .expect("提交中文源码");
        assert!(preview.starts_with("# 中文注释 😀 emoji\n"));
        assert!(preview.contains("note.价格"));
        assert!(preview.contains("📚 书单"));
        let view = document.view().expect("视图");
        assert_eq!(view.sort[0].property, "note.价格");
        assert_eq!(view.sort[0].direction, SortDirection::Desc);
        assert_eq!(view.order, vec!["file.name".to_owned()]);
    }

    #[test]
    fn mode_round_trip_and_default() {
        assert_eq!(BaseMode::default(), BaseMode::Table);
        let mut document = load(String::new(), books());
        assert_eq!(document.mode(), BaseMode::Table);
        document.set_mode(BaseMode::Source);
        assert_eq!(document.mode(), BaseMode::Source);
        document.set_mode(BaseMode::Table);
        assert_eq!(document.mode(), BaseMode::Table);
    }
}
