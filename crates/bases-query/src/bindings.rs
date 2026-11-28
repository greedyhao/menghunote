//! 单行求值的注入绑定装配（ADR 0027 §3.4-1 / §3.8）。
//!
//! §3.8 的 `this` 有三种上下文：[`ThisRef::MainView`] = base 文件自身、
//! [`ThisRef::Embedded`] = 宿主文件、[`ThisRef::Sidebar`] = 活动文件。
//! [`this_note`] 只做这一次选择，不持有任何状态。
//!
//! §3.4-1 的 `note.x` / `file.name` / `formula.y` / `this.z` 都走全局绑定：
//! [`row_bindings`] 在每行求值前把它们装配成一个 [`BTreeMap`]，由 query 层
//! [`crate::context_assembly::assemble`] 注入 `core` 的 `EvalContext`。
//!
//! 边界与口径：
//! - **零 storage**：本模块只依赖 `bases-core` 的 [`NoteView`] / [`Value`]；
//!   笔记视图由 M1 raw → typed 转换后传入，这里不读 SQL、不碰文件系统。
//! - **保守不猜**：缺 `this`、`formulas` 为空时不插入对应键，求值阶段落
//!   `EvalError::UnknownIdent` 错误态，而不是伪造空对象或空值。
//! - **M3 消费方式**：每行一次 [`row_bindings`] + 一次 `assemble`（上下文只活
//!   在这一次求值内）；summary 的 `values` 绑定属 M3，不在本模块职责内。

use std::collections::BTreeMap;

use menghunote_bases_core::context::{NoteView, ThisRef};
use menghunote_bases_core::value::Value;

/// 按 `this` 上下文种类选取本次求值的 `this` 笔记（ADR 0027 §3.8）。
///
/// 主视图取 base 文件自身，嵌入取宿主文件，侧栏取活动文件；对应位置为空时
/// 返回 `None`（不跨上下文回退猜测，由调用方决定错误态）。
#[must_use]
pub fn this_note<'a>(
    this: ThisRef,
    base: Option<&'a NoteView>,
    host: Option<&'a NoteView>,
    active: Option<&'a NoteView>,
) -> Option<&'a NoteView> {
    match this {
        ThisRef::MainView => base,
        ThisRef::Embedded => host,
        ThisRef::Sidebar => active,
    }
}

