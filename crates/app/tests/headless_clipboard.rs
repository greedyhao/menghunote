//! 正文键盘/剪贴板与标题一致性的 app headless 集成测试（真实 `AppShell` + 临时 vault）。
//!
//! 覆盖（全部走 `EditorView::on_key_down` 与元素层鼠标事件，**不 sleep**）：
//!
//! 1. `Ctrl+A`：全选正文；有 frontmatter 时从 `body_start` 开始（隐藏的 `---`/属性
//!    不进选区），空文档不 panic；
//! 2. `Ctrl+X`：复制文本 + 删除（一次撤销组，一次 `Ctrl+Z` 恢复）；无选区时
//!    不写剪贴板；
//! 3. IME 组合态（F8 组合、F10 取消）下 `Ctrl+A` 不改变选区；
//! 4. 选中图片对象 `Ctrl+C`：系统剪贴板含**图片字节**（与原始 PNG 逐字节相同）+
//!    本应用 Markdown 文本项；未选中图片时普通选区复制仍是纯文本。
//!
//! 纪律（AGENTS.md §6）：临时目录一律 `CARGO_TARGET_TMPDIR`；收敛点只用
//! `run_until_parked()`；真实键盘/IME/DPI 仍必须 Windows 真机验收。

use std::path::Path;
use std::time::Duration;

use gpui::{
    div, point, px, AppContext as _, ClipboardEntry, ClipboardItem, Entity,
    InteractiveElement as _, Modifiers, MouseButton, ParentElement as _, Styled as _,
    TestAppContext, VisualTestContext,
};
use menghunote_app::editor::clipboard::MARKDOWN_METADATA_PREFIX;
use menghunote_app::editor::theme;
use menghunote_app::editor::view::EditorView;
use menghunote_app::shell::AppShell;
use menghunote_editor::SourceByte;
use menghunote_storage::{
    append_updates, asset_content_hash, insert_asset, load_body_doc, StructureWriter, UpdateRecord,
    Vault,
};
use tempfile::{Builder as TempDirBuilder, TempDir};

