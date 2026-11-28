//! M2 求值回归（ADR 0027 §7 轨道①/⑤）：8 条例式 + 解冻正向 + 冻结错误态 + 资源上限。
//!
//! 解冻项必须正向断言（case-04 reduce→6、case-05 mean 可求值、case-08 正则消歧）；
//! 冻结项（U-02/U-03/U-04/U-07）必须错误态；轨道⑤超限返回错误态不挂死。

use std::collections::BTreeMap;

use menghunote_bases_core::context::{EvalContext, FixedClock, FixedRng, NoteView};
use menghunote_bases_core::error::ResourceLimitKind;
use menghunote_bases_core::value::{FileRef, LinkRef, RegexValue, Value};
use menghunote_bases_core::{eval_cell, eval_cell_with_budget, StepBudget};

const CLOCK: &str = "2026-11-23T08:00:00+08:00";
const TODAY: &str = "2026-11-23";

/// 构造带固定 clock/rng 的上下文（借用需活到求值结束）。
fn context<'a>(clock: &'a FixedClock, rng: &'a mut FixedRng) -> EvalContext<'a> {
    EvalContext::new(menghunote_bases_core::ThisRef::MainView, clock, rng)
}

/// 断言求值结果是某 Number。
fn assert_number(value: &Value, expected: f64) {
    match value {
        Value::Number(number) => assert!(
            (number - expected).abs() < 1e-9,
            "期望 {expected}，实际 {number}"
        ),
        other => panic!("期望 Number({expected})，实际 {other:?}"),
    }
}

/// 带说明的 Number 断言（解冻项正向断言用）。
fn assert_number_msg(value: &Value, expected: f64, msg: &str) {
    match value {
        Value::Number(number) => assert!(
            (number - expected).abs() < 1e-9,
            "{msg}：期望 {expected}，实际 {number}"
        ),
        other => panic!("{msg}：期望 Number({expected})，实际 {other:?}"),
    }
}

/// 断言求值结果是错误态。
fn assert_error(value: &Value) -> &menghunote_bases_core::EvalError {
    match value {
        Value::Error(err) => err,
        other => panic!("期望 Error，实际 {other:?}"),
    }
}

// ============ 8 条例式 parse → 求值 → 打印 ============

#[test]
fn case_02_division_and_to_fixed() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    ctx.bind("price", Value::Number(100.0));
    ctx.bind("age", Value::Number(10.0));
    let result = eval_cell("(price / age).toFixed(2)", &mut ctx);
    assert_eq!(result, Value::Str("10.00".to_owned()));
}

#[test]
fn case_07_literal_receiver_to_string() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    let result = eval_cell("(123).toString()", &mut ctx);
    assert_eq!(result, Value::Str("123".to_owned()));
}

#[test]
fn case_08_regex_disambiguation_replace() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    let result = eval_cell("\"a:b:c:d\".replace(/:/g, \"-\")", &mut ctx);
    assert_eq!(
        result,
        Value::Str("a-b-c-d".to_owned()),
        "U-09 正则消歧必须正确"
    );
}

#[test]
fn case_05_mean_unfrozen_positive() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    // values.mean().round(3)：1 + 2 + 2 = 5 / 3 = 1.666... → 1.667
    ctx.bind(
        "values",
        Value::checked_list(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(2.0),
        ]),
    );
    let result = eval_cell("values.mean().round(3)", &mut ctx);
    assert_eq!(result, Value::Number(1.667), "U-01 mean 解冻后必须能求值");
}

