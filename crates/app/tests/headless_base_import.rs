//! 外部 `.base` 文件导入（headless，真实 `AppShell` + 临时 vault）。
//!
//! 覆盖 ADR 0027 M5 互操作：
//! 1. 导入外部 `.base` → 新建同名 `.base` 笔记、正文逐字节一致、导入后直接打开；
//! 2. 「导入 → 导出」：导出文件字节与源文件**完全相同**（`.base` 不追加 `.md`、
//!    不补尾换行）；
//! 3. 同名再导入追加 ` 2`（不覆盖已有笔记）；
//! 4. 非法 YAML / 非 `.base` / 非法 UTF-8 / 空 stem 一律拒绝且**不建笔记**。
//!
//! 纪律（AGENTS.md §6）：临时目录用 `CARGO_TARGET_TMPDIR`；收敛点只用
//! `run_until_parked()`（不 sleep、不依赖系统时间/窗口焦点）。

use std::path::{Path, PathBuf};

use gpui::{
    div, AppContext as _, Entity, ExternalPaths, FileDropEvent, InteractiveElement as _, Modifiers,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext,
};
use menghunote_app::bases::BaseMode;
use menghunote_app::export::export_vault;
use menghunote_app::shell::{AppShell, BaseImportError};
use menghunote_storage::{list_tree, load_body_doc, Vault};
use tempfile::{Builder as TempDirBuilder, TempDir};

/// 窗口根视图（给 `AppShell` 一个稳定 selector）。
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

fn temp_dir(prefix: &str) -> TempDir {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "headless-base-import-{prefix}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("创建 target/tmp 失败");
    TempDirBuilder::new()
        .prefix("case-")
        .tempdir_in(&root)
        .expect("创建临时目录失败")
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-base-import".to_owned(), cx));
        ShellHost { shell }
    });
    cx.run_until_parked();
    (host, cx)
}

fn shell_of(cx: &mut VisualTestContext, host: &Entity<ShellHost>) -> Entity<AppShell> {
    cx.update(|_window, app| host.read(app).shell.clone())
}

fn write_input(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("写导入源文件失败");
    path
}

/// 调一次公开入口（与 Lead 后续接 UI 的路径完全一致）。
fn import(
    shell: &Entity<AppShell>,
    cx: &mut VisualTestContext,
    path: &Path,
) -> Result<String, BaseImportError> {
    cx.update(|_window, app| shell.update(app, |shell, cx| shell.import_base_file(path, cx)))
}

fn sidebar_titles(shell: &Entity<AppShell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_window, app| {
        shell
            .read(app)
            .sidebar_titles()
            .into_iter()
            .map(str::to_owned)
            .collect()
    })
}

fn notice(shell: &Entity<AppShell>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_window, app| shell.read(app).notice_text().map(str::to_owned))
}

/// 按标题从存储里读正文原始字节（导出取的是 `BodyDoc::text()`，口径一致）。
fn body_bytes(vault: &Vault, title: &str) -> Vec<u8> {
    let tree = list_tree(vault).expect("读结构树失败");
    let entry = tree
        .iter()
        .find(|entry| entry.title == title)
        .unwrap_or_else(|| {
            let titles: Vec<&str> = tree.iter().map(|entry| entry.title.as_str()).collect();
            panic!("结构树里没有「{title}」：{titles:?}")
        });
    let doc_id = entry.body_doc_id.as_deref().expect("笔记必须有正文文档 ID");
    let (doc, _head) = load_body_doc(vault, doc_id, 1, None).expect("加载正文失败");
    doc.text().into_bytes()
}

