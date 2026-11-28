//! table 查询模型（ADR 0027 §8 M3 / §3.9 / §6.3-A）。
//!
//! 职责：把一份 `.base` 配置（[`BaseConfig`]）与全量笔记视图（[`NotesView`]）投影成
//! **只读表格**，流水线固定为
//! 列（`order`）→ 行源（[`NotesView`] 全量笔记，排除 `.base`）→ 公式列（拓扑序）→
//! filters（全局 + 视图 AND）→ 单元格（每列表达式）→ 排序（`sort`）→ 截断（`limit`）→
//! 分组（`groupBy` / `groupOrder`）→ 汇总（`summaries`）。
//! 本模块不读文件、不碰 storage、不写回；视图写回计划在 `writeback`（§6.3-B）。
//!
//! # 与 M2 求值层的关系
//! 单元格、filter 语句、公式列、自定义 summary **全部**走 `menghunote-bases-core` 的
//! [`eval_cell`]：query 只负责**装配上下文**（[`row_bindings`] 注入 `note` / `file` /
//! `formula`；`values` 只注入给 summary）与**决定求值顺序**（[`formula_order`] 拓扑序）。
//! 求值语义（类型规则、错误态、资源预算、`UNVERIFIED` 收口）一律在 core，本模块不复制、
//! 不另立一套真值口径。
//!
//! # 错误隔离（§7「单格失败不炸整表」）
//! 单格 / 单行失败不冒泡整表：
//! - 列表达式返回 `Value::Error` → 该格 `display` 写错误文本 + 一条 `TABLE` 警告，其余列照常；
//! - filter 求值错误 → 该行**排除** + 一条警告，其余行照常；
//! - 排序比较错误 → 该键按 [`Ordering::Equal`] 处理 + 一条警告（不 panic、不中断排序）；
//! - summary 求值错误 → 该汇总格为 `Value::Error` + 一条警告；
//! - 公式列依赖成环 → 整表公式列不求值 + 一条警告（配置级错误，不逐行刷屏）。
//!
//! 只有 `view_index` 越界这类**调用方错误**才返回 [`TableError`]。
//!
//! # 视图降级（§3.9 / §6.3-A）
//! - `map` 与未知 / 插件自定义 type：**保留配置、空态、不崩**——返回空表 +
//!   `unsupported = Some(type 原文)`，调用方据此渲染「该视图类型 v1 不支持」；
//! - `kanban` 与 `table` **同路径**：table **等价渲染**（按 `groupBy` 分组呈现，不做看板
//!   列 / 卡片拖拽）。这是 §6.3-A 的用户裁定，不是遗漏；
//! - `cards` / `list` 同样复用本模块（M4 再补各自的呈现差异）。
//!
//! # 行源排除 `.base`（§3.2 主动差异）
//! 行源是 [`NotesView`] 的全部笔记，但 `doc_kind(title) == DocKind::Base` 的文档**不进入**
//! 行源。判定走 `menghunote_markdown::doc_kind`（**大小写敏感**，数据层不得自行猜后缀），
//! 因此 `Books.base` 排除、`Books.BASE` / `Books.base.md` 仍是普通笔记。
//! 这是**主动的产品决策**（`.base` 是配置文档，不是数据行），不是与 Obsidian 对齐，
//! 必须进 §3.10 已知差异清单。

use std::cmp::Ordering;
use std::collections::BTreeMap;

use menghunote_bases_core::context::{Clock, NoteLookup, NoteView, Rng, ThisRef};
use menghunote_bases_core::eval::display_value;
use menghunote_bases_core::eval_cell;
use menghunote_bases_core::value::Value;
use menghunote_bases_core::value_ops::values_compare;
use menghunote_markdown::doc_kind;
use thiserror::Error;

use crate::bindings::row_bindings;
use crate::config::{
    BaseConfig, BaseView, ByteSpan, ConfigWarning, FilterNode, SortDirection, SortSpec,
};
use crate::context_assembly::{assemble, Assembly};
use crate::filters::{evaluate_combined, EvalCellFilter, FilterEvalError};
use crate::formula_graph::{formula_order, FormulaDecl};
use crate::notes_view::NotesView;

/// 默认列（`order` 为空时，官方默认列 `file.name`）。
const DEFAULT_COLUMN: &str = "file.name";

/// table 视图求值期警告编号（非冻结 `U-xx`：不阻断渲染，UI 需展示）。
const TABLE_WARNING_CODE: &str = "TABLE";

/// 列种类（由 `order` 表达式的根名决定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColumnKind {
    /// `file.*`：文件属性（`file.name` / `file.path` / `file.tags` …）。
    File,
    /// `note.*`：本行 frontmatter 属性。
    Note,
    /// `formula.*`：本 base 的公式列。
    Formula,
    /// 其它根名（`this.*` / 插件自定义 / 未知），保留原文、不猜语义。
    Unknown,
}

/// 一列（`order` 的一项）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// 列表达式原文（`file.name` / `note.price` / `formula.ppu`）。
    pub expr: String,
    /// 列种类。
    pub kind: ColumnKind,
    /// 展示名（去掉 `file.` / `note.` / `formula.` 前缀；未知根名保留原文）。
    pub display_name: String,
}

impl Column {
    /// 由列表达式构造（前缀决定 [`ColumnKind`]，其余部分即展示名）。
    #[must_use]
    pub fn new(expr: impl Into<String>) -> Self {
        let expr = expr.into();
        let (kind, display_name) = split_column_expr(&expr);
        Self {
            expr,
            kind,
            display_name,
        }
    }
}

/// 列表达式 →（种类，展示名）：只认三个官方根前缀，其余保留原文（保守不猜）。
fn split_column_expr(expr: &str) -> (ColumnKind, String) {
    for (prefix, kind) in [
        ("file.", ColumnKind::File),
        ("note.", ColumnKind::Note),
        ("formula.", ColumnKind::Formula),
    ] {
        if let Some(rest) = expr.strip_prefix(prefix) {
            return (kind, rest.to_owned());
        }
    }
    (ColumnKind::Unknown, expr.to_owned())
}

