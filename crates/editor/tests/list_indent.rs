//! ADR 0019 S1 后续：Tab / Shift+Tab 列表缩进的纯模型契约。
//!
//! 覆盖：同层首个 item 不接管、缩进到上一个同级 item 的内容列、有序列表 3 空格、
//! 子树上移、引用前缀保留、续行/空白行、多行选区、IME 守卫、代码块不接管。

mod support;

use menghunote_editor::{EditorController, EditorError, Selection, UnicodeScalar};

fn open(source: &str) -> EditorController {
    EditorController::open(support::snapshot(source)).expect("打开测试快照失败")
}

fn set_caret(controller: &mut EditorController, scalar: usize) {
    controller
        .set_caret(UnicodeScalar::new(scalar))
        .expect("caret 必须合法");
}

/// 文本里第 `line` 行（0 起）内容末尾的 scalar 下标（最后一个换行之前）。
fn line_end(source: &str, line: usize) -> usize {
    let mut current = 0usize;
    for (byte, value) in source.bytes().enumerate() {
        if value == b'\n' {
            if current == line {
                return source[..byte].chars().count();
            }
            current += 1;
        }
    }
    source.chars().count()
}

#[test]
fn tab_indents_item_under_previous_sibling() {
    let source = "- a\n- b\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 1));
    let request = controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生一个 EditRequest");
    assert_eq!(request.edits.len(), 1, "一次 Tab 只能有一个 ScalarEdit");
    assert_eq!(controller.source_text(), "- a\n  - b\n");
    // caret 跟着原文本右移 2：仍停在 b 的内容末尾。
    assert_eq!(controller.selection().head().get(), 9);
}

#[test]
fn tab_indents_ordered_item_to_the_content_column_three() {
    let source = "1. a\n2. b\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 1));
    controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(
        controller.source_text(),
        "1. a\n   2. b\n",
        "有序 item 的内容列是 3（`1. `），子列表必须缩进 3 空格"
    );
}

#[test]
fn tab_indents_nested_item_one_more_level() {
    let source = "- a\n  - b\n  - c\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 2));
    controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(controller.source_text(), "- a\n  - b\n    - c\n");
}

#[test]
fn tab_shifts_the_whole_subtree() {
    let source = "- a\n- b\n  - c\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 1));
    controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(
        controller.source_text(),
        "- a\n  - b\n    - c\n",
        "子项必须跟着父项一起右移，层级不能断"
    );
}

#[test]
fn tab_on_first_item_is_a_noop_but_is_still_handled() {
    let source = "- a\n- b\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 0));
    assert!(controller.list_tab_applies(), "首个 item 仍要吞掉 Tab");
    assert!(
        controller.list_indent(false).expect("不报错").is_none(),
        "没有上一个同级 item，不能凭空缩进"
    );
    assert_eq!(controller.source_text(), source);
}

#[test]
fn tab_on_plain_paragraph_is_not_handled() {
    let source = "plain\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 0));
    assert!(!controller.list_tab_applies());
    assert!(controller.list_indent(false).expect("不报错").is_none());
    assert_eq!(controller.source_text(), source);
}

#[test]
fn shift_tab_outdents_nested_item_to_parent_marker_column() {
    let source = "- a\n  - b\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 1));
    let request = controller
        .list_indent(true)
        .expect("Shift+Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(request.edits.len(), 1);
    assert_eq!(controller.source_text(), "- a\n- b\n");
    assert_eq!(controller.selection().head().get(), 7, "caret 跟着行首左移");
}

#[test]
fn shift_tab_on_top_level_item_is_a_noop() {
    let source = "- a\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 0));
    assert!(controller.list_indent(true).expect("不报错").is_none());
    assert_eq!(controller.source_text(), source);
}

#[test]
fn tab_keeps_blockquote_prefix() {
    let source = "> - a\n> - b\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 1));
    controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(
        controller.source_text(),
        "> - a\n>   - b\n",
        "缩进只能加在引用前缀之后"
    );
}

#[test]
fn tab_indents_task_items_too() {
    let source = "- [ ] a\n- [ ] b\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 1));
    controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(controller.source_text(), "- [ ] a\n  - [ ] b\n");
}

#[test]
fn tab_shifts_indented_continuation_lines() {
    let source = "- a\n- b\n  line2\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 2));
    controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(
        controller.source_text(),
        "- a\n  - b\n    line2\n",
        "续行属于 item，必须一起平移（hanging indent 保持）"
    );
}

#[test]
fn tab_with_multiline_selection_indents_each_selected_item() {
    let source = "- a\n- b\n- c\n";
    let mut controller = open(source);
    // 选中第 2、3 行（`- b` 起，到 `- c` 内容末尾）。
    let from = source.find("- b").expect("第二行");
    let to = source.find("- c").expect("第三行") + "- c".len();
    controller
        .set_selection(Selection::new(
            UnicodeScalar::new(source[..from].chars().count()),
            UnicodeScalar::new(source[..to].chars().count()),
        ))
        .expect("选区合法");
    let request = controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(request.edits.len(), 2, "每行一个行首插入，仍是同一个请求");
    assert_eq!(controller.source_text(), "- a\n  - b\n  - c\n");
    assert_eq!(controller.selection().start().get(), 6);
    assert_eq!(controller.selection().end().get(), 15);
}

#[test]
fn tab_does_not_handle_code_lines_inside_a_list() {
    let source = "- a\n  ```\n  code\n  ```\n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 2));
    assert!(
        !controller.list_tab_applies(),
        "代码块行里的 Tab 属于文本输入，不能平移整个 item"
    );
    assert!(controller.list_indent(false).expect("不报错").is_none());
    assert_eq!(controller.source_text(), source);
}

#[test]
fn tab_is_rejected_during_ime_composition() {
    let mut controller = open("- a\n- b\n");
    let end = controller.source_text().chars().count() - 1;
    set_caret(&mut controller, end);
    controller.set_preedit("nihao").expect("进入组合");
    let error = controller
        .list_indent(false)
        .expect_err("IME 组合期间不得触发结构动作");
    assert!(matches!(error, EditorError::PreeditActive), "{error:?}");
    controller.clear_preedit();
    assert_eq!(controller.source_text(), "- a\n- b\n", "被拒后 source 不变");
}

#[test]
fn tab_on_empty_plain_item_without_a_sibling_list_is_a_noop() {
    // CommonMark：空普通列表项不能打断上一段的段落。把 `- ` 缩进成 `  - ` 会被
    // 解析成上一项的续行文本（item 消失），所以这里宁可不改正文。
    let source = "- a\n- \n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 1));
    assert!(controller.list_tab_applies(), "仍要吞掉这次 Tab");
    assert!(
        controller.list_indent(false).expect("不报错").is_none(),
        "空普通项不能缩进到不存在的子列表"
    );
    assert_eq!(controller.source_text(), source);
}

#[test]
fn tab_on_empty_task_item_as_first_child_works() {
    // 任务项带 `[ ]` 内容，可以打断段落，因此首个子项也能正常缩进。
    let source = "- a\n- [ ] \n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 1));
    controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(controller.source_text(), "- a\n  - [ ] \n");
}

#[test]
fn tab_on_empty_plain_item_under_an_existing_sublist_works() {
    // 上一项已经有一个子项 → 目标层级已经打开，空普通项可以成为同层 item。
    let source = "- a\n  - b\n- \n";
    let mut controller = open(source);
    set_caret(&mut controller, line_end(source, 2));
    controller
        .list_indent(false)
        .expect("Tab 不应失败")
        .expect("应产生请求");
    assert_eq!(controller.source_text(), "- a\n  - b\n  - \n");
}
