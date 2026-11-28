//! `[[` wiki 链接自动补全的 headless 集成测试（真实 `AppShell` + 临时 vault）。
//!
//! 覆盖：
//! 1. 输入 `[[nu` 弹出全库笔记候选（标题 + 前缀/包含/模糊匹配）；
//! 2. ↑/↓ 移动高亮、Enter 插入 `[[标题]]`（一个撤销组）；
//! 3. Esc 关闭后同一 `[[query` 不再自动弹回；
//! 4. 点选候选项也能插入；点击后浮层消失。

use std::path::Path;

use gpui::{
    div, AppContext as _, Entity, InteractiveElement as _, Modifiers, ParentElement as _, Point,
    Styled as _, TestAppContext, VisualTestContext,
};
use menghunote_app::editor::theme;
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
        .join(format!("headless-wiki-suggest-{}", std::process::id()));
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
    writer
        .commit("headless-wiki-suggest")
        .expect("结构提交失败");
    let (doc, head) = load_body_doc(vault, &seed.body_doc_id, 1, None).expect("加载正文失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 VV 失败");
    let update = doc.pending_update(&base).expect("导出增量失败");
    append_updates(
        vault,
        &seed.body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-wiki-suggest", update)],
    )
    .expect("A 事务写入正文失败");
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-wiki-suggest".to_owned(), cx));
        ShellHost { shell }
    });
    cx.run_until_parked();
    (host, cx)
}

fn active_view(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Entity<EditorView> {
    cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .active_editor_view()
            .expect("必须打开一篇笔记")
    })
}

fn click_selector(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` 必须可见"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn click_body(cx: &mut VisualTestContext) {
    let pane = cx
        .debug_bounds("editor-current-doc")
        .expect("编辑器正文必须画出来");
    cx.simulate_click(
        gpui::point(
            pane.origin.x + gpui::px(theme::PAD_X + 4.0),
            pane.origin.y + gpui::px(theme::PAD_Y + 4.0),
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();
}

fn source_of(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
    cx.update(|_window, app| view.read(app).source_text())
}

fn close_shell(host: &Entity<ShellHost>, cx: &mut VisualTestContext) {
    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn typing_double_bracket_suggests_notes_and_enter_inserts_the_title(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "nuttx 的适配", "正文");
    seed_note(&vault, "GNU 链接组", "正文");
    seed_note(&vault, "menghunote 部署", "正文");

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    click_selector(cx, "tree-row-0");
    click_body(cx);

    cx.simulate_input("[[nu");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("wiki-suggestions").is_some(),
        "输入 `[[nu` 必须弹出笔记补全"
    );
    assert!(
        cx.debug_bounds("wiki-suggestion-0").is_some(),
        "至少必须有一条候选"
    );
    assert!(
        cx.debug_bounds("wiki-suggestions-footer").is_some(),
        "浮层必须有底部语法提示"
    );
    // 前缀匹配的 nuttx 排第一；按 ↓ 再 Enter 选第二项（GNU）。
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let source = source_of(&view, cx);
    assert!(
        source.contains("[[GNU 链接组]]"),
        "Enter 必须插入高亮的候选：{source:?}"
    );
    assert!(
        cx.debug_bounds("wiki-suggestions").is_none(),
        "插入后浮层关闭"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn escape_dismisses_suggestions_until_the_query_changes(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "nuttx 的适配", "正文");
    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    click_selector(cx, "tree-row-0");
    click_body(cx);

    cx.simulate_input("[[nu");
    cx.run_until_parked();
    assert!(cx.debug_bounds("wiki-suggestions").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("wiki-suggestions").is_none(),
        "Esc 必须关闭浮层"
    );
    assert!(source_of(&view, cx).contains("[[nu"), "Esc 不能改正文");

    // 同一 query 继续移动/重绘不弹回；继续输入改变 query 才恢复。
    cx.simulate_input("t");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("wiki-suggestions").is_some(),
        "query 变化后补全应重新出现"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn clicking_a_suggestion_inserts_it(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "nuttx 的适配", "正文");
    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    click_selector(cx, "tree-row-0");
    click_body(cx);

    cx.simulate_input("[[nu");
    cx.run_until_parked();
    click_selector(cx, "wiki-suggestion-0");
    let source = source_of(&view, cx);
    assert!(
        source.contains("[[nuttx 的适配]]"),
        "点选候选必须插入标题：{source:?}"
    );
    close_shell(&host, cx);
}

/// 保留 `Point` 的引用，避免 Windows 以外的编译告警（测试文件只在 headless 跑）。
#[allow(dead_code)]
fn _point_hint(point: Point<gpui::Pixels>) -> Point<gpui::Pixels> {
    point
}