/// 一个单元格：求值值 + 展示文本（错误态也必须有可读文本）。
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// 求值结果（错误态为 `Value::Error`，不冒泡）。
    pub value: Value,
    /// 展示文本（[`display_value`] 口径；错误态写错误文本）。
    pub display: String,
}

/// 表格一行。
#[derive(Debug, Clone, PartialEq)]
pub struct TableRow {
    /// 行所属笔记 ID（单元格编辑写回的目标，§3.7 目标 2）。
    pub note_id: String,
    /// 笔记标题。
    pub title: String,
    /// 相对库根路径。
    pub path: String,
    /// 各列单元格（与 [`TableResult::columns`] 同序）。
    pub cells: Vec<Cell>,
}

/// 一个分组（`groupBy` 的一个取值）。
#[derive(Debug, Clone, PartialEq)]
pub struct TableGroup {
    /// 分组键（`groupBy` 属性的展示文本）。
    pub key: String,
    /// 分组原始值（kanban 拖拽写回用；`Error` / 列表等不可写回的值仍原样保留）。
    pub raw_value: Option<Value>,
    /// 组内行下标（指向 [`TableResult::rows`]，升序）。
    pub row_indices: Vec<usize>,
}

/// 一个汇总单元格（`summaries` 的一项）。
#[derive(Debug, Clone, PartialEq)]
pub struct SummaryCell {
    /// 汇总所属列表达式。
    pub column: String,
    /// 汇总值（无行时 `Null`；求值错误时 `Value::Error`）。
    pub value: Value,
    /// 展示文本。
    pub display: String,
}

/// table 查询结果（只读投影，不含任何 storage 句柄）。
#[derive(Debug, Clone, PartialEq)]
pub struct TableResult {
    /// 列（`order`；为空时默认 `file.name`）。
    pub columns: Vec<Column>,
    /// 行（已过滤、已排序、已截断）。
    pub rows: Vec<TableRow>,
    /// 分组（无 `groupBy` / 空 `groupOrder` 时为空）。
    pub groups: Vec<TableGroup>,
    /// 汇总（`summaries` 逐项）。
    pub summaries: Vec<SummaryCell>,
    /// 求值期警告（`code = "TABLE"`，span 取视图内容区间）。
    pub warnings: Vec<ConfigWarning>,
    /// 未实现视图类型的原文（`map` / 未知 / 插件自定义）；已实现时为 `None`。
    pub unsupported: Option<String>,
}

/// table 查询的调用方错误（只有 `view_index` 越界这类参数错误）。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct TableError {
    /// 错误说明。
    pub message: String,
}

/// 构建一张 table（kanban 走同一路径，§6.3-A）。
///
/// # Errors
/// `view_index` 越界（配置里没有该视图）时返回 [`TableError`]。
/// 单元格 / 行 / 汇总的求值失败**不**返回错误，走 [`TableResult::warnings`]。
pub fn build_table(
    notes: &NotesView,
    config: &BaseConfig,
    view_index: usize,
    this: Option<&NoteView>,
    clock: &dyn Clock,
    rng: &mut dyn Rng,
) -> Result<TableResult, TableError> {
    let view = config.views.get(view_index).ok_or_else(|| TableError {
        message: format!(
            "view_index {view_index} 越界（配置共 {} 个视图）",
            config.views.len()
        ),
    })?;

    // §3.9 / §6.3-A：map 与未知 / 插件自定义 type 保留配置、空态、不崩。
    if !view.view_type.is_implemented() {
        return Ok(TableResult {
            columns: Vec::new(),
            rows: Vec::new(),
            groups: Vec::new(),
            summaries: Vec::new(),
            warnings: Vec::new(),
            unsupported: Some(view.view_type.to_string()),
        });
    }

    let mut warnings: Vec<ConfigWarning> = Vec::new();
    let columns: Vec<Column> = if view.order.is_empty() {
        vec![Column::new(DEFAULT_COLUMN)]
    } else {
        view.order.iter().map(Column::new).collect()
    };

    let mut env = EvalEnv {
        notes,
        this,
        clock,
        rng,
    };
    let mut entries: Vec<RowEntry> = Vec::new();
    let mut cycle_reported = false;

    for note in notes.iter() {
        // §3.2 主动差异：`.base` 配置文档不进入行源（大小写敏感，走唯一判定入口）。
        if doc_kind(&note.title).is_base() {
            continue;
        }

        // 1) 公式列：按依赖拓扑序求值（§3.6），成环则整表不求值。
        let (formulas, cycle) = evaluate_formulas(&mut env, note, config);
        if let Some(cycle) = cycle {
            if !cycle_reported {
                cycle_reported = true;
                warnings.push(table_warning(
                    view.span,
                    format!("公式列依赖成环，本视图公式列不求值：{cycle}"),
                ));
            }
        }

        // 2) filters：全局 + 视图 AND（§3.5）；求值错误 → 该行排除 + 警告。
        match env.eval_filters(
            note,
            &formulas,
            config.filters.as_ref(),
            view.filters.as_ref(),
        ) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(error) => {
                warnings.push(table_warning(
                    view.span,
                    format!(
                        "filter 求值失败，行 `{}` 已排除：{}",
                        note.title, error.message
                    ),
                ));
                continue;
            }
        }

        // 3) 单元格：每列一个表达式；错误态写错误文本 + 警告，不冒泡。
        let mut cells: Vec<Cell> = Vec::with_capacity(columns.len());
        for column in &columns {
            let value = env.eval(note, &formulas, &column.expr);
            let display = match &value {
                Value::Error(error) => {
                    warnings.push(table_warning(
                        view.span,
                        format!(
                            "列 `{}` 求值失败（行 `{}`）：{error}",
                            column.expr, note.title
                        ),
                    ));
                    error.to_string()
                }
                other => cell_display(other),
            };
            cells.push(Cell { value, display });
        }

        // 4) 排序键 / 分组键：与行一起暂存，排序与分组在整表层面做。
        let sort_keys = view
            .sort
            .iter()
            .map(|spec| env.eval(note, &formulas, &spec.property))
            .collect();
        let (group_key, group_value) = match view.group_by.as_ref() {
            Some(group_by) => {
                // 列存在时复用该格（display + 原始值），否则单独求值一次。
                // **不能**对同一表达式求值两次：`random()` 会推进 rng，两次结果不同。
                match columns
                    .iter()
                    .position(|column| column.expr == group_by.property)
                {
                    Some(index) => (
                        Some(cells[index].display.clone()),
                        Some(cells[index].value.clone()),
                    ),
                    None => {
                        let value = env.eval(note, &formulas, &group_by.property);
                        let display = cell_display(&value);
                        (Some(display), Some(value))
                    }
                }
            }
            None => (None, None),
        };

        entries.push(RowEntry {
            row: TableRow {
                note_id: note.note_id.clone(),
                title: note.title.clone(),
                path: note.path.clone(),
                cells,
            },
            sort_keys,
            group_key,
            group_value,
        });
    }

    // 5) 排序：多键稳定排序；比较错误按相等处理 + 警告（不 panic）。
    if !view.sort.is_empty() && entries.len() > 1 {
        entries.sort_by(|left, right| {
            compare_sort_keys(
                &left.sort_keys,
                &right.sort_keys,
                &view.sort,
                view.span,
                &mut warnings,
            )
        });
    }

    // 6) limit：过滤 + 排序后截断（分组与汇总都基于截断后的结果行）。
    if let Some(limit) = view.limit {
        entries.truncate(limit);
    }

    // 7) 分组 / 8) 汇总：都基于「结果行」。
    let groups = build_groups(view, &entries);
    let summaries = build_summaries(&mut env, config, view, &columns, &entries, &mut warnings);
    let rows: Vec<TableRow> = entries.into_iter().map(|entry| entry.row).collect();

    Ok(TableResult {
        columns,
        rows,
        groups,
        summaries,
        warnings,
        unsupported: None,
    })
}

