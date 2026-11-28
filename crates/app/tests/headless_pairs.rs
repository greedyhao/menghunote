//! 选区上成对符号自动补齐的 app 输入集成测试（真实 `AppShell` + 平台文本输入路径）。
//!
//! 规则本身在 `menghunote_app::editor::pair` 的纯函数里单测；这里是接线证明：
//!
//! 1. 非空选区上输入 `(` `[` `{` `<` `` ` ``：源码变成 `open + 选区 + close`，
//!    选区保留在**内层**文本上，一次 `Ctrl+Z` 恢复（一个按键 = 一个撤销组）；
//! 2. 折叠 caret 输入 `(` 不配对（普通插入）；
//! 3. 围栏代码块内的选区输入 `(` 不配对（普通替换，不破坏结构）。
//!
//! 纪律（AGENTS.md §6）：临时目录一律 `CARGO_TARGET_TMPDIR`；收敛点只用
//! `run_until_parked()`；真实键盘/IME/DPI 仍必须 Windows 真机验收。

use std::path::Path;

use gpui::{
    div, point, px, AppContext as _, Entity, InteractiveElement as _, Modifiers, MouseButton,
    ParentElement as _, Styled as _, TestAppContext, VisualTestContext,
};
use menghunote_app::editor::view::EditorView;
use menghunote_app::shell::AppShell;
use menghunote_storage::{append_updates, load_body_doc, StructureWriter, UpdateRecord, Vault};
use tempfile::{Builder as TempDirBuilder, TempDir};

struct ShellHost {
    shell: Entity<AppShell>,
}

impl gpui::Render for ShellHost {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        div()
            .size_full()
            .debug_selector(|| "app-shell-host".to_string())
            .child(self.shell.clone())
    }
}

fn temp_vault_dir() -> TempDir {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("headless-pairs-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("创建 target/tmp 下的测试根目录失败");
    TempDirBuilder::new()
        .prefix("vault-")
        .tempdir_in(&root)
        .expect("在 target/tmp 下创建临时目录失败")
}

fn seed_note(vault: &Vault, title: &str, text: &str) {
    let mut writer = StructureWriter::open(vault, 1).expect("打开结构写入口失败");
    let seed = writer
        .doc()
        .create_note(title, 1)
        .expect("结构 CRDT 新建笔记失败");
    writer.commit("headless-pairs-seed").expect("结构提交失败");
    let (doc, head) = load_body_doc(vault, &seed.body_doc_id, 1, None).expect("加载正文失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 head VV 失败");
    let update = doc.pending_update(&base).expect("导出正文增量失败");
    append_updates(
        vault,
        &seed.body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-pairs", update)],
    )
    .expect("A 事务写入正文失败");
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-pairs".to_owned(), cx));
        ShellHost { shell }
    });
    cx.run_until_parked();
    (host, cx)
}

fn close_shell(host: &Entity<ShellHost>, cx: &mut VisualTestContext) {
    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

fn active_view(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Entity<EditorView> {
    cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .active_editor_view()
            .expect("打开笔记后必须有活动编辑器视图")
    })
}

fn source_of(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
    cx.update(|_window, app| view.read(app).source_text())
}

fn selection_of(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (usize, usize) {
    cx.update(|_window, app| {
        let selection = view.read(app).selection();
        (selection.anchor().get(), selection.head().get())
    })
}

/// 源码字节 → 可点击的窗口坐标（字符左边界左侧 0.5px，行顶 + 8px）。
fn point_at_byte(
    view: &Entity<EditorView>,
    byte: usize,
    cx: &mut VisualTestContext,
) -> gpui::Point<gpui::Pixels> {
    let origin = cx
        .update(|window, app| view.read(app).point_for_source_byte(byte, window))
        .unwrap_or_else(|| panic!("源码字节 {byte} 必须能换算成窗口坐标"));
    point(origin.x - px(0.5), origin.y + px(8.0))
}

fn shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::default()
    }
}

fn click_at(view: &Entity<EditorView>, byte: usize, cx: &mut VisualTestContext) {
    let position = point_at_byte(view, byte, cx);
    cx.simulate_click(position, Modifiers::default());
    cx.run_until_parked();
}

fn shift_click_at(view: &Entity<EditorView>, byte: usize, cx: &mut VisualTestContext) {
    let position = point_at_byte(view, byte, cx);
    cx.simulate_mouse_down(position, MouseButton::Left, shift());
    cx.run_until_parked();
    cx.simulate_mouse_up(position, MouseButton::Left, shift());
    cx.run_until_parked();
}

#[gpui::test]
async fn typing_a_pair_on_a_selection_wraps_it_with_one_undo_step(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "配对包裹", "abc");

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);

    // 每个符号一轮：全选 → 输入 → 断言包裹 + 内层选区 → 一次撤销恢复。
    for (typed, open, close) in [
        ("(", "(", ")"),
        ("[", "[", "]"),
        ("{", "{", "}"),
        ("<", "<", ">"),
        ("`", "`", "`"),
    ] {
        cx.simulate_keystrokes("ctrl-a");
        cx.run_until_parked();
        assert_eq!(selection_of(&view, cx), (0, 3), "Ctrl+A 先选中 abc");

        cx.simulate_input(typed);
        cx.run_until_parked();
        assert_eq!(
            source_of(&view, cx),
            format!("{open}abc{close}"),
            "选区上输入 {typed:?} 必须包裹而不是替换"
        );
        assert_eq!(
            selection_of(&view, cx),
            (1, 4),
            "包裹后选区必须保留在内层文本上（{typed:?}）"
        );

        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert_eq!(
            source_of(&view, cx),
            "abc",
            "一次 Ctrl+Z 恢复（一个按键 = 一个撤销组，{typed:?}）"
        );
    }

    close_shell(&host, cx);
}

#[gpui::test]
async fn typing_a_pair_with_a_collapsed_caret_is_a_plain_insert(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "折叠输入", "abc");

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    assert_eq!(selection_of(&view, cx), (0, 0), "打开笔记时是折叠 caret");

    cx.simulate_input("(");
    cx.run_until_parked();
    assert_eq!(
        source_of(&view, cx),
        "(abc",
        "折叠 caret 输入 `(` 是普通插入（不配对）"
    );
    assert_eq!(selection_of(&view, cx), (1, 1), "caret 在插入的字符之后");

    close_shell(&host, cx);
}

#[gpui::test]
async fn typing_a_pair_inside_a_fenced_code_block_is_a_plain_replace(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "代码块内配对", "```\nabc\n```\n");

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);

    // 选中围栏里的 `ab`（源码字节 4..6；避开行尾换行，落点确定）。
    click_at(&view, 4, cx);
    shift_click_at(&view, 6, cx);
    assert_eq!(selection_of(&view, cx), (4, 6), "选中代码块内容");

    cx.simulate_input("(");
    cx.run_until_parked();
    assert_eq!(
        source_of(&view, cx),
        "```\n(c\n```\n",
        "代码块内输入 `(` 不配对：普通替换选区，不补 `)`"
    );

    close_shell(&host, cx);
}