#[test]
fn case_04_reduce_unfrozen_positive() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    // tasks.map(value.asFile().properties.hours).reduce(acc + value, 0) → 6
    let mut notes = Vec::new();
    for (id, hours) in [("n1", 1.0), ("n2", 2.0), ("n3", 3.0)] {
        let mut note = NoteView::new(id, id, id);
        note.properties
            .insert("hours".to_owned(), Value::Number(hours));
        notes.push(note);
    }
    struct TestNotes(Vec<NoteView>);
    impl menghunote_bases_core::NoteLookup for TestNotes {
        fn note_by_id(&self, id: &str) -> Option<NoteView> {
            self.0.iter().find(|n| n.note_id == id).cloned()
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
    let lookup = TestNotes(notes);
    ctx = ctx.with_notes(&lookup);
    ctx.bind(
        "tasks",
        Value::checked_list(vec![
            Value::Link(LinkRef::new("n1", None)),
            Value::Link(LinkRef::new("n2", None)),
            Value::Link(LinkRef::new("n3", None)),
        ]),
    );
    let result = eval_cell(
        "tasks.map(value.asFile().properties.hours).reduce(acc + value, 0)",
        &mut ctx,
    );
    assert_number_msg(&result, 6.0, "U-05 reduce acc 解冻后必须得 6");
}

#[test]
fn case_01_note_equality_and_has_tag() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    let mut note_x = BTreeMap::new();
    note_x.insert("x".to_owned(), Value::Str("y".to_owned()));
    ctx.bind("note", Value::Object(note_x));

    let mut file_note = NoteView::new("f1", "f1", "f1");
    file_note.tags = vec!["a".to_owned(), "a/b".to_owned()];
    struct OneFile(NoteView);
    impl menghunote_bases_core::NoteLookup for OneFile {
        fn note_by_id(&self, id: &str) -> Option<NoteView> {
            (id == self.0.note_id).then(|| self.0.clone())
        }
        fn note_by_path(&self, path: &str) -> Option<NoteView> {
            (path == self.0.path).then(|| self.0.clone())
        }
        fn resolve_link(&self, target: &str) -> Option<String> {
            (target == self.0.path).then(|| self.0.note_id.clone())
        }
    }
    let lookup = OneFile(file_note);
    ctx = ctx.with_notes(&lookup);
    ctx.bind("file", Value::File(FileRef::new("f1", "f1", "f1")));

    let result = eval_cell("note.x == \"y\" && file.hasTag(\"a\")", &mut ctx);
    assert_eq!(result, Value::Bool(true), "hasTag 含嵌套标签 #a/b");
}

#[test]
fn case_03_long_chain_index_asfile_properties() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    let mut note = NoteView::new("p1", "p1", "p1");
    let mut props = BTreeMap::new();
    props.insert("status".to_owned(), Value::Str("Done".to_owned()));
    note.properties = props;
    struct One(NoteView);
    impl menghunote_bases_core::NoteLookup for One {
        fn note_by_id(&self, id: &str) -> Option<NoteView> {
            (id == self.0.note_id).then(|| self.0.clone())
        }
        fn note_by_path(&self, path: &str) -> Option<NoteView> {
            (path == self.0.path).then(|| self.0.clone())
        }
        fn resolve_link(&self, target: &str) -> Option<String> {
            (target == self.0.path).then(|| self.0.note_id.clone())
        }
    }
    let lookup = One(note);
    ctx = ctx.with_notes(&lookup);
    ctx.bind(
        "project",
        Value::checked_list(vec![Value::Link(LinkRef::new("p1", None))]),
    );
    let result = eval_cell("list(project)[0].asFile().properties.status", &mut ctx);
    assert_eq!(result, Value::Str("Done".to_owned()), "调用结果上的长链");
}

#[test]
fn case_06_filter_thunk_length() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    struct Noop;
    impl menghunote_bases_core::NoteLookup for Noop {
        fn note_by_id(&self, _: &str) -> Option<NoteView> {
            None
        }
        fn note_by_path(&self, _: &str) -> Option<NoteView> {
            None
        }
        fn resolve_link(&self, _: &str) -> Option<String> {
            None
        }
    }
    let lookup = Noop;
    ctx = ctx.with_notes(&lookup);
    let tasks = Value::checked_list(vec![
        Value::Number(1.0),
        Value::Number(2.0),
        Value::Number(3.0),
    ]);
    ctx.bind("tasks", tasks);
    // 用等价的下标/值表达式验证 filter thunk + length（不依赖 asFile）。
    let result = eval_cell("tasks.filter(value > 1).length", &mut ctx);
    assert_number(&result, 2.0);
}