/// 过滤后的一行 + 排序 / 分组键（排序与分组在整表层面做）。
struct RowEntry {
    /// 表格行。
    row: TableRow,
    /// 各 `sort` 项的值（与 `view.sort` 同序）。
    sort_keys: Vec<Value>,
    /// `groupBy` 属性的展示文本（无 `groupBy` 时为 `None`）。
    group_key: Option<String>,
    /// `groupBy` 属性的原始值（无 `groupBy` 时为 `None`）。
    group_value: Option<Value>,
}

/// 一次 `build_table` 内的求值环境（只读上下文 + 可变随机源）。
struct EvalEnv<'a> {
    /// 全量笔记视图（行源 + 跨笔记 lookup）。
    notes: &'a NotesView,
    /// `this` 指向的笔记（§3.8；由调用方按 `ThisRef` 三上下文解析后传入）。
    this: Option<&'a NoteView>,
    /// 时钟（`now()` / `today()`）。
    clock: &'a dyn Clock,
    /// 随机源（`random()` 推进；同一张表内连续）。
    rng: &'a mut dyn Rng,
}

impl EvalEnv<'_> {
    /// 用给定绑定求值一条表达式（`eval_cell` 把一切错误收敛为 `Value::Error`）。
    fn eval_with_bindings(&mut self, bindings: BTreeMap<String, Value>, source: &str) -> Value {
        let mut ctx = assemble(Assembly {
            // `ctx.this` 只是上下文元数据；求值器解析 `this` 标识符走 bindings。
            this: ThisRef::MainView,
            clock: self.clock,
            rng: &mut *self.rng,
            notes: Some(self.notes),
            bindings,
        });
        eval_cell(source, &mut ctx)
    }

    /// 求值一行的单元格 / 排序 / 分组表达式（注入 `note` / `file` / `formula` / `this`）。
    ///
    /// `this` 由调用方按 §3.8 三上下文解析后传入（`None` 时按「保守不猜」落
    /// `UnknownIdent` 错误态，而不是伪造空值）。
    fn eval(&mut self, row: &NoteView, formulas: &BTreeMap<String, Value>, source: &str) -> Value {
        let bindings = row_bindings(row, self.this, formulas);
        self.eval_with_bindings(bindings, source)
    }

    /// 求值一行的 filters（全局 + 视图 AND，§3.5）。
    fn eval_filters(
        &mut self,
        row: &NoteView,
        formulas: &BTreeMap<String, Value>,
        global: Option<&FilterNode>,
        view: Option<&FilterNode>,
    ) -> Result<bool, FilterEvalError> {
        let bindings = row_bindings(row, self.this, formulas);
        let mut ctx = assemble(Assembly {
            // `ctx.this` 只是上下文元数据；求值器解析 `this` 标识符走 bindings。
            this: ThisRef::MainView,
            clock: self.clock,
            rng: &mut *self.rng,
            notes: Some(self.notes),
            bindings,
        });
        let mut filter = EvalCellFilter::new(&mut ctx);
        evaluate_combined(global, view, &mut filter)
    }
}