/// 窗口根视图（给 `AppShell` 一个稳定 selector）。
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
        .join(format!("headless-clipboard-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("创建 target/tmp 下的测试根目录失败");
    TempDirBuilder::new()
        .prefix("vault-")
        .tempdir_in(&root)
        .expect("在 target/tmp 下创建临时目录失败")
}

/// 在空 vault 里建一篇正文（结构 CRDT → 投影 → 正文 A 事务）。
fn seed_note(vault: &Vault, title: &str, text: &str) {
    let mut writer = StructureWriter::open(vault, 1).expect("打开结构写入口失败");
    let seed = writer
        .doc()
        .create_note(title, 1)
        .expect("结构 CRDT 新建笔记失败");
    writer
        .commit("headless-clipboard-seed")
        .expect("结构提交失败");
    let (doc, head) = load_body_doc(vault, &seed.body_doc_id, 1, None).expect("加载正文失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 head VV 失败");
    let update = doc.pending_update(&base).expect("导出正文增量失败");
    append_updates(
        vault,
        &seed.body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-clipboard", update)],
    )
    .expect("A 事务写入正文失败");
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-clipboard".to_owned(), cx));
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

/// 当前选区两端（scalar 序号）。
fn selection_of(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (usize, usize) {
    cx.update(|_window, app| {
        let selection = view.read(app).selection();
        (selection.anchor().get(), selection.head().get())
    })
}

fn scalar_of_byte(source: &str, byte: usize) -> usize {
    SourceByte::new(byte)
        .to_scalar(source)
        .expect("测试用字节必须是 scalar 边界")
        .get()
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

/// Shift+单击：从当前 anchor 把 head 扩到 `byte`（mouse-up 才提交）。
fn shift_click_at(view: &Entity<EditorView>, byte: usize, cx: &mut VisualTestContext) {
    let position = point_at_byte(view, byte, cx);
    cx.simulate_mouse_down(position, MouseButton::Left, shift());
    cx.run_until_parked();
    cx.simulate_mouse_up(position, MouseButton::Left, shift());
    cx.run_until_parked();
}

fn clipboard_item(cx: &mut VisualTestContext) -> Option<ClipboardItem> {
    cx.read_from_clipboard()
}

fn clipboard_text(cx: &mut VisualTestContext) -> Option<String> {
    clipboard_item(cx).and_then(|item| item.text())
}

#[gpui::test]
async fn ctrl_a_selects_the_body_and_skips_hidden_frontmatter(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let source = "---\ntitle: 属性\n---\n正文第一行\n第二行\n";
    seed_note(&vault, "全选正文", source);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    assert_eq!(source_of(&view, cx), source, "种子正文必须原样加载");

    let body_start = menghunote_editor::model::frontmatter::parse(source)
        .expect("必须有 frontmatter")
        .body_start;
    assert!(body_start > 0, "测试文档必须真的带 frontmatter");

    cx.simulate_keystrokes("ctrl-a");
    cx.run_until_parked();
    assert_eq!(
        selection_of(&view, cx),
        (
            scalar_of_byte(source, body_start),
            scalar_of_byte(source, source.len())
        ),
        "Ctrl+A 必须从正文起点开始（隐藏的 `---`/属性行不能进选区）"
    );

    // 一次撤销不应把正文还原/删掉（Ctrl+A 只改选区、不产生编辑）。
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(source_of(&view, cx), source, "Ctrl+A 不得产生任何编辑");

    close_shell(&host, cx);
}

#[gpui::test]
async fn ctrl_a_on_an_empty_document_is_a_collapsed_selection(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "空文档", "");

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.run_until_parked();
    assert_eq!(selection_of(&view, cx), (0, 0), "空文档全选是折叠选区");
    assert_eq!(source_of(&view, cx), "", "空文档全选不改正文");

    close_shell(&host, cx);
}

#[gpui::test]
async fn ctrl_x_copies_and_deletes_once_then_a_single_undo_restores(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "剪切", "abcdef");

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    // 选出 "bcd"（scalar 1..4）。
    click_at(&view, 1, cx);
    shift_click_at(&view, 4, cx);
    assert_eq!(selection_of(&view, cx), (1, 4));

    cx.simulate_keystrokes("ctrl-x");
    cx.run_until_parked();
    assert_eq!(source_of(&view, cx), "aef", "Ctrl+X 删除选区");
    assert_eq!(
        clipboard_text(cx),
        Some("bcd".to_owned()),
        "Ctrl+X 先把选区源码写进剪贴板"
    );
    // 元数据语义与 Ctrl+C 一致：本应用 Markdown 文本。
    let item = clipboard_item(cx).expect("剪贴板必须有内容");
    let string = item
        .entries()
        .iter()
        .find_map(|entry| match entry {
            ClipboardEntry::String(string) => Some(string),
            _ => None,
        })
        .expect("必须有文本项");
    assert_eq!(
        string.metadata.as_deref(),
        Some(MARKDOWN_METADATA_PREFIX),
        "剪切必须带本应用 Markdown 元数据前缀"
    );

    // 一次撤销组：一次 Ctrl+Z 恢复原正文。
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(
        source_of(&view, cx),
        "abcdef",
        "一次 Ctrl+Z 恢复被剪掉的文本"
    );

    close_shell(&host, cx);
}

#[gpui::test]
async fn ctrl_x_without_a_selection_does_not_touch_the_clipboard(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "无选区剪切", "abcdef");

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    assert_eq!(selection_of(&view, cx), (0, 0), "初始是折叠 caret");
    // 哨兵：剪贴板里先放一段文本，剪切 no-op 不能覆盖它。
    cx.write_to_clipboard(ClipboardItem::new_string("哨兵".to_owned()));

    cx.simulate_keystrokes("ctrl-x");
    cx.run_until_parked();
    assert_eq!(source_of(&view, cx), "abcdef", "无选区剪切不得改正文");
    assert_eq!(
        clipboard_text(cx),
        Some("哨兵".to_owned()),
        "无选区剪切不得写剪贴板"
    );

    close_shell(&host, cx);
}

#[gpui::test]
async fn ctrl_a_does_not_change_the_selection_during_ime_composition(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    seed_note(&vault, "组合态全选", "abcdef");

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    assert_eq!(selection_of(&view, cx), (0, 0));

    // 与 headless_ime_preedit 同法：F8 只开始组合（preedit 只进 overlay，不进正文）。
    cx.simulate_keystrokes("f8");
    cx.run_until_parked();
    assert!(
        cx.update(|_window, app| view.read(app).is_composing()),
        "F8 后必须处于 IME 组合态"
    );
    cx.simulate_keystrokes("ctrl-a");
    cx.run_until_parked();
    assert_eq!(
        selection_of(&view, cx),
        (0, 0),
        "组合态 Ctrl+A 不得抢输入法的按键（选区不变）"
    );
    assert_eq!(source_of(&view, cx), "abcdef", "组合态 Ctrl+A 不得改正文");

    // 收尾：F10 取消组合（不产生编辑）。
    cx.simulate_keystrokes("f10");
    cx.run_until_parked();
    assert!(!cx.update(|_window, app| view.read(app).is_composing()));
    assert_eq!(source_of(&view, cx), "abcdef");

    close_shell(&host, cx);
}

// ---------------------------------------------------------------------------
// 图片直接复制
// ---------------------------------------------------------------------------

fn png_bytes() -> Vec<u8> {
    let buffer = image::RgbaImage::from_pixel(6, 3, image::Rgba([200, 60, 40, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(buffer)
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("测试 PNG 编码失败");
    out.into_inner()
}

fn hash_hex(hash: &[u8; 32]) -> String {
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 等后台解码收敛 + 强制一帧（让 prepaint 用新的图片尺寸重算几何）。
fn settle_images(view: &Entity<EditorView>, cx: &mut VisualTestContext) {
    let settled = cx.update(|_window, app| {
        view.update(app, |view, cx| {
            view.settle_images(Duration::from_secs(10), cx)
        })
    });
    assert!(settled, "图片解码必须在有界时间内收敛");
    let pane = cx
        .debug_bounds("editor-pane")
        .expect("编辑器面板必须画出来");
    cx.simulate_mouse_move(
        point(
            pane.origin.x + px(theme::PAD_X + 4.0),
            pane.origin.y + px(theme::PAD_Y + 4.0),
        ),
        None,
        Modifiers::default(),
    );
    cx.run_until_parked();
}

#[gpui::test]
async fn ctrl_c_on_a_selected_image_puts_the_raw_bytes_and_markdown_on_the_clipboard(
    cx: &mut TestAppContext,
) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let markdown = format!("![示意](asset://{hash})");
    seed_note(&vault, "复制图片", &format!("正文\n\n{markdown}\n"));

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    // 点选图片对象（对象行 = 源码第 2 行）。
    let rect = cx
        .update(|_window, app| {
            view.read(app)
                .object_rects()
                .into_iter()
                .find(|(line, _)| *line == 2)
                .map(|(_, rect)| rect)
        })
        .expect("图片对象必须画出矩形");
    cx.simulate_click(
        point(
            rect.origin.x + rect.size.width / 2.0,
            rect.origin.y + rect.size.height / 2.0,
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();

    cx.simulate_keystrokes("ctrl-c");
    cx.run_until_parked();

    let item = clipboard_item(cx).expect("Ctrl+C 必须写剪贴板");
    let image_bytes = item
        .entries()
        .iter()
        .find_map(|entry| match entry {
            ClipboardEntry::Image(image) => Some(image.bytes().to_vec()),
            _ => None,
        })
        .expect("选中图片复制时剪贴板必须含图片条目");
    assert_eq!(image_bytes, png, "剪贴板图片必须与资产原始 PNG 逐字节相同");

    let text = item
        .entries()
        .iter()
        .find_map(|entry| match entry {
            ClipboardEntry::String(string) => Some(string),
            _ => None,
        })
        .expect("同时必须带本应用 Markdown 文本项（粘回来能还原 Markdown）");
    assert_eq!(text.text, markdown, "文本项是该图片的完整 Markdown 源码");
    assert_eq!(
        text.metadata.as_deref(),
        Some(MARKDOWN_METADATA_PREFIX),
        "文本项带本应用元数据前缀"
    );
    assert_eq!(
        cx.update(|_window, app| view.read(app).link_notice_text().map(str::to_owned)),
        Some("已复制图片".to_owned()),
        "成功复制图片后要有一次性提示"
    );

    // 未选中图片时的普通选区复制仍然是纯文本（不带图片条目）。
    click_at(&view, 0, cx);
    shift_click_at(&view, 6, cx);
    assert_eq!(selection_of(&view, cx), (0, 2), "选中「正文」两个 scalar");
    cx.simulate_keystrokes("ctrl-c");
    cx.run_until_parked();
    let item = clipboard_item(cx).expect("Ctrl+C 必须写剪贴板");
    assert!(
        !item
            .entries()
            .iter()
            .any(|entry| matches!(entry, ClipboardEntry::Image(_))),
        "普通文本复制不得带图片条目：{:?}",
        item.entries()
    );
    assert_eq!(
        item.text(),
        Some("正文".to_owned()),
        "普通选区复制仍是选区源码文本"
    );

    close_shell(&host, cx);
}