#[test]
fn case_06_exact_source_with_asfile_properties() {
    // 8 条例式的**原样源码**：tasks.filter(value.asFile().properties.status != "Done").length
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    let mut n1 = NoteView::new("n1", "n1", "n1");
    n1.properties
        .insert("status".to_owned(), Value::Str("Done".to_owned()));
    let mut n2 = NoteView::new("n2", "n2", "n2");
    n2.properties
        .insert("status".to_owned(), Value::Str("Doing".to_owned()));
    let mut n3 = NoteView::new("n3", "n3", "n3");
    n3.properties
        .insert("status".to_owned(), Value::Str("Todo".to_owned()));
    struct Notes(Vec<NoteView>);
    impl menghunote_bases_core::NoteLookup for Notes {
        fn note_by_id(&self, id: &str) -> Option<NoteView> {
            self.0.iter().find(|n| n.note_id == id).cloned()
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
    let lookup = Notes(vec![n1, n2, n3]);
    ctx = ctx.with_notes(&lookup);
    ctx.bind(
        "tasks",
        Value::checked_list(vec![
            Value::Link(LinkRef::new("n1", None)),
            Value::Link(LinkRef::new("n2", None)),
            Value::Link(LinkRef::new("n3", None)),
        ]),
    );
    let result = eval_cell(
        "tasks.filter(value.asFile().properties.status != \"Done\").length",
        &mut ctx,
    );
    assert_number_msg(&result, 2.0, "case-06 原例式：非 Done 的 2 个");
}

// ============ 解冻项：if 惰性 + reduce 累加器 ============

#[test]
fn if_is_lazy_unfrozen_u06() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    // 未选分支引用未知标识符；若被求值会返回错误态。惰性应只求值选中分支。
    let result = eval_cell("if(true, 1, unknown_in_false_branch)", &mut ctx);
    assert_number_msg(&result, 1.0, "U-06 if 未选分支不得求值");
    let result = eval_cell("if(false, unknown_in_true_branch, 2)", &mut ctx);
    assert_number(&result, 2.0);
    let result = eval_cell("if(false, 1)", &mut ctx);
    assert_eq!(result, Value::Null, "省略 falseResult 默认 null");
}

#[test]
fn reduce_acc_and_index_bindings() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    ctx.bind(
        "xs",
        Value::checked_list(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0),
        ]),
    );
    assert_number(&eval_cell("xs.reduce(acc + value, 0)", &mut ctx), 6.0);
    assert_number(&eval_cell("xs.reduce(acc + index, 10)", &mut ctx), 13.0);
}

// ============ 冻结项错误态断言 ============

#[test]
fn frozen_u02_file_basename_is_error() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    struct Noop;
    impl menghunote_bases_core::NoteLookup for Noop {
        fn note_by_id(&self, _: &str) -> Option<NoteView> {
            None
        }
        fn note_by_path(&self, _: &str) -> Option<NoteView> {
            None
        }
        fn resolve_link(&self, _: &str) -> Option<String> {
            None
        }
    }
    ctx = ctx.with_notes(&Noop);
    ctx.bind("file", Value::File(FileRef::new("n", "标题.md", "标题.md")));
    let result = eval_cell("file.basename", &mut ctx);
    let err = assert_error(&result);
    assert_eq!(
        err,
        &menghunote_bases_core::EvalError::unverified(
            menghunote_bases_core::UnverifiedTag::file_basename()
        )
    );
}

#[test]
fn frozen_u03_render_comparison_is_error() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    ctx.bind(
        "h",
        Value::Html(menghunote_bases_core::HtmlValue::new("<b>x</b>")),
    );
    let result = eval_cell("h == h", &mut ctx);
    let err = assert_error(&result);
    assert!(format!("{err}").contains("U-03"));
}

#[test]
fn frozen_u04_object_literal_is_error() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    let result = eval_cell("{\"a\": 1}", &mut ctx);
    let err = assert_error(&result);
    assert!(format!("{err}").contains("U-04"));
}

#[test]
fn conservative_null_equality_is_error() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    let result = eval_cell("1 == null", &mut ctx);
    assert_error(&result);
    let result = eval_cell("null == null", &mut ctx);
    assert_error(&result);
}

// ============ 各函数分组主体 ============

#[test]
fn global_and_any_groups() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    assert_number(&eval_cell("max(1, 5, 3)", &mut ctx), 5.0);
    assert_number(&eval_cell("min(1, 5, 3)", &mut ctx), 1.0);
    assert_number(&eval_cell("number(true)", &mut ctx), 1.0);
    assert_eq!(
        eval_cell("(123).isType(\"number\")", &mut ctx),
        Value::Bool(true)
    );
    assert_eq!(eval_cell("(1).isTruthy()", &mut ctx), Value::Bool(true));
    assert_eq!(
        eval_cell("escapeHTML(\"<a>&\")", &mut ctx),
        Value::Str("&lt;a&gt;&amp;".to_owned())
    );
    assert_eq!(
        eval_cell("\"abc\".upper()", &mut ctx),
        Value::Str("ABC".to_owned())
    );
    let random = eval_cell("random()", &mut ctx);
    assert_number(&random, 0.5);
    assert_eq!(
        eval_cell("date(\"2026-11-23\")", &mut ctx),
        Value::Date(chrono::NaiveDate::from_ymd_opt(2026, 11, 23).unwrap())
    );
    assert!(matches!(
        eval_cell("duration(\"5h\")", &mut ctx),
        Value::Duration(_)
    ));
}