#[gpui::test]
fn import_preserves_bytes_and_exports_identically(cx: &mut TestAppContext) {
    let dir = temp_dir("roundtrip");
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    // 故意**不带**尾换行：`.base` 按逐字节原样往返，不套 Markdown 的尾换行惯例。
    let source = "filters:\n  and:\n    - file.inFolder(\"项目\")\n# 中文注释：原样保留\nviews:\n  - type: table\n    name: 数据库\n    order:\n      - file.name";
    let input = write_input(dir.path(), "Board.base", source.as_bytes());
    let (host, cx) = open_shell(cx, vault.clone());
    let shell = shell_of(cx, &host);

    let title = import(&shell, cx, &input).expect("导入应成功");
    assert_eq!(title, "Board.base");
    cx.run_until_parked();

    // 1) 侧栏出现新笔记，且导入后直接打开（`.base` 进 BaseView 表格模式）。
    assert!(
        sidebar_titles(&shell, cx).iter().any(|t| t == "Board.base"),
        "侧栏必须有导入的笔记：{:?}",
        sidebar_titles(&shell, cx)
    );
    assert_eq!(
        cx.update(|_window, app| shell.read(app).active_note_title()),
        Some("Board.base".to_owned())
    );
    let snapshot = cx.update(|_window, app| {
        shell
            .read(app)
            .active_base_view()
            .expect("`.base` 文档必须有 BaseView")
            .read(app)
            .snapshot()
    });
    assert_eq!(snapshot.mode, BaseMode::Table);
    assert_eq!(snapshot.columns, vec!["name"]);
    assert_eq!(notice(&shell, cx).as_deref(), Some("已导入「Board.base」"));

    // 2) 落库正文逐字节一致。
    assert_eq!(
        body_bytes(&vault, "Board.base"),
        source.as_bytes(),
        "导入正文必须逐字节等于源文件"
    );

    // 3) 再导出：文件名 `Board.base`、字节完全相同（不追加 `.md`、不补尾换行）。
    let out = dir.path().join("export");
    let report = export_vault(&vault, &out).expect("导出失败");
    assert_eq!(report.succeeded, 1, "失败：{:?}", report.failures);
    assert!(
        report.failures.is_empty(),
        "不应有失败：{:?}",
        report.failures
    );
    assert_eq!(
        std::fs::read(out.join("Board.base")).expect("读导出文件失败"),
        source.as_bytes(),
        "导入 → 导出必须逐字节往返"
    );
    assert!(
        !out.join("Board.base.md").exists(),
        "`.base` 不能导出成 `.md`"
    );
}

#[gpui::test]
fn second_import_appends_suffix_and_never_overwrites(cx: &mut TestAppContext) {
    let dir = temp_dir("duplicate");
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let first = "views:\n  - type: table";
    let second = "views:\n  - type: cards";
    let input = write_input(dir.path(), "Board.base", first.as_bytes());
    let (host, cx) = open_shell(cx, vault.clone());
    let shell = shell_of(cx, &host);

    assert_eq!(import(&shell, cx, &input).expect("首次导入"), "Board.base");
    cx.run_until_parked();
    // 改源文件内容再导入一次：同名 → `Board 2.base`，已有正文不动。
    std::fs::write(&input, second.as_bytes()).expect("改写源文件失败");
    assert_eq!(
        import(&shell, cx, &input).expect("二次导入"),
        "Board 2.base"
    );
    cx.run_until_parked();

    assert_eq!(body_bytes(&vault, "Board.base"), first.as_bytes());
    assert_eq!(body_bytes(&vault, "Board 2.base"), second.as_bytes());
    let titles = sidebar_titles(&shell, cx);
    assert_eq!(titles.len(), 2, "两次导入应产生两篇笔记：{titles:?}");
    assert!(titles.iter().any(|title| title == "Board.base"));
    assert!(titles.iter().any(|title| title == "Board 2.base"));

    // 导出两条：后缀加在扩展名之前，且字节分别对应两次导入的源文件。
    let out = dir.path().join("export");
    let report = export_vault(&vault, &out).expect("导出失败");
    assert_eq!(report.succeeded, 2, "失败：{:?}", report.failures);
    assert_eq!(
        std::fs::read(out.join("Board.base")).expect("读 Board.base 失败"),
        first.as_bytes()
    );
    assert_eq!(
        std::fs::read(out.join("Board 2.base")).expect("读 Board 2.base 失败"),
        second.as_bytes()
    );
}