/// 装配本行求值的全局绑定：`note` / `file` / `this` / `formula`（ADR 0027 §3.4-1）。
///
/// - `note`：本行 frontmatter 对象（供 `note.x` / `note["x"]`）；
/// - `file`：本行 File 值（供 `file.hasTag()` / `file.name` / rollup）；
/// - `this`：传入即绑定为 File 值；`None` 时不插入该键（求值 → `UnknownIdent`）；
/// - `formula`：非空时绑定为 Object；空表不插入该键；
/// - **裸属性名**：本行 frontmatter 的每个 key 同时绑定为顶层标识符（官方例式
///   `(price / age)` 的口径）；保留名 `note`/`file`/`this`/`formula` 优先。
///
/// `values` 是 M3 summary 的绑定，不在这里注入。
#[must_use]
pub fn row_bindings(
    row: &NoteView,
    this: Option<&NoteView>,
    formulas: &BTreeMap<String, Value>,
) -> BTreeMap<String, Value> {
    let mut bindings = BTreeMap::new();
    bindings.insert("note".to_owned(), Value::Object(row.properties.clone()));
    bindings.insert("file".to_owned(), row.file_ref_value());
    if let Some(this) = this {
        bindings.insert("this".to_owned(), this.file_ref_value());
    }
    if !formulas.is_empty() {
        bindings.insert("formula".to_owned(), Value::Object(formulas.clone()));
    }
    // 官方例式 `(price / age).toFixed(2)` 用**裸属性名**引用本行 frontmatter：
    // 每个属性键同时绑定为顶层标识符。保留名（note/file/this/formula）优先，
    // 不被同名属性覆盖（`values` 由 summary 上下文注入，本函数不绑定）。
    for (key, value) in &row.properties {
        bindings.entry(key.clone()).or_insert_with(|| value.clone());
    }
    bindings
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use menghunote_bases_core::context::{FixedClock, NoteLookup, NoteView, ThisRef};
    use menghunote_bases_core::eval_cell;
    use menghunote_bases_core::value::Value;
    use menghunote_bases_core::EvalError;

    use super::{row_bindings, this_note};
    use crate::context_assembly::{assemble, fresh_rng, Assembly};

    const CLOCK: &str = "2026-11-23T08:00:00+08:00";
    const TODAY: &str = "2026-11-23";

    /// 构造一篇测试笔记（`this` / base / host / active 用）。
    fn note(note_id: &str, title: &str, path: &str) -> NoteView {
        NoteView::new(note_id, title, path)
    }

    /// 构造测试行：frontmatter `x: "y"`，标签含嵌套前缀。
    fn row_note() -> NoteView {
        let mut row = NoteView::new("row-1", "Row", "notes/row");
        row.properties
            .insert("x".to_owned(), Value::Str("y".to_owned()));
        row.tags = vec!["a".to_owned(), "a/b".to_owned()];
        row
    }

    /// 构造数值测试行：frontmatter `x: 2`。
    fn numeric_row_note() -> NoteView {
        let mut row = NoteView::new("row-2", "Numeric", "notes/numeric");
        row.properties.insert("x".to_owned(), Value::Number(2.0));
        row
    }

    /// 最小 `NoteLookup`（只读内存 fixture，不碰 storage）。
    struct TestNotes(Vec<NoteView>);

    impl NoteLookup for TestNotes {
        fn note_by_id(&self, note_id: &str) -> Option<NoteView> {
            self.0.iter().find(|n| n.note_id == note_id).cloned()
        }

        fn note_by_path(&self, path: &str) -> Option<NoteView> {
            self.0.iter().find(|n| n.path == path).cloned()
        }

        fn resolve_link(&self, target: &str) -> Option<String> {
            self.0
                .iter()
                .find(|n| n.path == target)
                .map(|n| n.note_id.clone())
        }
    }

    /// 装配一行绑定并求值（clock/rng 先于 ctx 建立，保证借用生命周期）。
    fn eval_row(
        source: &str,
        row: &NoteView,
        this: Option<&NoteView>,
        formulas: &BTreeMap<String, Value>,
        notes: &dyn NoteLookup,
    ) -> Value {
        let clock = FixedClock::new(CLOCK, TODAY);
        let mut rng = fresh_rng(42);
        let bindings = row_bindings(row, this, formulas);
        let mut ctx = assemble(Assembly {
            this: ThisRef::MainView,
            clock: &clock,
            rng: &mut rng,
            notes: Some(notes),
            bindings,
        });
        eval_cell(source, &mut ctx)
    }

    #[test]
    fn this_note_selects_by_context() {
        let base = note("base-1", "Board", "Views/board.base");
        let host = note("host-1", "Host", "notes/host");
        let active = note("active-1", "Active", "notes/active");

        assert_eq!(
            this_note(ThisRef::MainView, Some(&base), Some(&host), Some(&active))
                .map(|n| n.note_id.as_str()),
            Some("base-1"),
            "主视图取 base 文件自身"
        );
        assert_eq!(
            this_note(ThisRef::Embedded, Some(&base), Some(&host), Some(&active))
                .map(|n| n.note_id.as_str()),
            Some("host-1"),
            "嵌入取宿主文件"
        );
        assert_eq!(
            this_note(ThisRef::Sidebar, Some(&base), Some(&host), Some(&active))
                .map(|n| n.note_id.as_str()),
            Some("active-1"),
            "侧栏取活动文件"
        );
    }

    #[test]
    fn this_note_returns_none_when_selected_context_missing() {
        let base = note("base-1", "Board", "Views/board.base");
        let host = note("host-1", "Host", "notes/host");
        let active = note("active-1", "Active", "notes/active");

        assert!(
            this_note(ThisRef::MainView, None, Some(&host), Some(&active)).is_none(),
            "主视图缺 base 时不回退到 host/active"
        );
        assert!(
            this_note(ThisRef::Embedded, Some(&base), None, Some(&active)).is_none(),
            "嵌入缺 host 时不回退"
        );
        assert!(
            this_note(ThisRef::Sidebar, Some(&base), Some(&host), None).is_none(),
            "侧栏缺 active 时不回退"
        );
    }

    #[test]
    fn row_bindings_binds_note_file_this_and_formula() {
        let row = row_note();
        let this = note("this-1", "This", "notes/this");
        let mut formulas = BTreeMap::new();
        formulas.insert("total".to_owned(), Value::Number(1.0));

        let bindings = row_bindings(&row, Some(&this), &formulas);
        assert_eq!(
            bindings.len(),
            5,
            "note/file/this/formula + 裸属性 x（官方 (price / age) 口径）"
        );
        assert_eq!(
            bindings.get("note"),
            Some(&Value::Object(row.properties.clone()))
        );

        match bindings.get("file") {
            Some(Value::File(file)) => {
                assert_eq!(file.note_id, "row-1");
                assert_eq!(file.title, "Row");
                assert_eq!(file.path, "notes/row");
            }
            other => panic!("file 绑定应为 File，实际 {other:?}"),
        }
        assert_eq!(bindings.get("this"), Some(&this.file_ref_value()));
        assert_eq!(
            bindings.get("formula"),
            Some(&Value::Object(formulas.clone()))
        );
    }

    #[test]
    fn row_bindings_note_key_only_contains_frontmatter() {
        let row = row_note();
        let bindings = row_bindings(&row, None, &BTreeMap::new());
        let Some(Value::Object(note)) = bindings.get("note") else {
            panic!("note 绑定应为 Object");
        };
        assert_eq!(note.len(), 1, "note 只含 frontmatter 键");
        assert!(note.contains_key("x"));
        assert!(!note.contains_key("note_id"));
        assert!(!note.contains_key("title"));
        assert!(!note.contains_key("path"));
    }

    #[test]
    fn row_bindings_omits_this_without_context() {
        let row = row_note();
        let bindings = row_bindings(&row, None, &BTreeMap::new());
        assert!(!bindings.contains_key("this"), "缺 this 时不绑定该键");
        assert_eq!(bindings.len(), 3, "note + file + 裸属性 x");
    }

    #[test]
    fn row_bindings_binds_bare_property_names_and_reserved_names_win() {
        let mut row = row_note();
        row.properties
            .insert("note".to_owned(), Value::Str("shadow".to_owned()));
        row.properties
            .insert("price".to_owned(), Value::Number(3.0));
        let bindings = row_bindings(&row, None, &BTreeMap::new());
        // 官方例式 `(price / age)`：裸属性名必须可解析。
        assert_eq!(bindings.get("price"), Some(&Value::Number(3.0)));
        // 保留名优先：属性 key 叫 note 也不覆盖 note Object。
        assert!(matches!(bindings.get("note"), Some(Value::Object(_))));
        assert_eq!(
            bindings.get("x"),
            Some(&Value::Str("y".to_owned())),
            "普通属性同样绑定"
        );
    }

    #[test]
    fn row_bindings_omits_formula_when_empty() {
        let row = row_note();
        let empty = BTreeMap::new();
        assert!(
            !row_bindings(&row, None, &empty).contains_key("formula"),
            "空 formulas 不绑定 formula 键"
        );

        let mut formulas = BTreeMap::new();
        formulas.insert("total".to_owned(), Value::Number(1.0));
        let bindings = row_bindings(&row, None, &formulas);
        assert_eq!(
            bindings.get("formula"),
            Some(&Value::Object(formulas.clone())),
            "非空 formulas 绑定为 Object"
        );
    }

    #[test]
    fn eval_note_equality_and_file_has_tag_with_bindings() {
        let row = row_note();
        let notes = TestNotes(vec![row.clone()]);
        let result = eval_row(
            "note.x == \"y\" && file.hasTag(\"a\")",
            &row,
            None,
            &BTreeMap::new(),
            &notes,
        );
        assert_eq!(
            result,
            Value::Bool(true),
            "note.x 应可读，file.hasTag 应命中嵌套标签 #a/b"
        );
    }

    #[test]
    fn eval_formula_plus_note_with_bindings() {
        let row = numeric_row_note();
        let notes = TestNotes(vec![row.clone()]);
        let mut formulas = BTreeMap::new();
        formulas.insert("total".to_owned(), Value::Number(1.0));
        let result = eval_row("formula.total + note.x", &row, None, &formulas, &notes);
        assert_eq!(result, Value::Number(3.0), "1 + 2 = 3");
    }

    #[test]
    fn eval_this_path_with_bindings() {
        let row = row_note();
        let this = note("this-1", "This", "notes/this");
        let notes = TestNotes(vec![row.clone()]);
        let result = eval_row("this.path", &row, Some(&this), &BTreeMap::new(), &notes);
        assert_eq!(result, Value::Str("notes/this".to_owned()));
    }

    #[test]
    fn eval_this_path_without_binding_is_unknown_ident() {
        let row = row_note();
        let notes = TestNotes(vec![row.clone()]);
        let result = eval_row("this.path", &row, None, &BTreeMap::new(), &notes);
        match result {
            Value::Error(EvalError::UnknownIdent(name)) => assert_eq!(name, "this"),
            other => panic!("缺 this 绑定应返回 UnknownIdent 错误态，实际 {other:?}"),
        }
    }
}
