//! M2 端到端验收（ADR 0027 §7 验收 + §3.6/§3.8）：M1 raw → NotesView → 注入绑定 → 求值。
//!
//! 覆盖三件事，全部只用公开 API、不碰 SQLite / 文件系统：
//! 1. rollup：`link.asFile().properties.status` 的求值结果与 M1 raw frontmatter 一致；
//! 2. 注入：`row_bindings` + `this_note` 装配的 `note.*` / `file.*` / `this.*` 可求值；
//! 3. 依赖：`formula_order` 先给出被依赖列，`formula.a` 求值读到已算好的 `formula.b`；
//!    `consumers_to_edges` 的笔记级边能检出 A→B→A 引用环。

use std::collections::BTreeMap;

use menghunote_bases_core::context::{FixedClock, ThisRef};
use menghunote_bases_core::eval_cell;
use menghunote_bases_core::value::{LinkRef, Value};
use menghunote_bases_core::NoteLookup;
use menghunote_bases_query::bindings::{row_bindings, this_note};
use menghunote_bases_query::context_assembly::{assemble, fresh_rng, Assembly};
use menghunote_bases_query::formula_graph::{consumers_to_edges, formula_order, FormulaDecl};
use menghunote_bases_query::notes_view::NotesView;
use menghunote_storage::{NoteRecordRaw, RawProperty};

const CLOCK: &str = "2026-11-23T08:00:00+08:00";
const TODAY: &str = "2026-11-23";

/// 构造一条 M1 raw 记录（`body_md` 非空，`properties` 为原始 frontmatter 文本）。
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

/// 装配一次求值上下文并运行单条公式（clock/rng 先于 ctx 建立）。
fn eval_with_bindings(
    notes: &NotesView,
    bindings: BTreeMap<String, Value>,
    this: ThisRef,
    source: &str,
) -> Value {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = fresh_rng(42);
    let mut ctx = assemble(Assembly {
        this,
        clock: &clock,
        rng: &mut rng,
        notes: Some(notes),
        bindings,
    });
    eval_cell(source, &mut ctx)
}

/// 三篇任务笔记 + 一篇项目笔记：frontmatter 原文形态交给 raw→typed 推断。
fn vault() -> NotesView {
    NotesView::from_raw(vec![
        raw("n1", "N1", "tasks/N1", &[("status", "\"Done\"")]),
        raw("n2", "N2", "tasks/N2", &[("status", "\"Doing\"")]),
        raw("n3", "N3", "tasks/N3", &[("status", "\"Todo\"")]),
        raw(
            "p1",
            "P1",
            "projects/P1",
            &[("status", "\"Done\""), ("hours", "3")],
        ),
    ])
}

#[test]
fn rollup_as_file_properties_match_m1_frontmatter() {
    let notes = vault();
    // case-06 原样源码：filter thunk + asFile 跨笔记 + properties。
    let mut bindings = BTreeMap::new();
    bindings.insert(
        "tasks".to_owned(),
        Value::checked_list(vec![
            Value::Link(LinkRef::new("tasks/N1", None)),
            Value::Link(LinkRef::new("tasks/N2", None)),
            Value::Link(LinkRef::new("tasks/N3", None)),
        ]),
    );
    let count = eval_with_bindings(
        &notes,
        bindings,
        ThisRef::MainView,
        "tasks.filter(value.asFile().properties.status != \"Done\").length",
    );
    assert_eq!(count, Value::Number(2.0), "非 Done 的 2 篇");

    // case-03 长链：调用结果上的 Index / asFile / properties。
    let mut bindings = BTreeMap::new();
    bindings.insert(
        "project".to_owned(),
        Value::checked_list(vec![Value::Link(LinkRef::new("projects/P1", None))]),
    );
    let status = eval_with_bindings(
        &notes,
        bindings,
        ThisRef::MainView,
        "list(project)[0].asFile().properties.status",
    );
    assert_eq!(
        status,
        Value::Str("Done".to_owned()),
        "rollup 结果必须与 M1 raw frontmatter 一致"
    );

    // 数值属性的 raw→typed 推断（`hours: 3` → Number），供 reduce 类公式使用。
    let mut bindings = BTreeMap::new();
    bindings.insert(
        "project".to_owned(),
        Value::checked_list(vec![Value::Link(LinkRef::new("projects/P1", None))]),
    );
    let hours = eval_with_bindings(
        &notes,
        bindings,
        ThisRef::MainView,
        "list(project).map(value.asFile().properties.hours).reduce(acc + value, 0)",
    );
    assert_eq!(hours, Value::Number(3.0));
}