#[test]
fn string_number_list_date_groups() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    assert_eq!(
        eval_cell("\"hello\".contains(\"ell\")", &mut ctx),
        Value::Bool(true)
    );
    assert_eq!(
        eval_cell("\"abcabc\".replace(\"a\", \"X\")", &mut ctx),
        Value::Str("XbcXbc".to_owned())
    );
    assert_eq!(
        eval_cell("(2.3333).round(2)", &mut ctx),
        Value::Number(2.33)
    );
    assert_eq!(eval_cell("(-3).abs()", &mut ctx), Value::Number(3.0));
    assert_eq!(
        eval_cell("\"a,b,c\".split(\",\").length", &mut ctx),
        Value::Number(3.0)
    );
    ctx.bind(
        "xs",
        Value::checked_list(vec![
            Value::Number(3.0),
            Value::Number(1.0),
            Value::Number(2.0),
        ]),
    );
    let sorted = eval_cell("xs.sort().join(\"-\")", &mut ctx);
    assert_eq!(sorted, Value::Str("1-2-3".to_owned()));
    let mean = eval_cell("xs.mean()", &mut ctx);
    assert_number(&mean, 2.0);
}

#[test]
fn unknown_function_and_unbound_ident_are_errors() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    assert_error(&eval_cell("noSuchFunction(1)", &mut ctx));
    assert_error(&eval_cell("undefined_ident", &mut ctx));
}

// ============ 轨道⑤：资源上限 ============

#[test]
fn resource_eval_steps_is_error_not_hang() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    ctx.bind("xs", Value::checked_list(vec![Value::Number(1.0); 50]));
    let result = eval_cell_with_budget("xs.map(value + 1)", &mut ctx, StepBudget::new(3));
    let err = assert_error(&result);
    assert!(
        format!("{err}").contains("EvalSteps"),
        "求值步数超限应错误态"
    );
    assert_eq!(
        err,
        &menghunote_bases_core::EvalError::resource(ResourceLimitKind::EvalSteps)
    );
}

#[test]
fn resource_list_len_is_error() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    let too_long = vec![Value::Number(1.0); 10_001];
    ctx.bind("big", Value::checked_list(too_long));
    let result = eval_cell("big.length", &mut ctx);
    // checked_list 在构造时已把超限列表变成 Error 值；注入后引用即错误态。
    assert_error(&result);
}

#[test]
fn resource_deep_ast_is_error() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    let source = format!("{}1{}", "(".repeat(200), ")".repeat(200));
    let result = eval_cell(&source, &mut ctx);
    assert_error(&result);
}

#[test]
fn resource_regex_backref_is_error() {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    // backref 由 regex 编译失败 → 错误态（已知差异）。
    let result = eval_cell("\"ab\".replace(/(a)\\1/, \"x\")", &mut ctx);
    assert_error(&result);
    let _ = RegexValue::compile("a", "g").expect("正常正则可用");
}

// ============ 函数边界修正（slice/repeat/split/link/round/toFixed/number/date/title） ============

/// 用固定 clock/rng 求值单条公式（边界测试用）。
fn eval_text(source: &str) -> Value {
    let clock = FixedClock::new(CLOCK, TODAY);
    let mut rng = FixedRng;
    let mut ctx = context(&clock, &mut rng);
    eval_cell(source, &mut ctx)
}

#[test]
fn slice_follows_js_clamping_and_never_panics() {
    // JS 口径（官方 Functions 页明载 follow JavaScript behavior）：越界截断、end<start 为空。
    assert_eq!(
        eval_text("\"abcdef\".slice(2, 4)"),
        Value::Str("cd".to_owned())
    );
    assert_eq!(
        eval_text("\"abcdef\".slice(4, 2)"),
        Value::Str(String::new()),
        "end < start 必须返回空串而不是 panic"
    );
    assert_eq!(
        eval_text("\"abcdef\".slice(-2)"),
        Value::Str("ef".to_owned())
    );
    assert_eq!(
        eval_text("\"abcdef\".slice(-100, 100)"),
        Value::Str("abcdef".to_owned())
    );
    assert_eq!(
        eval_text("\"abcdef\".slice(100)"),
        Value::Str(String::new())
    );
    // List 同一口径。
    assert_eq!(eval_text("[1, 2, 3].slice(2, 1)"), Value::List(vec![]));
    assert_eq!(
        eval_text("[1, 2, 3].slice(-2)"),
        Value::List(vec![Value::Number(2.0), Value::Number(3.0)])
    );
    assert_eq!(eval_text("[1, 2, 3].slice(10)"), Value::List(vec![]));
    // 非有限下标错误态，不静默饱和。
    assert!(matches!(eval_text("\"abc\".slice(1 / 0)"), Value::Error(_)));
}