/// 求一行公式列（§3.6 拓扑序）；返回 `(列名 → 值, 依赖环说明)`。
///
/// 依赖环是**配置级**错误：返回空表 + 环说明，调用方只报一次警告（不逐行刷屏）。
fn evaluate_formulas(
    env: &mut EvalEnv<'_>,
    row: &NoteView,
    config: &BaseConfig,
) -> (BTreeMap<String, Value>, Option<String>) {
    if config.formulas.is_empty() {
        return (BTreeMap::new(), None);
    }
    let decls: Vec<FormulaDecl> = config
        .formulas
        .iter()
        .map(|(column, source)| FormulaDecl {
            reader_note: row.note_id.clone(),
            column: column.clone(),
            source: source.clone(),
        })
        .collect();
    let order = match formula_order(&decls) {
        Ok(order) => order,
        Err(cycle) => return (BTreeMap::new(), Some(cycle.to_string())),
    };
    let mut values: BTreeMap<String, Value> = BTreeMap::new();
    for column in order {
        let Some(source) = config.formulas.get(&column) else {
            continue;
        };
        let value = env.eval(row, &values, source);
        values.insert(column, value);
    }
    (values, None)
}

/// 多键稳定排序比较：逐键 [`values_compare`]，相等看下一键，全部相等返回 `Equal`。
///
/// 比较错误（类型未载明 / NaN / 错误态）按 [`Ordering::Equal`] 处理并记一条警告
/// （同文去重：排序会重复比较同一对键，不刷屏），不中断排序、不 panic。
fn compare_sort_keys(
    left: &[Value],
    right: &[Value],
    sort: &[SortSpec],
    span: ByteSpan,
    warnings: &mut Vec<ConfigWarning>,
) -> Ordering {
    for (index, spec) in sort.iter().enumerate() {
        let (Some(left_value), Some(right_value)) = (left.get(index), right.get(index)) else {
            continue;
        };
        let ordering = match values_compare(left_value, right_value) {
            Ok(ordering) => ordering,
            Err(error) => {
                push_warning_once(
                    warnings,
                    span,
                    format!("排序键 `{}` 比较失败，按相等处理：{error}", spec.property),
                );
                Ordering::Equal
            }
        };
        let ordering = match spec.direction {
            SortDirection::Asc => ordering,
            SortDirection::Desc => ordering.reverse(),
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    Ordering::Equal
}

/// 按 `groupBy` / `groupOrder` 分组（§3.9）。
///
/// - 无 `groupBy` → 空（不分组）；
/// - `groupOrder` 非空 → 只保留列出的组，按该顺序（未列出的组隐藏，但行仍在 `rows`）；
/// - `groupOrder` 存在但为空列表 → 隐藏全部组（官方「只显示列出的组」的边界）；
/// - 无 `groupOrder` → 全部组按 `groupBy.direction` 排序。
fn build_groups(view: &BaseView, entries: &[RowEntry]) -> Vec<TableGroup> {
    let Some(group_by) = view.group_by.as_ref() else {
        return Vec::new();
    };

    // 行序 = 排序后的行序，保证组内下标与 `rows` 对齐且确定。
    let mut keys: Vec<String> = Vec::new();
    let mut buckets: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut raw_values: BTreeMap<String, Option<Value>> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        let key = entry.group_key.clone().unwrap_or_default();
        if let Some(row_indices) = buckets.get_mut(&key) {
            row_indices.push(index);
        } else {
            keys.push(key.clone());
            raw_values.insert(key.clone(), entry.group_value.clone());
            buckets.insert(key, vec![index]);
        }
    }

    if view.group_order.is_empty() {
        // 键存在但为空列表：一个组都不显示（不是「没配置」，不能回退成全部组）。
        if view.field_spans.group_order.is_some() {
            return Vec::new();
        }
        keys.sort();
        if group_by.direction == SortDirection::Desc {
            keys.reverse();
        }
        return keys
            .into_iter()
            .filter_map(|key| {
                buckets.remove(&key).map(|row_indices| TableGroup {
                    key: key.clone(),
                    raw_value: raw_values.remove(&key).flatten(),
                    row_indices,
                })
            })
            .collect();
    }

    view.group_order
        .iter()
        .filter_map(|key| {
            buckets.get(key).map(|row_indices| TableGroup {
                key: key.clone(),
                raw_value: raw_values.get(key).cloned().flatten(),
                row_indices: row_indices.clone(),
            })
        })
        .collect()
}

/// 计算 `summaries`（§3.9）：内置名（`Average` / `Sum` / `Min` / `Max` / `Count` /
/// `Range`，大小写不敏感）直接算，其余按表达式求值。
///
/// 自定义公式的上下文 = 首行 [`row_bindings`]（`note` / `file` / `formula`）+
/// `values`（该列结果行的值列表）；无结果行时直接给 `Null`（不求值）。
fn build_summaries(
    env: &mut EvalEnv<'_>,
    config: &BaseConfig,
    view: &BaseView,
    columns: &[Column],
    entries: &[RowEntry],
    warnings: &mut Vec<ConfigWarning>,
) -> Vec<SummaryCell> {
    if view.summaries.is_empty() {
        return Vec::new();
    }

    // 首行绑定只算一次（自定义 summary 可能读 `note.*` / `formula.*`）。
    let first_row = entries.first().and_then(|entry| {
        let note = env.notes.note_by_id(&entry.row.note_id)?;
        let (formulas, _cycle) = evaluate_formulas(env, &note, config);
        Some((note, formulas))
    });

    let mut summaries: Vec<SummaryCell> = Vec::with_capacity(view.summaries.len());
    for (column_expr, formula) in &view.summaries {
        let Some(index) = columns
            .iter()
            .position(|column| &column.expr == column_expr)
        else {
            warnings.push(table_warning(
                view.span,
                format!("summaries 引用了不在 `order` 中的列 `{column_expr}`，已跳过"),
            ));
            continue;
        };
        let values: Vec<Value> = entries
            .iter()
            .map(|entry| entry.row.cells[index].value.clone())
            .collect();

        let value = if values.is_empty() {
            Value::Null
        } else if let Some(builtin) = builtin_summary(formula, &values) {
            builtin
        } else {
            let mut bindings = match &first_row {
                Some((note, formulas)) => row_bindings(note, env.this, formulas),
                None => BTreeMap::new(),
            };
            bindings.insert("values".to_owned(), Value::checked_list(values));
            let value = env.eval_with_bindings(bindings, formula);
            if let Value::Error(error) = &value {
                warnings.push(table_warning(
                    view.span,
                    format!("summary `{column_expr}` 求值失败：{error}"),
                ));
            }
            value
        };

        summaries.push(SummaryCell {
            column: column_expr.clone(),
            display: cell_display(&value),
            value,
        });
    }
    summaries
}

/// 内置汇总名（大小写不敏感）；非内置名返回 `None`（交表达式求值）。
///
/// 口径：`Count` 数**结果行数**（不挑类型）；其余按数值聚合，非数值（`Null` / 字符串 /
/// 列表 …）不参与，**一个数值都没有 → `Null`**；任一格为错误态时错误态传播
/// （core「Error 参与任何运算都直接传播」口径）。
fn builtin_summary(name: &str, values: &[Value]) -> Option<Value> {
    let kind = name.to_ascii_lowercase();
    if !matches!(
        kind.as_str(),
        "average" | "sum" | "min" | "max" | "count" | "range"
    ) {
        return None;
    }
    if kind == "count" {
        return Some(Value::Number(values.len() as f64));
    }
    if let Some(error) = values.iter().find_map(Value::as_error) {
        return Some(Value::Error(error.clone()));
    }
    let numbers: Vec<f64> = values
        .iter()
        .filter_map(|value| match value {
            Value::Number(number) => Some(*number),
            _ => None,
        })
        .collect();
    if numbers.is_empty() {
        return Some(Value::Null);
    }
    let sum: f64 = numbers.iter().sum();
    let min = numbers.iter().copied().fold(f64::INFINITY, f64::min);
    let max = numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let value = match kind.as_str() {
        "sum" => sum,
        "average" => sum / numbers.len() as f64,
        "min" => min,
        "max" => max,
        _ => max - min, // "range"
    };
    Some(Value::Number(value))
}

/// 单元格 / 汇总的展示文本。
///
/// 优先 M2 [`display_value`]（与 `join` / `toString` 同口径）；其不可转字符串的类型
/// （`Date` / `List` / `File` …）回退为表格可读文本——表格必须为每一格渲染出内容。
fn cell_display(value: &Value) -> String {
    match display_value(value) {
        Ok(text) => text,
        Err(_) => match value {
            Value::Date(date) => date.to_string(),
            Value::DateTime(datetime) => datetime.to_rfc3339(),
            Value::Duration(duration) => duration.text.clone(),
            Value::List(items) => items
                .iter()
                .map(cell_display)
                .collect::<Vec<String>>()
                .join(", "),
            Value::Object(map) => map.keys().cloned().collect::<Vec<String>>().join(", "),
            Value::Link(link) => link.target.clone(),
            Value::File(file) => file.path.clone(),
            Value::Regex(regex) => format!("/{}/{}", regex.pattern, regex.flags),
            Value::Html(html) => html.html.clone(),
            Value::Image(image) => image.path.clone(),
            Value::Icon(icon) => icon.name.clone(),
            Value::Unknown => "unknown".to_owned(),
            Value::Error(error) => error.to_string(),
            // 其余变体 display_value 必然成功，不会走到这里。
            _ => String::new(),
        },
    }
}

/// 构造一条 table 视图警告（`code = "TABLE"`，span 取视图内容区间）。
fn table_warning(span: ByteSpan, message: impl Into<String>) -> ConfigWarning {
    ConfigWarning {
        code: TABLE_WARNING_CODE,
        message: message.into(),
        span,
    }
}

/// 追加一条警告；同文已存在则跳过（排序比较会重复触发同一问题）。
fn push_warning_once(warnings: &mut Vec<ConfigWarning>, span: ByteSpan, message: String) {
    if warnings.iter().any(|warning| warning.message == message) {
        return;
    }
    warnings.push(table_warning(span, message));
}

#[cfg(test)]
mod tests {
    use menghunote_bases_core::context::{FixedClock, NoteLookup};
    use menghunote_bases_core::value::Value;
    use menghunote_storage::{NoteRecordRaw, RawProperty};

    use super::{build_table, ColumnKind, TableError, TableResult};
    use crate::config::{parse_base_config, BaseConfig};
    use crate::context_assembly::fresh_rng;
    use crate::notes_view::NotesView;

    const CLOCK: &str = "2026-11-23T08:00:00+08:00";
    const TODAY: &str = "2026-11-23";

    /// 构造一条 M1 raw 记录（`properties` 为原始 frontmatter 文本，走保守推断）。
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

    /// 三篇书籍笔记（`price` / `age` 用于公式列与汇总）+ 一篇 `.base` 配置文档。
    fn vault() -> NotesView {
        NotesView::from_raw(vec![
            raw(
                "n1",
                "Alpha",
                "books/Alpha",
                &[("status", "\"Done\""), ("price", "10"), ("age", "2")],
            ),
            raw(
                "n2",
                "Beta",
                "books/Beta",
                &[("status", "\"Doing\""), ("price", "30"), ("age", "3")],
            ),
            raw(
                "n3",
                "Gamma",
                "books/Gamma",
                &[("status", "\"Done\""), ("price", "20"), ("age", "4")],
            ),
            raw(
                "b1",
                "Books.base",
                "views/Books.base",
                &[("status", "\"Done\"")],
            ),
        ])
    }

    fn config(source: &str) -> BaseConfig {
        parse_base_config(source)
            .expect("测试用 .base 配置应可解析")
            .config
    }

    /// 用固定时钟 / 固定种子在 [`vault`] 上构建第 0 个视图。
    fn table(source: &str) -> TableResult {
        let notes = vault();
        let config = config(source);
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = fresh_rng(42);
        build_table(&notes, &config, 0, None, &clock, &mut rng).expect("view_index 0 应存在")
    }

    fn titles(result: &TableResult) -> Vec<&str> {
        result.rows.iter().map(|row| row.title.as_str()).collect()
    }

    /// 单列视图 + 单条汇总，返回该汇总值。
    fn summary_value(summary: &str) -> Value {
        let result = table(&format!(
            "views:\n  - type: table\n    order:\n      - note.price\n    summaries:\n      note.price: {summary}\n"
        ));
        assert_eq!(result.summaries.len(), 1, "单条汇总");
        result.summaries[0].value.clone()
    }

    #[test]
    fn columns_carry_kind_and_display_name() {
        let result = table(
            "views:\n  - type: table\n    order:\n      - file.name\n      - note.price\n      - formula.ppu\n      - this.path\n",
        );
        let kinds: Vec<ColumnKind> = result.columns.iter().map(|column| column.kind).collect();
        assert_eq!(
            kinds,
            vec![
                ColumnKind::File,
                ColumnKind::Note,
                ColumnKind::Formula,
                ColumnKind::Unknown
            ]
        );
        let names: Vec<&str> = result
            .columns
            .iter()
            .map(|column| column.display_name.as_str())
            .collect();
        assert_eq!(
            names,
            vec!["name", "price", "ppu", "this.path"],
            "未知根名保留原文"
        );
        assert_eq!(result.columns[0].expr, "file.name");
    }

    #[test]
    fn empty_order_falls_back_to_file_name() {
        let result = table("views:\n  - type: table\n");
        assert_eq!(result.columns.len(), 1);
        assert_eq!(result.columns[0].expr, "file.name");
        assert_eq!(result.columns[0].kind, ColumnKind::File);
        assert_eq!(titles(&result), vec!["Alpha", "Beta", "Gamma"]);
        assert_eq!(result.rows[0].cells[0].display, "Alpha");
    }

    #[test]
    fn filters_exclude_rows_and_combine_with_and() {
        let result = table(
            "filters: 'note.status == \"Done\"'\nviews:\n  - type: table\n    order:\n      - file.name\n    filters: 'note.price > 15'\n",
        );
        assert_eq!(titles(&result), vec!["Gamma"], "全局 + 视图 filters 取 AND");
        assert!(
            result.warnings.is_empty(),
            "正常过滤不应产生警告：{:?}",
            result.warnings
        );
    }

    #[test]
    fn filter_error_excludes_row_without_panicking() {
        let result =
            table("filters: 'missing_ident > 1'\nviews:\n  - type: table\n    order:\n      - file.name\n");
        assert!(result.rows.is_empty(), "filter 求值错误 → 该行排除");
        assert_eq!(result.warnings.len(), 3, "每行一条警告，不 panic");
        assert!(result
            .warnings
            .iter()
            .all(|warning| warning.code == "TABLE" && warning.message.contains("filter")));
    }

    #[test]
    fn sort_is_multi_key_and_direction_aware() {
        let asc = table(
            "views:\n  - type: table\n    order:\n      - file.name\n      - note.status\n    sort:\n      - property: note.status\n        direction: ASC\n      - property: file.name\n        direction: ASC\n",
        );
        assert_eq!(
            titles(&asc),
            vec!["Beta", "Alpha", "Gamma"],
            "Doing 在前，Done 组内按 name 升序"
        );

        let desc = table(
            "views:\n  - type: table\n    order:\n      - file.name\n    sort:\n      - property: note.status\n        direction: DESC\n      - property: file.name\n        direction: DESC\n",
        );
        assert_eq!(titles(&desc), vec!["Gamma", "Alpha", "Beta"], "DESC 多键");
    }

    #[test]
    fn sort_comparison_error_is_isolated() {
        // 缺失属性 → 两侧都是 Null，比较语义未载明 → 按相等处理 + 警告，行数不变。
        let result = table(
            "views:\n  - type: table\n    order:\n      - file.name\n    sort:\n      - property: note.absent\n        direction: ASC\n",
        );
        assert_eq!(result.rows.len(), 3, "比较失败不丢行");
        assert_eq!(
            titles(&result),
            vec!["Alpha", "Beta", "Gamma"],
            "比较失败按 Equal 处理，保持稳定顺序"
        );
        assert!(
            result
                .warnings
                .iter()
                .any(|warning| warning.message.contains("排序键")),
            "比较错误须有警告：{:?}",
            result.warnings
        );
    }

    #[test]
    fn limit_truncates_after_sort() {
        let result = table(
            "views:\n  - type: table\n    limit: 2\n    order:\n      - file.name\n    sort:\n      - property: file.name\n        direction: DESC\n",
        );
        assert_eq!(titles(&result), vec!["Gamma", "Beta"], "先排序再截断");
    }

    #[test]
    fn group_by_respects_group_order() {
        let ordered = table(
            "views:\n  - type: table\n    order:\n      - file.name\n    groupBy:\n      property: note.status\n      direction: ASC\n    groupOrder:\n      - Done\n      - Doing\n",
        );
        assert_eq!(ordered.groups.len(), 2);
        assert_eq!(ordered.groups[0].key, "Done");
        assert_eq!(ordered.groups[0].row_indices, vec![0, 2]);
        assert_eq!(ordered.groups[1].key, "Doing");
        assert_eq!(ordered.groups[1].row_indices, vec![1]);
        assert_eq!(
            ordered.groups[0].raw_value,
            Some(Value::Str("Done".to_owned())),
            "分组保留原始值供 kanban 拖拽写回"
        );
        assert_eq!(
            ordered.groups[1].raw_value,
            Some(Value::Str("Doing".to_owned()))
        );

        let only = table(
            "views:\n  - type: table\n    order:\n      - file.name\n    groupBy:\n      property: note.status\n    groupOrder:\n      - Doing\n",
        );
        assert_eq!(only.groups.len(), 1, "未列出的组隐藏");
        assert_eq!(only.groups[0].key, "Doing");
        assert_eq!(only.rows.len(), 3, "groupOrder 只影响分组呈现，不过滤行");
    }

    #[test]
    fn empty_group_order_hides_all_groups() {
        let result = table(
            "views:\n  - type: table\n    order:\n      - file.name\n    groupBy:\n      property: note.status\n    groupOrder: []\n",
        );
        assert!(result.groups.is_empty(), "空 groupOrder 列表 = 隐藏全部组");
        assert_eq!(result.rows.len(), 3, "隐藏分组不影响行");
    }

    #[test]
    fn group_by_without_group_order_lists_all_groups_sorted() {
        let result = table(
            "views:\n  - type: table\n    order:\n      - file.name\n    groupBy:\n      property: note.status\n      direction: DESC\n",
        );
        let keys: Vec<&str> = result
            .groups
            .iter()
            .map(|group| group.key.as_str())
            .collect();
        assert_eq!(
            keys,
            vec!["Done", "Doing"],
            "无 groupOrder 时按 direction 排序"
        );
    }

    #[test]
    fn no_group_by_means_no_groups() {
        let result = table("views:\n  - type: table\n    order:\n      - file.name\n");
        assert!(result.groups.is_empty());
    }

    #[test]
    fn summaries_builtin_names_are_case_insensitive() {
        assert_eq!(summary_value("Average"), Value::Number(20.0));
        assert_eq!(summary_value("sum"), Value::Number(60.0));
        assert_eq!(summary_value("COUNT"), Value::Number(3.0));
        assert_eq!(summary_value("Min"), Value::Number(10.0));
        assert_eq!(summary_value("Max"), Value::Number(30.0));
        assert_eq!(summary_value("Range"), Value::Number(20.0));
    }

    #[test]
    fn summary_custom_formula_reads_values_binding() {
        let result = table(
            "views:\n  - type: table\n    order:\n      - note.price\n    summaries:\n      note.price: 'values.mean().round(2)'\n",
        );
        assert_eq!(result.summaries.len(), 1);
        assert_eq!(result.summaries[0].value, Value::Number(20.0));
        assert_eq!(result.summaries[0].display, "20");
    }

    #[test]
    fn summary_custom_formula_error_is_isolated() {
        let result = table(
            "views:\n  - type: table\n    order:\n      - note.price\n    summaries:\n      note.price: '((('\n",
        );
        assert_eq!(result.summaries.len(), 1);
        assert!(
            result.summaries[0].value.is_error(),
            "坏 summary 收敛为错误态"
        );
        assert!(
            result
                .warnings
                .iter()
                .any(|warning| warning.message.contains("summary")),
            "坏 summary 须有警告"
        );
    }

    #[test]
    fn summaries_without_rows_are_null() {
        let result = table(
            "filters: 'false'\nviews:\n  - type: table\n    order:\n      - note.price\n    summaries:\n      note.price: Average\n",
        );
        assert!(result.rows.is_empty());
        assert_eq!(result.summaries.len(), 1);
        assert_eq!(result.summaries[0].value, Value::Null, "无行 → Null");
    }

    #[test]
    fn formula_columns_follow_topological_order() {
        let result = table(
            "formulas:\n  ppu: '(formula.total / note.age).toFixed(2)'\n  total: 'note.price * 2'\nviews:\n  - type: table\n    order:\n      - file.name\n      - formula.ppu\n      - formula.total\n",
        );
        // BTreeMap 序是 ppu → total，拓扑序必须反过来先算 total。
        assert_eq!(
            result.rows[0].cells[1].display, "10.00",
            "ppu 读到已算好的 total"
        );
        assert_eq!(result.rows[0].cells[2].display, "20");
        assert_eq!(result.rows[1].cells[1].display, "20.00");
        assert_eq!(result.rows[2].cells[1].display, "10.00");
    }

    #[test]
    fn formula_columns_render_to_fixed_strings() {
        let result = table(
            "formulas:\n  ppu: '(note.price / note.age).toFixed(2)'\nviews:\n  - type: table\n    order:\n      - file.name\n      - formula.ppu\n",
        );
        let displays: Vec<&str> = result
            .rows
            .iter()
            .map(|row| row.cells[1].display.as_str())
            .collect();
        assert_eq!(displays, vec!["5.00", "10.00", "5.00"]);
    }

    #[test]
    fn bad_formula_is_isolated_to_its_cell() {
        let result = table(
            "formulas:\n  broken: '((('\nviews:\n  - type: table\n    order:\n      - file.name\n      - formula.broken\n",
        );
        assert_eq!(result.rows.len(), 3, "坏公式不影响其它行");
        for row in &result.rows {
            assert!(row.cells[1].value.is_error(), "坏公式列应为错误态");
            assert!(!row.cells[1].display.is_empty(), "错误态也要有可读文本");
            assert_eq!(row.cells[0].display, row.title, "其它列照常");
        }
        assert!(
            result.warnings.iter().any(
                |warning| warning.code == "TABLE" && warning.message.contains("formula.broken")
            ),
            "坏公式须有警告：{:?}",
            result.warnings
        );
    }

    #[test]
    fn map_and_unknown_views_degrade_to_empty_state() {
        for (source, expected) in [
            (
                "views:\n  - type: map\n    order:\n      - file.name\n",
                "map",
            ),
            (
                "views:\n  - type: gantt\n    order:\n      - file.name\n",
                "gantt",
            ),
        ] {
            let result = table(source);
            assert_eq!(result.unsupported.as_deref(), Some(expected));
            assert!(result.rows.is_empty(), "空态：无行");
            assert!(result.columns.is_empty(), "空态：无列");
            assert!(result.groups.is_empty());
            assert!(result.summaries.is_empty());
            assert!(result.warnings.is_empty());
        }
    }

    #[test]
    fn kanban_renders_as_table_equivalently() {
        let result = table(
            "views:\n  - type: kanban\n    order:\n      - file.name\n      - note.status\n    groupBy:\n      property: note.status\n    groupOrder:\n      - Done\n      - Doing\n",
        );
        assert!(
            result.unsupported.is_none(),
            "kanban 是已实现类型（table 等价渲染）"
        );
        assert_eq!(result.rows.len(), 3);
        assert_eq!(result.groups.len(), 2);
    }

    #[test]
    fn base_documents_are_excluded_from_row_source() {
        let result = table("views:\n  - type: table\n    order:\n      - file.name\n");
        assert_eq!(
            titles(&result),
            vec!["Alpha", "Beta", "Gamma"],
            "`.base` 文档不进入行源"
        );
        assert!(!result.rows.iter().any(|row| row.title == "Books.base"));
    }

    #[test]
    fn base_suffix_is_case_sensitive_for_row_source() {
        let notes = NotesView::from_raw(vec![
            raw("n1", "Alpha", "books/Alpha", &[]),
            raw("n2", "Books.BASE", "views/Books.BASE", &[]),
        ]);
        let config = config("views:\n  - type: table\n    order:\n      - file.name\n");
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = fresh_rng(42);
        let result =
            build_table(&notes, &config, 0, None, &clock, &mut rng).expect("view_index 0 应存在");
        assert_eq!(
            titles(&result),
            vec!["Alpha", "Books.BASE"],
            "大小写敏感：`.BASE` 是普通笔记"
        );
    }

    #[test]
    fn view_index_out_of_bounds_is_error() {
        let notes = vault();
        let config = config("views:\n  - type: table\n");
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = fresh_rng(42);
        let error: TableError = build_table(&notes, &config, 1, None, &clock, &mut rng)
            .expect_err("越界 view_index 必须报错");
        assert!(error.message.contains("view_index"), "{}", error.message);
    }

    #[test]
    fn warnings_use_table_code_and_view_span() {
        let source = "views:\n  - type: table\n    order:\n      - formula.broken\n";
        let result = table(source);
        let view_span = config(source).views[0].span;
        assert!(!result.warnings.is_empty());
        assert!(
            result
                .warnings
                .iter()
                .all(|warning| warning.code == "TABLE" && warning.span == view_span),
            "警告编号与 span 取视图内容区间"
        );
    }

    #[test]
    fn cell_values_keep_typed_form() {
        let result =
            table("views:\n  - type: table\n    order:\n      - note.price\n      - note.status\n");
        assert_eq!(result.rows[0].cells[0].value, Value::Number(10.0));
        assert_eq!(result.rows[0].cells[0].display, "10");
        assert_eq!(result.rows[0].cells[1].value, Value::Str("Done".to_owned()));
        assert_eq!(result.rows[0].cells[1].display, "Done");
        assert_eq!(result.rows[0].note_id, "n1");
        assert_eq!(result.rows[0].path, "books/Alpha");
    }

    #[test]
    fn missing_property_renders_null() {
        let result = table("views:\n  - type: table\n    order:\n      - note.absent\n");
        assert_eq!(result.rows[0].cells[0].value, Value::Null);
        assert_eq!(result.rows[0].cells[0].display, "null");
        assert!(result.warnings.is_empty(), "缺属性是 Null，不是错误态");
    }

    #[test]
    fn summary_column_not_in_order_is_skipped_with_warning() {
        let result = table(
            "views:\n  - type: table\n    order:\n      - file.name\n    summaries:\n      note.price: Sum\n",
        );
        assert!(result.summaries.is_empty(), "不在 order 中的列无法汇总");
        assert!(
            result
                .warnings
                .iter()
                .any(|warning| warning.message.contains("summaries")),
            "须有跳过警告"
        );
    }

    #[test]
    fn empty_vault_yields_empty_table() {
        let notes = NotesView::from_raw(Vec::new());
        let config = config("views:\n  - type: table\n    order:\n      - file.name\n");
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = fresh_rng(42);
        let result =
            build_table(&notes, &config, 0, None, &clock, &mut rng).expect("view_index 0 应存在");
        assert_eq!(result.columns.len(), 1);
        assert!(result.rows.is_empty());
        assert!(result.groups.is_empty());
        assert!(result.summaries.is_empty());
        assert!(result.warnings.is_empty());
        assert!(result.unsupported.is_none());
    }

    #[test]
    fn bare_property_names_follow_official_example() {
        // ADR §3.4 官方例式 `(price / age).toFixed(2)`：裸属性名必须解析为 frontmatter。
        let result =
            table("views:\n  - type: table\n    order:\n      - (price / age).toFixed(2)\n");
        let values: Vec<&str> = result
            .rows
            .iter()
            .map(|row| row.cells[0].display.as_str())
            .collect();
        assert_eq!(values, vec!["5.00", "10.00", "5.00"]);
    }

    #[test]
    fn this_binding_is_injected_when_provided() {
        let notes = vault();
        let config = config("views:\n  - type: table\n    order:\n      - this.path\n");
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = fresh_rng(42);
        let base = notes.note_by_id("b1").expect("base 文档视图必须存在");
        let result = build_table(&notes, &config, 0, Some(&base), &clock, &mut rng)
            .expect("view_index 0 应存在");
        assert!(
            result
                .rows
                .iter()
                .all(|row| row.cells[0].display == "views/Books.base"),
            "this 指向 base 文件自身（§3.8 主视图）"
        );

        // 缺 this 上下文：保守错误态，不伪造空值。
        let mut rng = fresh_rng(42);
        let result =
            build_table(&notes, &config, 0, None, &clock, &mut rng).expect("view_index 0 应存在");
        assert!(result.rows.iter().all(|row| row.cells[0].value.is_error()));
    }
}