#[test]
fn row_and_this_bindings_drive_note_file_this() {
    let notes = vault();
    let row = notes.note_by_id("p1").expect("row 视图必须存在");
    let base = notes.note_by_id("n1").expect("base 视图必须存在");
    let this = this_note(ThisRef::MainView, Some(&base), None, None);
    let bindings = row_bindings(&row, this, &BTreeMap::new());

    let note_status =
        eval_with_bindings(&notes, bindings.clone(), ThisRef::MainView, "note.status");
    assert_eq!(note_status, Value::Str("Done".to_owned()));

    let file_ok = eval_with_bindings(
        &notes,
        bindings.clone(),
        ThisRef::MainView,
        "file.hasProperty(\"status\") && file.name == \"P1\"",
    );
    assert_eq!(file_ok, Value::Bool(true));

    // `this` = MainView 的 base 文件自身（ADR §3.8）。
    let this_path = eval_with_bindings(&notes, bindings, ThisRef::MainView, "this.path");
    assert_eq!(this_path, Value::Str("tasks/N1".to_owned()));

    // 缺 this 时不伪造绑定：错误态而非空值。
    let no_this = row_bindings(&row, None, &BTreeMap::new());
    let missing = eval_with_bindings(&notes, no_this, ThisRef::MainView, "this.path");
    assert!(missing.is_error(), "缺 this 必须错误态，实际 {missing:?}");
}

#[test]
fn formula_order_feeds_incremental_formula_bindings() {
    let notes = vault();
    let row = notes.note_by_id("p1").expect("row 视图必须存在");

    // a 依赖 b；声明顺序故意把 a 放前面，拓扑序必须把 b 提前。
    let decls = vec![
        FormulaDecl {
            reader_note: "p1".to_owned(),
            column: "a".to_owned(),
            source: "formula.b + 1".to_owned(),
        },
        FormulaDecl {
            reader_note: "p1".to_owned(),
            column: "b".to_owned(),
            source: "2".to_owned(),
        },
    ];
    let order = formula_order(&decls).expect("无环公式应可拓扑排序");
    assert_eq!(order, vec!["b".to_owned(), "a".to_owned()]);

    // 按拓扑序逐列求值，并把已算好的列注入下一列的 formula 绑定。
    let mut formulas: BTreeMap<String, Value> = BTreeMap::new();
    for column in &order {
        let decl = decls
            .iter()
            .find(|decl| &decl.column == column)
            .expect("拓扑序里的列必须来自声明");
        let bindings = row_bindings(&row, None, &formulas);
        let value = eval_with_bindings(&notes, bindings, ThisRef::MainView, decl.source.as_str());
        assert!(!value.is_error(), "公式 {column} 求值不应失败：{value:?}");
        formulas.insert(column.clone(), value);
    }
    assert_eq!(formulas.get("b"), Some(&Value::Number(2.0)));
    assert_eq!(formulas.get("a"), Some(&Value::Number(3.0)));
}

#[test]
fn formula_cycle_is_reported_before_evaluation() {
    let decls = vec![
        FormulaDecl {
            reader_note: "p1".to_owned(),
            column: "a".to_owned(),
            source: "formula.b".to_owned(),
        },
        FormulaDecl {
            reader_note: "p1".to_owned(),
            column: "b".to_owned(),
            source: "formula.a".to_owned(),
        },
    ];
    let cycle = formula_order(&decls).expect_err("a→b→a 必须报环，不得进入求值");
    assert_eq!(
        cycle.nodes.first(),
        cycle.nodes.last(),
        "环序列必须首尾闭合：{:?}",
        cycle.nodes
    );
    assert!(
        cycle.nodes.contains(&"a".to_owned()) && cycle.nodes.contains(&"b".to_owned()),
        "环须含全部环节点：{:?}",
        cycle.nodes
    );
}

#[test]
fn cross_note_consumers_edges_form_detectable_cycle() {
    // A 读 B 的 frontmatter，B 读 A 的 frontmatter：列级消费者应压成笔记级 A→B / B→A。
    let mut consumers = menghunote_bases_core::ColumnConsumers::new();
    consumers.insert(
        "note-b".to_owned(),
        vec![("note-a".to_owned(), "formula_x".to_owned())],
    );
    consumers.insert(
        "note-a".to_owned(),
        vec![("note-b".to_owned(), "formula_y".to_owned())],
    );
    let edges = consumers_to_edges(&consumers);
    let cycles = menghunote_bases_core::detect_cycles(&edges);
    assert_eq!(cycles.len(), 1, "应检出唯一 A↔B 环：{cycles:?}");
    assert_eq!(cycles[0].first(), cycles[0].last());
}