#[test]
fn repeat_rejects_bad_counts_and_oversize() {
    assert_eq!(
        eval_text("\"ab\".repeat(3)"),
        Value::Str("ababab".to_owned())
    );
    assert_eq!(eval_text("\"ab\".repeat(0)"), Value::Str(String::new()));
    assert_error(&eval_text("\"ab\".repeat(-1)"));
    assert_error(&eval_text("\"ab\".repeat(1.5)"));
    let oversize = eval_text("\"a\".repeat(2000000)");
    let err = assert_error(&oversize);
    assert!(
        matches!(err, menghunote_bases_core::EvalError::ResourceLimit { .. }),
        "重复结果超 1 MiB 必须是资源错误态，实际 {err:?}"
    );
}

#[test]
fn split_requires_separator_and_supports_regex() {
    assert_eq!(
        eval_text("\"a,b,c\".split(\",\")"),
        Value::List(vec![
            Value::Str("a".to_owned()),
            Value::Str("b".to_owned()),
            Value::Str("c".to_owned())
        ])
    );
    assert_eq!(
        eval_text("\"a1b2c\".split(/[0-9]/)"),
        Value::List(vec![
            Value::Str("a".to_owned()),
            Value::Str("b".to_owned()),
            Value::Str("c".to_owned())
        ])
    );
    // 签名要求 separator；缺参不得静默按字符切分。
    assert_error(&eval_text("\"abc\".split()"));
}

#[test]
fn list_call_requires_element() {
    assert_eq!(eval_text("list(1)"), Value::List(vec![Value::Number(1.0)]));
    assert_eq!(
        eval_text("list([1, 2])"),
        Value::List(vec![Value::Number(1.0), Value::Number(2.0)]),
        "列表原样返回"
    );
    assert_error(&eval_text("list()"));
}

#[test]
fn link_constructs_reference_without_resolving() {
    // 构造 Link 不要求目标已存在；解析文件是 file()/asFile() 的职责。
    assert_eq!(
        eval_text("link(\"missing/note\")"),
        Value::Link(LinkRef::new("missing/note", None))
    );
    assert_eq!(
        eval_text("link(\"missing/note\", \"显示\")"),
        Value::Link(LinkRef::new("missing/note", Some("显示".to_owned())))
    );
    assert_eq!(
        eval_text("link(\"https://example.com\")"),
        Value::Url(menghunote_bases_core::UrlRef::new("https://example.com"))
    );
}

#[test]
fn round_and_to_fixed_validate_digits() {
    assert_number_msg(&eval_text("(1.2345).round(2)"), 1.23, "round(2) 保留两位");
    assert_number(&eval_text("(1.5).round(0)"), 2.0);
    assert_error(&eval_text("(1.2345).round(999)"));
    assert_error(&eval_text("(1.2345).round(1.5)"));
    assert_eq!(
        eval_text("(3.14159).toFixed(2)"),
        Value::Str("3.14".to_owned())
    );
    assert_error(&eval_text("(3.14159).toFixed(-1)"));
    assert_error(&eval_text("(3.14159).toFixed(101)"));
}

#[test]
fn number_rejects_non_finite_text() {
    assert_number(&eval_text("number(\" 3 \")"), 3.0);
    assert_error(&eval_text("number(\"NaN\")"));
    assert_error(&eval_text("number(\"inf\")"));
    assert_error(&eval_text("number(\"abc\")"));
}

#[test]
fn date_parses_signed_format_and_rejects_garbage() {
    assert_eq!(
        eval_text("date(\"2026-11-23\").format(\"YYYY/MM/DD\")"),
        Value::Str("2026/11/23".to_owned())
    );
    assert_eq!(
        eval_text("date(\"2026-11-23 08:30:00\")"),
        Value::Date(chrono::NaiveDate::from_ymd_opt(2026, 11, 23).unwrap())
    );
    assert_error(&eval_text("date(\"2026-11-23 xyz\")"));
    assert_error(&eval_text("date(\"2026-11-23 08:30:00 extra\")"));
}

#[test]
fn title_preserves_original_whitespace() {
    assert_eq!(
        eval_text("\"hello  world\".title()"),
        Value::Str("Hello  World".to_owned()),
        "每个词首字母大写，但不折叠原有空白"
    );
    assert_eq!(
        eval_text("\"中文 word\".title()"),
        Value::Str("中文 Word".to_owned())
    );
}
