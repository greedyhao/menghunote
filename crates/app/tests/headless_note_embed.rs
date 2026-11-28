//! 普通笔记转写 `![[note]]` 的 headless 集成测试。
//!
//! 第一版：整行块 + 固定高度只读转写，点击任意处打开目标笔记；目标缺失/自嵌入
//! 只写占位文案；子视图禁止继续嵌套转写，避免循环。

use std::path::Path;

use gpui::{
    div, AppContext as _, Entity, InteractiveElement as _, Modifiers, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext,
};
use menghunote_app::editor::view::EditorView;
use menghunote_app::shell::AppShell;
use menghunote_storage::{append_updates, load_body_doc, StructureWriter, UpdateRecord, Vault};
use tempfile::{Builder as TempDirBuilder, TempDir};

struct ShellHost {
    shell: Entity<AppShell>,
}

impl Render for ShellHost {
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

fn temp_vault(prefix: &str) -> (TempDir, Vault) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "headless-note-embed-{prefix}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("创建 target/tmp 失败");
    let dir = TempDirBuilder::new()
        .prefix("case-")
        .tempdir_in(&root)
        .expect("创建临时目录失败");
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    (dir, vault)
}

fn write_body(vault: &Vault, body_doc_id: &str, text: &str) {
    let (doc, head) = load_body_doc(vault, body_doc_id, 1, None).expect("加载正文失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 VV 失败");
    let update = doc.pending_update(&base).expect("导出增量失败");
    append_updates(
        vault,
        body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-note-embed", update)],
    )
    .expect("A 事务写入正文失败");
}

fn seed_note(vault: &Vault, title: &str, text: &str) -> String {
    let mut writer = StructureWriter::open(vault, 1).expect("打开结构写入口失败");
    let seed = writer
        .doc()
        .create_note(title, 1)
        .expect("结构 CRDT 新建笔记失败");
    writer
        .commit("headless-note-embed-seed")
        .expect("结构提交失败");
    write_body(vault, &seed.body_doc_id, text);
    seed.node_id
}

fn tree_row(vault: &Vault, title: &str) -> usize {
    let tree = menghunote_storage::list_tree_sorted(vault, menghunote_storage::TreeSort::NameAsc)
        .expect("读树失败");
    tree.iter()
        .position(|entry| entry.title == title)
        .unwrap_or_else(|| {
            panic!(
                "找不到「{title}」：{:?}",
                tree.iter().map(|e| &e.title).collect::<Vec<_>>()
            )
        })
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-note-embed".to_owned(), cx));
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
            .expect("打开笔记后必须有活动编辑器视图")
    })
}

fn open_entry(
    vault: &Vault,
    host: &Entity<ShellHost>,
    cx: &mut VisualTestContext,
    title: &str,
) -> Entity<EditorView> {
    let index = tree_row(vault, title);
    let shell = cx.update(|_window, app| host.read(app).shell.clone());
    cx.update(|_window, app| {
        shell.update(app, |shell, cx| shell.open_note_by_index(index, cx));
    });
    cx.run_until_parked();
    active_view(host, cx)
}

#[gpui::test]
async fn note_embed_renders_readonly_transcription_and_opens_target(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("render");
    seed_note(&vault, "目标笔记", "# 标题\n\n正文段落\n");
    seed_note(&vault, "入口", "![[目标笔记]]\n");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_entry(&vault, &host, cx, "入口");
    cx.run_until_parked();

    let (keys, child_display) = cx.update(|_window, app| {
        let keys = view.read(app).embedded_note_keys();
        let display = view
            .read(app)
            .embedded_note(&keys[0])
            .map(|child| child.read(app).display_text())
            .unwrap_or_default();
        (keys, display)
    });
    assert_eq!(keys.len(), 1, "必须注入一个转写子视图");
    assert!(
        child_display.contains("正文段落"),
        "转写必须显示目标正文：{child_display:?}"
    );

    // 点转写块任意位置 → 打开目标笔记。
    let rect = cx
        .update(|_window, app| view.read(app).object_rects())
        .into_iter()
        .find(|(line, _)| *line == 0)
        .map(|(_, rect)| rect)
        .expect("转写块必须有矩形");
    cx.simulate_click(rect.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_window, app| host.read(app).shell.read(app).active_note_title()),
        Some("目标笔记".to_owned()),
        "点转写必须打开目标笔记"
    );
}