#[gpui::test]
fn invalid_inputs_create_no_notes(cx: &mut TestAppContext) {
    let dir = temp_dir("reject");
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let (host, cx) = open_shell(cx, vault.clone());
    let shell = shell_of(cx, &host);

    // 非法 YAML（列表未闭合）。
    let broken = write_input(dir.path(), "Broken.base", b"views: [\n");
    let error = import(&shell, cx, &broken).expect_err("非法 YAML 必须被拒");
    assert!(error.to_string().contains("YAML"), "{error}");
    // 非 `.base` 扩展名。
    let text = write_input(dir.path(), "notes.txt", b"views: []");
    let error = import(&shell, cx, &text).expect_err("非 .base 必须被拒");
    assert!(error.to_string().contains("不是 .base"), "{error}");
    // 非法 UTF-8。
    let garbled = write_input(dir.path(), "Garbled.base", b"\xff\xfe\x00views: []");
    let error = import(&shell, cx, &garbled).expect_err("非法 UTF-8 必须被拒");
    assert!(error.to_string().contains("UTF-8"), "{error}");
    // 去掉扩展名后没有标题。
    let empty = write_input(dir.path(), ".base", b"views: []");
    let error = import(&shell, cx, &empty).expect_err("空 stem 必须被拒");
    assert!(error.to_string().contains("没有标题"), "{error}");
    // 文件不存在（读文件失败）。
    let missing = dir.path().join("Missing.base");
    let error = import(&shell, cx, &missing).expect_err("不存在的文件必须被拒");
    assert!(error.to_string().contains("读取"), "{error}");

    cx.run_until_parked();
    assert!(
        list_tree(&vault)
            .expect("读结构树失败")
            .iter()
            .all(|entry| !entry.is_note()),
        "失败路径不得创建任何笔记"
    );
    assert!(sidebar_titles(&shell, cx).is_empty());
    // 最近一次失败提示走 notice（UI 可见），并说明原因。
    let notice = notice(&shell, cx).expect("失败应有侧栏提示");
    assert!(notice.contains("导入 .base 失败"), "{notice}");
}

#[gpui::test]
fn sidebar_drop_imports_base_and_ignores_other_extensions(cx: &mut TestAppContext) {
    let dir = temp_dir("drop");
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let source = "views:\n  - type: list\n    name: 列表";
    let base_path = write_input(dir.path(), "Dropped.base", source.as_bytes());
    let ignored = write_input(dir.path(), "Ignored.txt", "不是 .base，必须忽略".as_bytes());
    let (host, cx) = open_shell(cx, vault.clone());
    let shell = shell_of(cx, &host);

    // 真实拖拽是鼠标手势：先把输入模态从键盘切回鼠标（`hitbox.is_hovered` 在键盘
    // 模态下恒为 false），再注入平台文件拖放的 Entered → Pending → Submit。
    let drop_at = cx.debug_bounds("sidebar").expect("侧栏必须画出来").center();
    cx.simulate_mouse_move(drop_at, None, Modifiers::default());
    cx.run_until_parked();
    let payload = ExternalPaths(
        vec![ignored.clone(), base_path.clone()]
            .into_iter()
            .collect(),
    );
    cx.simulate_event(FileDropEvent::Entered {
        position: drop_at,
        paths: payload.clone(),
    });
    cx.simulate_event(FileDropEvent::Pending { position: drop_at });
    cx.simulate_event(FileDropEvent::Submit { position: drop_at });
    cx.run_until_parked();

    // 只导入 `.base`：正文逐字节一致、自动打开；`.txt` 静默忽略（不建笔记）。
    assert_eq!(body_bytes(&vault, "Dropped.base"), source.as_bytes());
    assert_eq!(
        cx.update(|_window, app| shell.read(app).active_note_title()),
        Some("Dropped.base".to_owned())
    );
    let tree = list_tree(&vault).expect("读结构树失败");
    assert!(
        tree.iter().all(|entry| entry.title != "Ignored.txt"),
        "非 .base 拖入必须静默忽略：{:?}",
        tree.iter().map(|entry| &entry.title).collect::<Vec<_>>()
    );
    assert_eq!(
        tree.iter().filter(|entry| entry.is_note()).count(),
        1,
        "只应创建一篇笔记"
    );
}
