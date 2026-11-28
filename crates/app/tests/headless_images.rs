//! ADR 0019 S2a：app headless 图片 Object Block 集成测试。
//!
//! 真实 `AppShell` + 真实临时 vault（CARGO_TARGET_TMPDIR，不 sleep）+ **真实 PNG 资产**
//! （走 storage 的 `insert_asset` 内容寻址写入），断言：
//!
//! 1. 打开含图片的正文不 panic、不重写源码；
//! 2. 整行独占图片投影成对象（display 只有占位符，不出现 `![...]`）；行高随解码后的
//!    图片尺寸变化；
//! 3. 单击对象只选中块（描边/工具条），不展开源码；点工具条「编辑源码」/ Esc 往返；
//! 4. Delete/Backspace 删除**完整源跨度**（不是删几个字符）；
//! 5. 缺失资产的图片显示“缺失/待同步”占位，正文不动；
//! 6. 混排/行内图片首版保持源码（明确选择，见 editor 的 block 判定）。
//!
//! 像素级外观（DPI、真实窗口）仍必须真机验证；这里证明几何/事务/状态链路。

use std::path::Path;
use std::time::Duration;

use gpui::{
    div, point, px, AppContext as _, Entity, InteractiveElement as _, Modifiers,
    ParentElement as _, ScrollDelta, ScrollEvent, ScrollSource, Styled as _, TestAppContext,
    TouchPhase, VisualTestContext,
};
use menghunote_app::editor::theme;
use menghunote_app::editor::view::{EditorView, ObjectImageState};
use menghunote_app::shell::AppShell;
use menghunote_storage::{
    append_updates, asset_content_hash, insert_asset, load_body_doc, StructureWriter, UpdateRecord,
    Vault,
};
use tempfile::{Builder as TempDirBuilder, TempDir};