#[gpui::test]
async fn note_embed_zoom_button_expands_without_opening_target(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("zoom");
    seed_note(&vault, "目标笔记", "# 标题\n\n正文段落\n");
    seed_note(&vault, "入口", "![[目标笔记]]\n");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_entry(&vault, &host, cx, "入口");
    cx.run_until_parked();

    let key = "目标笔记\u{1f}0".to_string();
    let selector: &'static str = Box::leak(format!("note-embed-zoom-{key}").into_boxed_str());
    let height = |cx: &mut VisualTestContext, view: &Entity<EditorView>| {
        cx.update(|_window, app| view.read(app).object_rects())
            .into_iter()
            .find(|(line, _)| *line == 0)
            .map(|(_, rect)| rect.size.height.as_f32())
            .expect("转写块必须有矩形")
    };

    let before = height(cx, &view);
    let bounds = cx
        .debug_bounds(selector)
        .expect("转写块右上角必须有放大按钮");
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
    let expanded = height(cx, &view);
    let state = cx.update(|_window, app| view.read(app).note_embed_expanded(&key));
    assert!(state, "点击放大按钮必须切换展开态");
    assert!(
        expanded > before + 200.0,
        "放大按钮必须加高转写块：{before} -> {expanded}"
    );
    assert_eq!(
        cx.update(|_window, app| host.read(app).shell.read(app).active_note_title()),
        Some("入口".to_owned()),
        "点放大按钮不能打开目标笔记"
    );

    let bounds = cx.debug_bounds(selector).expect("展开后放大按钮仍在");
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
    let collapsed = height(cx, &view);
    assert!(
        collapsed <= before + 1.0,
        "再次点击必须恢复 360px：{expanded} -> {collapsed}"
    );
    assert_eq!(
        cx.update(|_window, app| host.read(app).shell.read(app).active_note_title()),
        Some("入口".to_owned())
    );
}

#[gpui::test]
async fn missing_note_embed_shows_error_and_keeps_source(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("missing");
    seed_note(&vault, "入口", "![[不存在]]\n");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_entry(&vault, &host, cx, "入口");
    cx.run_until_parked();

    let (keys, error) = cx.update(|_window, app| {
        let view = view.read(app);
        (
            view.embedded_note_keys(),
            view.note_embed_error("不存在\u{1f}0").map(str::to_owned),
        )
    });
    assert!(keys.is_empty(), "缺失目标不能注入子视图");
    assert_eq!(error.as_deref(), Some("笔记不存在"));
    assert_eq!(
        cx.update(|_window, app| view.read(app).source_text()),
        "![[不存在]]\n",
        "转写失败不得改正文"
    );
    assert_eq!(
        cx.update(|_window, app| host.read(app).shell.read(app).active_note_title()),
        Some("入口".to_owned())
    );
}

#[gpui::test]
async fn note_embed_does_not_recurse_into_target_embeds(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("cycle");
    seed_note(&vault, "目标笔记", "![[入口]]\n");
    seed_note(&vault, "入口", "![[目标笔记]]\n");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_entry(&vault, &host, cx, "入口");
    cx.run_until_parked();

    let keys = cx.update(|_window, app| view.read(app).embedded_note_keys());
    assert_eq!(keys.len(), 1, "只允许一层转写，不能递归：{keys:?}");
    assert_eq!(
        cx.update(|_window, app| host.read(app).shell.read(app).active_note_title()),
        Some("入口".to_owned())
    );
}

#[gpui::test]
async fn self_note_embed_shows_error_without_second_session(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("self");
    seed_note(&vault, "入口", "![[入口]]\n");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_entry(&vault, &host, cx, "入口");
    cx.run_until_parked();

    let (keys, error) = cx.update(|_window, app| {
        let view = view.read(app);
        (
            view.embedded_note_keys(),
            view.note_embed_error("入口\u{1f}0").map(str::to_owned),
        )
    });
    assert!(keys.is_empty(), "自嵌入不能开第二个会话");
    assert_eq!(error.as_deref(), Some("正在编辑的笔记不能嵌套转写"));
    assert_eq!(
        cx.update(|_window, app| host.read(app).shell.read(app).active_note_title()),
        Some("入口".to_owned())
    );
}