/// 6×3 的纯色 PNG：解码后宽 6 高 3（小于编辑区宽度，等比后行高 = 3 + 12）。
fn png_bytes() -> Vec<u8> {
    let buffer = image::RgbaImage::from_pixel(6, 3, image::Rgba([200, 60, 40, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(buffer)
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("测试 PNG 编码失败");
    out.into_inner()
}

fn temp_vault_dir() -> TempDir {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("headless-images-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("创建 target/tmp 下的测试根目录失败");
    TempDirBuilder::new()
        .prefix("vault-")
        .tempdir_in(&root)
        .expect("在 target/tmp 下创建临时目录失败")
}

/// 在空 vault 里建一篇正文（结构 CRDT → 投影 → 正文 A 事务）。
fn seed_note(vault: &Vault, title: &str, text: &str) -> String {
    let mut writer = StructureWriter::open(vault, 1).expect("打开结构写入口失败");
    let seed = writer
        .doc()
        .create_note(title, 1)
        .expect("结构 CRDT 新建笔记失败");
    writer.commit("headless-images-seed").expect("结构提交失败");

    let (doc, head) = load_body_doc(vault, &seed.body_doc_id, 1, None).expect("加载正文文档失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 head VV 失败");
    let update = doc.pending_update(&base).expect("导出正文增量失败");
    append_updates(
        vault,
        &seed.body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-images", update)],
    )
    .expect("A 事务写入正文失败");
    seed.body_doc_id
}

/// 窗口根视图（与 headless_lists 一致：给 AppShell 一个稳定 selector）。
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

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-images".to_owned(), cx));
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
        let shell = host.read(app).shell.clone();
        shell
            .read(app)
            .active_editor_view()
            .expect("打开笔记后必须有活动编辑器视图")
    })
}

/// 等后台解码收敛 + 强制一帧（让 prepaint 用新的图片尺寸重算几何）。
fn settle_images(view: &Entity<EditorView>, cx: &mut VisualTestContext) {
    let settled = cx.update(|_window, app| {
        view.update(app, |view, cx| {
            view.settle_images(Duration::from_secs(10), cx)
        })
    });
    assert!(settled, "图片解码必须在有界时间内收敛");
    // 触发一帧：测试窗口的鼠标移动会走完整的 prepaint/paint。
    let pane = cx
        .debug_bounds("editor-pane")
        .expect("编辑器面板必须画出来");
    cx.simulate_mouse_move(
        gpui::point(
            pane.origin.x + gpui::px(theme::PAD_X + 4.0),
            pane.origin.y + gpui::px(theme::PAD_Y + 4.0),
        ),
        None,
        Modifiers::default(),
    );
    cx.run_until_parked();
}

fn hash_hex(hash: &[u8; 32]) -> String {
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[gpui::test]
async fn image_object_renders_selects_edits_and_deletes_whole_block(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault_path = dir.path().join("vault.sqlite3");
    let vault = Vault::open(&vault_path).expect("打开临时 vault");

    // 真实 PNG 资产（内容寻址）。
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let missing = "0".repeat(64);

    let text = format!(
        "# 图片\n\n![示意](asset://{hash})\n\n说明文字\n\n![缺失](asset://{missing})\n\n前 ![内联](asset://{hash}) 后\n"
    );
    let doc_id = seed_note(&vault, "图片笔记", &text);

    let (host, cx) = open_shell(cx, vault);
    let pane = cx
        .debug_bounds("editor-pane")
        .expect("编辑器面板必须画出来");
    assert!(pane.size.height.as_f32() > 0.0);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    // 1) 投影：整行独占图片是对象；混排行内图片保持源码。
    let display = cx.update(|_window, app| view.read(app).display_text());
    let placeholder = menghunote_editor::OBJECT_PLACEHOLDER;
    assert!(
        display.contains(placeholder),
        "整行独占图片必须投影成占位符：{display:?}"
    );
    assert!(
        !display.contains("![示意]"),
        "对象行不得显示图片源码：{display:?}"
    );
    assert!(
        display.contains("![内联]"),
        "混排行内图片首版保持源码（明确选择）：{display:?}"
    );
    assert!(
        display.contains("说明文字"),
        "普通正文必须原样可见：{display:?}"
    );

    // 2) 状态：真实资产 Ready、假资产 Missing。
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert_eq!(snapshots.len(), 2, "应有两个整行独占图片：{snapshots:?}");
    assert_eq!(snapshots[0].state, ObjectImageState::Ready);
    assert_eq!(snapshots[1].state, ObjectImageState::Missing);
    assert!(!snapshots[0].editing_source);
    assert!(snapshots[0].display.is_some());

    // 3) 行高随图片：6×3 的图片等比后内容高 3px，行高 = 3 + 2×6 = 15 < 正文 22px。
    //    这里通过对象矩形高度断言（绘制/命中/布局同源几何）。
    let rects = cx.update(|_window, app| view.read(app).object_rects());
    assert_eq!(rects.len(), 2, "两个对象都必须可见：{rects:?}");
    let (image_line, image_rect) = rects[0];
    assert_eq!(image_line, 2);
    assert!(
        (image_rect.size.width.as_f32() - 6.0).abs() < 0.5,
        "图片按内容宽度等比：{:?}",
        image_rect.size
    );
    assert!(
        (image_rect.size.height.as_f32() - 3.0).abs() < 0.5,
        "图片按内容宽度等比：{:?}",
        image_rect.size
    );

    // 4) 单击对象：只选中块（描边 + 工具条），不展开源码、不产生对象内部 caret。
    let click = gpui::point(
        image_rect.origin.x + image_rect.size.width / 2.0,
        image_rect.origin.y + image_rect.size.height / 2.0,
    );
    cx.simulate_click(click, Modifiers::default());
    cx.run_until_parked();
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert!(snapshots[0].selected, "单击后对象必须处于选中态");
    assert!(!snapshots[0].editing_source);
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        !display.contains("![示意]"),
        "选中对象不得显示源码：{display:?}"
    );
    assert!(
        cx.debug_bounds("object-toolbar").is_some(),
        "选中对象必须显示悬浮工具条"
    );
    assert!(
        cx.debug_bounds("object-toolbar-edit").is_some(),
        "工具条必须有「编辑源码」按钮"
    );
    assert!(
        cx.debug_bounds("object-toolbar-zoom").is_some(),
        "工具条必须有「放大」按钮"
    );

    // 5) 工具条「编辑源码」→ 显示完整源码；Esc 退出恢复图片。
    let edit_button = cx
        .debug_bounds("object-toolbar-edit")
        .expect("「编辑源码」按钮必须可见");
    cx.simulate_click(
        gpui::point(
            edit_button.origin.x + edit_button.size.width / 2.0,
            edit_button.origin.y + edit_button.size.height / 2.0,
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        display.contains(&format!("![示意](asset://{hash})")),
        "源码模式必须显示完整 Markdown：{display:?}"
    );
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert!(snapshots[0].editing_source);
    assert!(snapshots[0].source_visible);

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        !display.contains("![示意]") && display.contains(placeholder),
        "Esc 必须退出源码模式并恢复图片：{display:?}"
    );

    // F2 同样可以进入源码模式（先点选对象）；点击块外退出（Esc / 点击块外 / Ctrl+Enter）。
    cx.simulate_click(
        gpui::point(
            image_rect.origin.x + image_rect.size.width / 2.0,
            image_rect.origin.y + image_rect.size.height / 2.0,
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.simulate_keystrokes("f2");
    cx.run_until_parked();
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        display.contains(&format!("![示意](asset://{hash})")),
        "F2 在对象目标上必须进入源码模式：{display:?}"
    );
    let editor = cx
        .debug_bounds("editor-current-doc")
        .expect("编辑器正文必须画出来");
    cx.simulate_click(
        gpui::point(
            editor.origin.x + gpui::px(theme::PAD_X + 40.0),
            editor.origin.y + gpui::px(theme::PAD_Y + 10.0),
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        !display.contains("![示意]") && display.contains(placeholder),
        "点击块外必须退出源码模式：{display:?}"
    );

    // 6) 再点选对象后 Backspace：删除**完整源跨度**（一次事务），不留残片。
    let rects = cx.update(|_window, app| view.read(app).object_rects());
    let image_rect = rects
        .iter()
        .find(|(line, _)| *line == 2)
        .map(|(_, rect)| *rect)
        .expect("图片对象必须仍可见");
    cx.simulate_click(
        gpui::point(
            image_rect.origin.x + image_rect.size.width / 2.0,
            image_rect.origin.y + image_rect.size.height / 2.0,
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        !display.contains("![示意]"),
        "删除对象必须连整段 `![示意](...)` 一起删掉：{display:?}"
    );
    // 剩下的 `asset://` 只应来自**混排行内图片**（首版保持源码）。
    assert_eq!(
        display.matches("asset://").count(),
        1,
        "对象源码必须整段删除，不得留下残片：{display:?}"
    );
    assert!(
        display.contains("说明文字"),
        "删除对象不得影响其它正文：{display:?}"
    );
    assert!(
        !display.contains("![缺失]") && display.contains(menghunote_editor::OBJECT_PLACEHOLDER),
        "另一个对象（缺失资产）仍是对象，不得显示源码：{display:?}"
    );

    close_shell(&host, cx);
    // 7) 落库校验：只有目标图片消失，其它正文逐字节保留。
    let vault = Vault::open(&vault_path).expect("重开 vault");
    let (after, _head) = load_body_doc(&vault, &doc_id, 1, None).expect("重放正文失败");
    let after = after.text();
    let expected = format!(
        "# 图片\n\n\n\n说明文字\n\n![缺失](asset://{missing})\n\n前 ![内联](asset://{hash}) 后\n"
    );
    assert_eq!(after, expected, "删除必须只去掉图片那一段源码");
}

#[gpui::test]
async fn backspace_next_to_an_image_selects_the_block_before_deleting(cx: &mut TestAppContext) {
    // ADR 0019 §1：Delete/Backspace **先选块、再删整个源跨度**。
    // 折叠 caret 停在图片之后（上下移动到对象行 → 落在对象末尾）：
    // 第一次 Backspace 只选块，第二次才删。
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let text = format!("正文\n\n![示意](asset://{hash})\n\n结尾\n");
    seed_note(&vault, "退格图片", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    let rects = cx.update(|_window, app| view.read(app).object_rects());
    let (line, rect) = *rects.first().expect("图片对象必须可见");
    assert_eq!(line, 2);
    // 点图片下方的空行，再按 Up 走进对象行（上下移动落在对象末尾，不落进源码）。
    let below = gpui::point(
        rect.origin.x + gpui::px(2.0),
        rect.origin.y + rect.size.height + gpui::px(11.0),
    );
    cx.simulate_click(below, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_keystrokes("up");
    cx.run_until_parked();

    // 第一次 Backspace：只选中块，不改正文。
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    let source = cx.update(|_window, app| view.read(app).source_text());
    assert!(
        source.contains("![示意]"),
        "第一次 Backspace 只能选块，不得删正文：{source:?}"
    );
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert!(
        snapshots[0].selected,
        "第一次 Backspace 后对象必须处于选中态"
    );

    // 第二次 Backspace：删除完整源跨度。
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    let source = cx.update(|_window, app| view.read(app).source_text());
    assert!(
        !source.contains("![示意]") && !source.contains(&hash),
        "第二次 Backspace 必须删掉整段源码：{source:?}"
    );
    assert_eq!(source, "正文\n\n\n\n结尾\n", "只剩空行，不留残片");
    close_shell(&host, cx);
}

#[gpui::test]
async fn wide_image_is_scaled_to_the_editor_width_with_aspect_ratio(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    // 2000×500：比编辑区宽 → 必须缩到内容宽度，并按 4:1 等比。
    let buffer = image::RgbaImage::from_pixel(2000, 500, image::Rgba([10, 120, 200, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(buffer)
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("测试 PNG 编码失败");
    let png = png.into_inner();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    seed_note(&vault, "宽图片", &format!("![宽](asset://{hash})\n"));

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    let pane = cx
        .debug_bounds("editor-pane")
        .expect("编辑器面板必须画出来");
    let rects = cx.update(|_window, app| view.read(app).object_rects());
    let (_, rect) = rects.first().expect("图片对象必须可见");
    let content_width = pane.size.width.as_f32() - theme::PAD_X * 2.0;
    assert!(
        (rect.size.width.as_f32() - content_width).abs() < 1.0,
        "超宽图片必须缩到内容宽度：rect={:?} content={content_width}",
        rect.size
    );
    assert!(
        (rect.size.height.as_f32() - content_width / 4.0).abs() < 1.0,
        "缩放必须保持 4:1 比例：{:?}",
        rect.size
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn text_selection_across_the_image_copies_complete_markdown(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let text = format!("前\n\n![示意](asset://{hash})\n\n后\n");
    seed_note(&vault, "拖选图片", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    let pane = cx
        .debug_bounds("editor-pane")
        .expect("编辑器面板必须画出来");
    // 点第一行 → Home 落到行首 → Shift+Down 逐行扩选，跨过图片对象。
    cx.simulate_click(
        gpui::point(
            pane.origin.x + gpui::px(theme::PAD_X + 2.0),
            pane.origin.y + gpui::px(theme::PAD_Y + 10.0),
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.simulate_keystrokes("home");
    for _ in 0..3 {
        cx.simulate_keystrokes("shift-down");
    }
    cx.run_until_parked();

    // 选区相交 → 对象进入选中态（描边），但仍不显示源码。
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert!(snapshots[0].selected, "文本选区跨过对象必须整体选中对象");
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        !display.contains("![示意]"),
        "选区相交不得展开源码：{display:?}"
    );

    // 复制 → 完整 Markdown（对象按完整源跨度还原）。
    cx.simulate_keystrokes("ctrl-c");
    cx.run_until_parked();
    let copied = cx
        .update(|_window, app| app.read_from_clipboard().and_then(|item| item.text()))
        .expect("Ctrl+C 必须写入剪贴板");
    assert!(
        copied.starts_with("前\n\n"),
        "选区必须从第一行行首开始：{copied:?}"
    );
    assert!(
        copied.contains(&format!("![示意](asset://{hash})")),
        "复制必须包含对象完整 Markdown：{copied:?}"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn missing_image_shows_placeholder_and_does_not_touch_the_body(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault_path = dir.path().join("vault.sqlite3");
    let vault = Vault::open(&vault_path).expect("打开临时 vault");
    let missing = "a".repeat(64);
    let text = format!("正文\n\n![待同步](asset://{missing})\n\n结尾\n");
    let doc_id = seed_note(&vault, "缺失图片", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert_eq!(snapshots.len(), 1);
    assert_eq!(
        snapshots[0].state,
        ObjectImageState::Missing,
        "缺失资产必须降级为占位"
    );
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        !display.contains("![待同步]"),
        "缺失对象也不显示源码：{display:?}"
    );
    assert!(display.contains(menghunote_editor::OBJECT_PLACEHOLDER));

    // 打开/关闭不改写正文。
    close_shell(&host, cx);
    let vault = Vault::open(&vault_path).expect("重开 vault");
    let (after, _head) = load_body_doc(&vault, &doc_id, 1, None).expect("重放正文失败");
    assert_eq!(after.text(), text, "打开/关闭缺失图片的笔记不得改写正文");
}

#[gpui::test]
async fn corrupt_asset_degrades_to_placeholder_without_panicking(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    // 写入坏字节的“图片”资产：解码必须失败并降级，而不是 panic。
    let bad = b"not a png".to_vec();
    let hash = asset_content_hash(&bad);
    insert_asset(&vault, &hash, bad.len() as u64, Some("image/png"), &bad).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let text = format!("![坏图](asset://{hash})\n");
    seed_note(&vault, "坏图片", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].state, ObjectImageState::Failed);
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(display.contains(menghunote_editor::OBJECT_PLACEHOLDER));
    close_shell(&host, cx);
}

#[gpui::test]
async fn image_object_zoom_button_and_second_click_open_overlay(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let text = format!("![示意](asset://{hash})\n");
    seed_note(&vault, "放大图片", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    let rects = cx.update(|_window, app| view.read(app).object_rects());
    let (_, rect) = rects.first().expect("图片对象必须可见");
    let center = gpui::point(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    );
    cx.simulate_click(center, Modifiers::default());
    cx.run_until_parked();
    let zoom = cx
        .debug_bounds("object-toolbar-zoom")
        .expect("「放大」按钮必须可见");
    cx.simulate_click(
        gpui::point(
            zoom.origin.x + zoom.size.width / 2.0,
            zoom.origin.y + zoom.size.height / 2.0,
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("image-zoom-overlay").is_some(),
        "点放大按钮必须打开遮罩"
    );
    assert!(cx.debug_bounds("image-zoom-image").is_some());

    // 点遮罩关闭；图片仍处于选中态，再单击图片应直接打开放大。
    let overlay = cx.debug_bounds("image-zoom-overlay").unwrap();
    cx.simulate_click(overlay.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("image-zoom-overlay").is_none());
    // 遮罩点击会经过编辑器并清掉块选中；重新选中后再点一次才是“第二次单击”。
    cx.simulate_click(center, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_click(center, Modifiers::default());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("image-zoom-overlay").is_some(),
        "已选中的图片再次单击必须放大"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn image_zoom_overlay_wheel_scales_within_bounds_and_does_not_scroll_the_editor(
    cx: &mut TestAppContext,
) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    // 图片在顶部，后面接一段长正文：底层编辑器确实**可滚动**，穿透才会被检测到。
    let body = (0..120)
        .map(|index| format!("行{index}\n"))
        .collect::<String>();
    let text = format!("![示意](asset://{hash})\n\n{body}");
    seed_note(&vault, "遮罩滚轮", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    let rects = cx.update(|_window, app| view.read(app).object_rects());
    let (_, rect) = rects.first().expect("图片对象必须可见");
    cx.simulate_click(rect.center(), Modifiers::default());
    cx.run_until_parked();
    let zoom = cx
        .debug_bounds("object-toolbar-zoom")
        .expect("「放大」按钮必须可见");
    cx.simulate_click(zoom.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("image-zoom-overlay").is_some(),
        "放大按钮必须打开遮罩"
    );
    let before_scale = cx
        .update(|_window, app| view.read(app).image_zoom_scale())
        .expect("遮罩打开时必须有缩放倍率");
    assert!((before_scale - 1.0).abs() < 1e-4, "默认倍率是 1.0");
    let before_scroll = cx.update(|_window, app| view.read(app).scroll_y());
    assert_eq!(before_scroll, 0.0, "起始滚动位置在顶部");

    // 滚轮向下（内容下移 = 编辑器会尝试向下滚）：遮罩只缩小图片，底层不得滚动。
    let canvas = cx
        .debug_bounds("image-zoom-overlay")
        .expect("遮罩")
        .center();
    for _ in 0..3 {
        cx.simulate_event(ScrollEvent {
            position: canvas,
            delta: ScrollDelta::Pixels(point(px(0.0), px(-120.0))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
    }
    cx.run_until_parked();
    let zoomed_out = cx
        .update(|_window, app| view.read(app).image_zoom_scale())
        .expect("遮罩仍打开");
    assert!(zoomed_out < before_scale, "滚轮必须缩放图片：{zoomed_out}");
    assert_eq!(
        cx.update(|_window, app| view.read(app).scroll_y()),
        before_scroll,
        "图片遮罩的滚轮不得穿透到底层编辑器"
    );
    assert!(
        cx.debug_bounds("image-zoom-overlay").is_some(),
        "滚轮缩放不能关闭遮罩"
    );

    // 上界 4.0 / 下界 0.5：滚多少都不越界。
    for _ in 0..120 {
        cx.simulate_event(ScrollEvent {
            position: canvas,
            delta: ScrollDelta::Pixels(point(px(0.0), px(120.0))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
    }
    cx.run_until_parked();
    let max = cx
        .update(|_window, app| view.read(app).image_zoom_scale())
        .expect("遮罩仍打开");
    assert!((max - 4.0).abs() < 1e-4, "放大上限必须夹在 4.0：{max}");
    for _ in 0..240 {
        cx.simulate_event(ScrollEvent {
            position: canvas,
            delta: ScrollDelta::Pixels(point(px(0.0), px(-120.0))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
    }
    cx.run_until_parked();
    let min = cx
        .update(|_window, app| view.read(app).image_zoom_scale())
        .expect("遮罩仍打开");
    assert!((min - 0.5).abs() < 1e-4, "缩小下限必须夹在 0.5：{min}");
    assert_eq!(
        cx.update(|_window, app| view.read(app).scroll_y()),
        before_scroll,
        "连续缩放后底层编辑器仍然没有滚动"
    );

    // Esc 仍然关闭遮罩；图片仍是选中态，再点一次图片可以重新打开。
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("image-zoom-overlay").is_none(),
        "Esc 必须关闭遮罩"
    );
    cx.simulate_click(rect.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("image-zoom-overlay").is_some(),
        "已选中的图片再次单击必须重新打开遮罩"
    );
    let reopened_scale = cx
        .update(|_window, app| view.read(app).image_zoom_scale())
        .expect("重开后仍有倍率");
    assert!((reopened_scale - 1.0).abs() < 1e-4, "重开倍率重置为 1.0");

    // 点击仍然关闭遮罩。
    cx.simulate_click(canvas, Modifiers::default());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("image-zoom-overlay").is_none(),
        "点击遮罩必须关闭"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn paragraph_line_before_image_without_blank_line_still_projects_object(
    cx: &mut TestAppContext,
) {
    // 防回归：上一行是普通文字（中间没有空行）时，图片行仍是独立段落 → Object。
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let text = format!("上一行普通文字\n![紧跟的图](asset://{hash})\n");
    seed_note(&vault, "普通段落图片", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    let display = cx.update(|_window, app| view.read(app).display_text());
    assert_eq!(
        display
            .matches(menghunote_editor::OBJECT_PLACEHOLDER)
            .count(),
        1,
        "普通文字下一行的图片必须投影成对象：{display:?}"
    );
    assert!(
        !display.contains("![紧跟的图]"),
        "对象行不得显示图片源码：{display:?}"
    );
    assert!(
        display.contains("上一行普通文字"),
        "上一行正文必须原样可见：{display:?}"
    );
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert_eq!(snapshots.len(), 1, "必须有一个图片对象：{snapshots:?}");
    let rects = cx.update(|_window, app| view.read(app).object_rects());
    assert_eq!(rects.len(), 1, "图片对象必须有可见几何：{rects:?}");
    assert_eq!(rects[0].0, 1, "对象在第二行（源码行 1）");
    close_shell(&host, cx);
}

#[gpui::test]
async fn task_item_with_lazy_continuation_image_renders_checkbox_and_object(
    cx: &mut TestAppContext,
) {
    // 真实失败场景：图片行是 task item 的 lazy continuation（没有缩进）。
    // 隐藏态只显示复选框（不再有列表圆点），图片行投影成 Object。
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let text = format!("- [ ] 渲染有问题\n![任务里的图](asset://{hash})\n");
    seed_note(&vault, "任务续行图片", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    // 1) 图片行：一个 Object，display 不出现源码。
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        !display.contains("![任务里的图]"),
        "任务项续行里的图片必须投影成对象：{display:?}"
    );
    assert_eq!(
        display
            .matches(menghunote_editor::OBJECT_PLACEHOLDER)
            .count(),
        1,
        "必须有一个 Object 占位：{display:?}"
    );
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert_eq!(snapshots.len(), 1, "必须有一个图片对象：{snapshots:?}");

    // 打开时 caret 默认在 `-` 上：`- [ ]` 作为一个整体 marker 显现源码。
    // 点进正文内容，才进入“只画复选框”的隐藏态。
    let pane = cx
        .debug_bounds("editor-current-doc")
        .expect("编辑器正文必须画出来");
    cx.simulate_click(
        gpui::point(
            pane.origin.x + gpui::px(theme::PAD_X + 70.0),
            pane.origin.y + gpui::px(theme::PAD_Y + 10.0),
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();

    // 2) 任务行：display 以复选框占位开头（不是 bullet），且不显示 `[ ]` 源码。
    // 注意必须在点击之后重新读 display（点击前的 caret=0 状态是完整源码）。
    let display = cx.update(|_window, app| view.read(app).display_text());
    let task_box = menghunote_editor::TASK_BOX_DISPLAY;
    assert!(
        display.starts_with(&format!("{task_box} 渲染有问题")),
        "任务项 display 必须以复选框占位开头：{display:?}"
    );
    assert!(
        !display.contains('•'),
        "任务项不得再画列表圆点：{display:?}"
    );
    assert!(
        !display.contains("[ ]"),
        "隐藏态不得显示任务框源码：{display:?}"
    );
    assert!(
        !display.contains("- ["),
        "隐藏态不得显示列表 marker：{display:?}"
    );

    // 3) 复选框真实可见（点击命中依赖它的 display 区间）。
    let rects = cx.update(|_window, app| view.read(app).task_checkbox_rects());
    assert_eq!(rects.len(), 1, "任务项必须有一个可见复选框：{rects:?}");
    let (item, checked, rect) = rects[0];
    assert_eq!(item, 0, "复选框属于第 0 个 item");
    assert!(!checked, "种子是未勾选状态");
    let pane = cx
        .debug_bounds("editor-current-doc")
        .expect("编辑器正文必须画出来");
    let first_line_top = pane.origin.y + gpui::px(theme::PAD_Y);
    assert!(
        rect.origin.y >= first_line_top
            && rect.origin.y < first_line_top + gpui::px(theme::LINE_HEIGHT),
        "复选框必须画在第 0 行：rect={rect:?} line_top={first_line_top:?}"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn quoted_indented_and_list_continuation_images_project_objects(cx: &mut TestAppContext) {
    // 三种“图片单独一行但前面有构造性前缀”的写法都必须是 Object：
    // 引用续行 / 行首缩进 / 列表续行。
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let text = format!(
        "> 引用文字\n> ![引用图](asset://{hash})\n\n文字\n  ![缩进图](asset://{hash})\n\n- 列表文字\n  ![列表图](asset://{hash})\n"
    );
    seed_note(&vault, "前缀图片", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);

    let display = cx.update(|_window, app| view.read(app).display_text());
    assert_eq!(
        display
            .matches(menghunote_editor::OBJECT_PLACEHOLDER)
            .count(),
        3,
        "三张图都必须投影成对象：{display:?}"
    );
    for alt in ["![引用图]", "![缩进图]", "![列表图]"] {
        assert!(
            !display.contains(alt),
            "对象行不得显示图片源码 {alt}：{display:?}"
        );
    }
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert_eq!(snapshots.len(), 3, "必须有三个图片对象：{snapshots:?}");
    let lines: Vec<usize> = snapshots.iter().map(|snapshot| snapshot.line).collect();
    assert_eq!(lines, vec![1, 4, 7], "对象行号来自源码行：{lines:?}");
    // 三张图都必须有可见几何（display 行 → 布局行映射在三处前缀写法上都成立）。
    let rects = cx.update(|_window, app| view.read(app).object_rects());
    let rect_lines: Vec<usize> = rects.iter().map(|(line, _)| *line).collect();
    assert_eq!(
        rect_lines,
        vec![1, 4, 7],
        "对象几何必须落在自己的源码行：{rects:?}"
    );
    // 对象行必须继承引用/列表的缩进：quoted > list continuation > plain indent。
    let xs: Vec<f32> = rects
        .iter()
        .map(|(_, rect)| rect.origin.x.as_f32())
        .collect();
    assert!(
        xs[0] > xs[1],
        "引用里的图片必须比普通行首缩进更靠右：xs={xs:?}"
    );
    assert!(
        xs[2] > xs[0],
        "列表续行里的图片必须落在内容列（比引用缩进更靠右）：xs={xs:?}"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn ime_composition_in_a_list_keeps_the_checkbox_and_does_not_overlap_the_image(
    cx: &mut TestAppContext,
) {
    // 用户实测：在列表里输入时复选框消失；列表下方有图片时图片会被画到列表行上。
    // 组合期间任务框坐标与对象行都必须映射到临时 display。
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let text = format!("- [ ] 渲染有问题\n![图](asset://{hash})\n");
    seed_note(&vault, "组合中的列表图片", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);
    let pane = cx
        .debug_bounds("editor-current-doc")
        .expect("编辑器正文必须画出来");
    cx.simulate_click(
        gpui::point(
            pane.origin.x + gpui::px(theme::PAD_X + 70.0),
            pane.origin.y + gpui::px(theme::PAD_Y + 10.0),
        ),
        Modifiers::default(),
    );
    cx.run_until_parked();

    // 组合前：复选框在，图片在第二行。
    let before_boxes = cx.update(|_window, app| view.read(app).task_checkbox_rects());
    assert_eq!(before_boxes.len(), 1, "{before_boxes:?}");
    let before_objects = cx.update(|_window, app| view.read(app).object_rects());
    assert_eq!(before_objects.len(), 1, "{before_objects:?}");
    let before_y = before_objects[0].1.origin.y;

    // F8 = 真实 `update_preedit` 路径：在任务行正文里开始 IME 组合。
    cx.simulate_keystrokes("f8");
    cx.run_until_parked();
    assert!(
        cx.update(|_window, app| view.read(app).is_composing()),
        "F8 必须进入组合态"
    );
    let composing_boxes = cx.update(|_window, app| view.read(app).task_checkbox_rects());
    assert_eq!(
        composing_boxes.len(),
        1,
        "IME 组合期间复选框不得消失：{composing_boxes:?}"
    );
    let composing_objects = cx.update(|_window, app| view.read(app).object_rects());
    assert_eq!(composing_objects.len(), 1, "{composing_objects:?}");
    let line_bottom = pane.origin.y + gpui::px(theme::PAD_Y + theme::LINE_HEIGHT);
    assert!(
        composing_objects[0].1.origin.y >= line_bottom - gpui::px(1.0),
        "组合期间图片不得被画到列表行上：image_top={:?} line_bottom={line_bottom:?}",
        composing_objects[0].1.origin.y
    );
    assert!(
        (composing_objects[0].1.origin.y - before_y).as_f32().abs() < 1.0,
        "组合串插在任务行时，图片行顶不应漂移"
    );

    cx.simulate_keystrokes("f10");
    cx.run_until_parked();
    assert!(
        !cx.update(|_window, app| view.read(app).is_composing()),
        "F10 必须取消组合"
    );
    close_shell(&host, cx);
}

/// 点击图片块**之外**的空白（右侧/下方内边距）不能选中块，更不能打开放大；
/// 只有落在块矩形内部才算点击块本身（真机反馈：点块末尾会误触）。
#[gpui::test]
async fn clicking_whitespace_around_an_image_does_not_select_it(cx: &mut TestAppContext) {
    let dir = temp_vault_dir();
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    let png = png_bytes();
    let hash = asset_content_hash(&png);
    insert_asset(&vault, &hash, png.len() as u64, Some("image/png"), &png).expect("写入资产失败");
    let hash = hash_hex(&hash);
    let text = format!("正文\n\n![示意](asset://{hash})\n\n结尾\n");
    seed_note(&vault, "空白点击", &text);

    let (host, cx) = open_shell(cx, vault);
    let view = active_view(&host, cx);
    settle_images(&view, cx);
    let (_, rect) = *cx
        .update(|_window, app| view.read(app).object_rects())
        .first()
        .expect("图片对象必须可见");

    // 右侧空白（同一对象行、块矩形之外）：不得选中，也不得出现工具条。
    let right = point(rect.origin.x + rect.size.width + px(24.0), rect.center().y);
    cx.simulate_click(right, Modifiers::default());
    cx.run_until_parked();
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert!(
        !snapshots[0].selected,
        "块右侧空白不能选中图片：{snapshots:?}"
    );
    assert!(
        cx.debug_bounds("object-toolbar").is_none(),
        "块右侧空白不能出现对象工具条"
    );

    // 下方空白（对象行内边距/下一行）：同样不得选中。
    let below = point(rect.center().x, rect.origin.y + rect.size.height + px(4.0));
    cx.simulate_click(below, Modifiers::default());
    cx.run_until_parked();
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert!(
        !snapshots[0].selected,
        "块下方空白不能选中图片：{snapshots:?}"
    );

    // 块内部仍然要能选中（不能把正常点击也挡掉）。
    cx.simulate_click(rect.center(), Modifiers::default());
    cx.run_until_parked();
    let snapshots = cx.update(|_window, app| view.read(app).object_snapshots());
    assert!(
        snapshots[0].selected,
        "块内部点击必须选中图片：{snapshots:?}"
    );
}
