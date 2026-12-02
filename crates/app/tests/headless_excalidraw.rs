//! 画布笔记（`.excalidraw`）+ Excalidraw 编辑器覆盖层的 headless 集成测试。
//!
//! 覆盖（真实 `AppShell` + 临时 vault + `#[gpui::test]`，**不 sleep**）：
//!
//! 1. 侧栏「画布」新建 `未命名画布.excalidraw`（重名追加 ` 2`…，后缀仍在最后）
//!    并直接打开覆盖层；
//! 2. 覆盖层里的场景（通过 `load_scene_json` 注入矩形，不模拟画布点击）保存后
//!    **活动 `EditorView` 的源文**变成合法 `.excalidraw` JSON；
//! 3. 「关闭（不保存）」丢弃改动，正文一个字节都不动；
//! 4. 重新打开画布笔记能读回保存的场景；
//! 5. 普通笔记不出现覆盖层。
//!
//! 纪律（AGENTS.md §6）：临时目录一律 `CARGO_TARGET_TMPDIR`；收敛点只用
//! `run_until_parked()`（不 sleep、不依赖系统时间/窗口焦点）。

use std::path::Path;

use gpui::{
    div, point, px, size, AppContext as _, Entity, InteractiveElement as _, Modifiers, MouseButton,
    NavigationDirection, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext,
};
use menghunote_app::drawing::DrawingOverlay;
use menghunote_app::editor::view::ObjectImageState;
use menghunote_app::shell::AppShell;
use menghunote_storage::{
    append_updates, list_notes, list_tree_sorted, load_body_doc, materialize_body,
    MaterializeOutcome, StructureWriter, TreeSort, UpdateRecord, Vault,
};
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
        "headless-excalidraw-{prefix}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("创建 target/tmp 失败");
    TempDirBuilder::new()
        .prefix("case-")
        .tempdir_in(&root)
        .expect("创建临时目录失败")
}

fn temp_vault(prefix: &str) -> (TempDir, Vault) {
    let dir = temp_dir(prefix);
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    (dir, vault)
}

/// 正文 A 事务：把 `text` 写进已存在的 body doc（与 `headless_templates` 同一条路径）。
fn write_body(vault: &Vault, body_doc_id: &str, text: &str) {
    let (doc, head) = load_body_doc(vault, body_doc_id, 1, None).expect("加载正文失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 VV 失败");
    let update = doc.pending_update(&base).expect("导出增量失败");
    append_updates(
        vault,
        body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-excalidraw", update)],
    )
    .expect("A 事务写入正文失败");
}

/// 建一篇普通笔记（标题 + 正文），返回节点 ID。
fn seed_note(vault: &Vault, title: &str, text: &str) -> String {
    let mut writer = StructureWriter::open(vault, 1).expect("打开结构写入口失败");
    let seed = writer
        .doc()
        .create_note(title, 1)
        .expect("结构 CRDT 新建笔记失败");
    writer
        .commit("headless-excalidraw-seed")
        .expect("结构提交失败");
    write_body(vault, &seed.body_doc_id, text);
    seed.node_id
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-excalidraw".to_owned(), cx));
        ShellHost { shell }
    });
    cx.run_until_parked();
    (host, cx)
}

fn click_selector(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` 必须可见"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn active_view(
    host: &Entity<ShellHost>,
    cx: &mut VisualTestContext,
) -> Entity<menghunote_app::editor::view::EditorView> {
    cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .active_editor_view()
            .expect("打开笔记后必须有活动编辑器视图")
    })
}

fn source_of(
    view: &Entity<menghunote_app::editor::view::EditorView>,
    cx: &mut VisualTestContext,
) -> String {
    cx.update(|_window, app| view.read(app).source_text())
}

fn overlay_open(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> bool {
    cx.update(|_window, app| host.read(app).shell.read(app).drawing_overlay_open())
}

fn overlay_entity(
    host: &Entity<ShellHost>,
    cx: &mut VisualTestContext,
) -> Option<Entity<DrawingOverlay>> {
    cx.update(|_window, app| host.read(app).shell.read(app).drawing_overlay_entity())
}

fn overlay_scene_json(overlay: &Entity<DrawingOverlay>, cx: &mut VisualTestContext) -> String {
    cx.update(|_window, app| overlay.read(app).scene_json(app).expect("场景必须能序列化"))
}

/// 一个最小 `.excalidraw` 场景（一个矩形）：注入用、也用来模拟“另一台设备写回的正文”。
fn rectangle_scene_json() -> String {
    scene_json_with_rect(12.0, 24.0)
}

/// 指定左上角坐标的矩形场景（冲突用例要能区分“本机的笔”和“远端的笔”）。
fn scene_json_with_rect(x: f64, y: f64) -> String {
    let mut scene = gpui_excalidraw::core::scene::Scene::new();
    scene.add(gpui_excalidraw::core::factory::new_rectangle(
        x,
        y,
        120.0,
        80.0,
        &gpui_excalidraw::core::factory::ElementOptions::default(),
    ));
    gpui_excalidraw::scene_to_json(&scene, &gpui_excalidraw::core::scene::AppState::default())
        .expect("序列化注入场景失败")
}

/// 直接把一个场景写进 vendor 编辑器：**不要**走 `DrawingOverlay::load_scene_json`——
/// 那会把打开时的基准一起重置（`dirty == false`），模拟不出"用户画了但没保存"。
fn inject_scene_json(overlay: &Entity<DrawingOverlay>, json: &str, cx: &mut VisualTestContext) {
    let editor = cx.update(|_window, app| overlay.read(app).editor_entity());
    cx.update(|_window, app| {
        editor.update(app, |editor, _| {
            editor.load_scene_json(json).expect("注入场景失败");
        });
    });
    cx.run_until_parked();
}

/// 注入一个矩形（模拟用户在画布上画了一笔；不模拟画布点击——vendor 的命中用
/// 窗口坐标，headless 下不可靠）。
fn inject_rectangle(overlay: &Entity<DrawingOverlay>, cx: &mut VisualTestContext) {
    inject_scene_json(overlay, &rectangle_scene_json(), cx);
}

/// 画一帧：`run_until_parked` 不负责重绘，而 `debug_bounds`/预览请求都发生在帧里。
fn force_frame(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

/// 一个明显更大的矩形场景：预览尺寸会随之变化，方便断言"内容真的换了"。
fn large_rectangle_scene_json() -> String {
    let mut scene = gpui_excalidraw::core::scene::Scene::new();
    scene.add(gpui_excalidraw::core::factory::new_rectangle(
        0.0,
        0.0,
        900.0,
        700.0,
        &gpui_excalidraw::core::factory::ElementOptions::default(),
    ));
    gpui_excalidraw::scene_to_json(&scene, &gpui_excalidraw::core::scene::AppState::default())
        .expect("序列化大场景失败")
}

/// 模拟"另一台设备写回正文"：整篇替换 + 追加更新 + 物化（发 `BodyMaterialized`）。
///
/// 物化事件是内嵌画布预览失效的信号；真实远端路径由 `DevLocal` 的
/// `materialize_changed_bodies` 发同一个事件。
fn replace_body_externally(vault: &Vault, title: &str, text: &str, peer: u64) {
    let entry = list_notes(vault)
        .expect("读笔记失败")
        .into_iter()
        .find(|entry| entry.title == title)
        .unwrap_or_else(|| panic!("找不到目标笔记「{title}」"));
    let note_id = entry.note_id.clone().expect("笔记必须有 note_id");
    let doc_id = entry.body_doc_id.clone().expect("笔记必须有正文 doc");
    let (doc, head) = load_body_doc(vault, &doc_id, peer, None).expect("加载正文失败");
    let chars = doc.text().chars().count();
    doc.replace_scalars(0, chars, text)
        .expect("整篇替换正文失败");
    let base = head.version_vector().expect("解码 head VV 失败");
    let update = doc.pending_update(&base).expect("导出正文增量失败");
    let seq = head.head_seq + 1;
    append_updates(
        vault,
        &doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-excalidraw-remote", update)],
    )
    .expect("A 事务写入正文失败");
    let outcome = materialize_body(vault, &note_id, &doc_id, seq, peer).expect("物化外部更新失败");
    assert!(
        matches!(outcome, MaterializeOutcome::Applied { .. }),
        "外部更新必须真的物化（{outcome:?}）"
    );
}

/// 侧栏（目录优先 + 文件名 A-Z）里标题对应的先序下标。
fn tree_row(vault: &Vault, title: &str) -> usize {
    list_tree_sorted(vault, TreeSort::NameAsc)
        .expect("读树失败")
        .iter()
        .position(|entry| entry.title == title)
        .unwrap_or_else(|| panic!("结构树里找不到「{title}」"))
}

fn scene_element_count(json: &str) -> usize {
    gpui_excalidraw::json_to_scene(json)
        .expect("场景 JSON 必须合法")
        .0
        .len()
}

#[gpui::test]
async fn external_body_update_refreshes_the_open_canvas_without_reopening(cx: &mut TestAppContext) {
    // 用户在 A 设备改画布 → 同步到 B；B 的这篇画布**开着**，不重开笔记也必须
    // 跟着更新（真机反馈：以前只有关掉文再打开才看到内容）。
    let (_dir, vault) = temp_vault("remote-refresh");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    let view = active_view(&host, cx);
    assert_eq!(
        scene_element_count(&overlay_scene_json(&overlay, cx)),
        0,
        "新建画布是空场景"
    );

    // 模拟另一台设备写回的正文（等价于 dev-sync adopt 落到活动视图）。
    let remote = rectangle_scene_json();
    view.update(cx, |view, cx| {
        assert!(
            view.replace_source_text(&remote, cx),
            "外部正文写回必须成功"
        );
    });

    // 跑一拍画布跟踪：覆盖层应当跟随外部正文刷新。
    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| assert!(shell.drawing_tick(cx)))
    });
    cx.run_until_parked();

    assert_eq!(
        scene_element_count(&overlay_scene_json(&overlay, cx)),
        1,
        "打开的画布必须跟随外部更新出现矩形（不用重开笔记）"
    );
    assert!(overlay_open(&host, cx), "跟随刷新不能关闭覆盖层");
}

#[gpui::test]
async fn panning_the_canvas_is_not_dirty_and_still_follows_remote_updates(cx: &mut TestAppContext) {
    // 只是拖着/缩放看画布不是"改动"：不能自动写回正文，也不能让远端更新被当成冲突。
    let (_dir, vault) = temp_vault("canvas-pan");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    let view = active_view(&host, cx);
    let editor = cx.update(|_window, app| overlay.read(app).editor_entity());
    cx.update(|_window, app| {
        editor.update(app, |editor, _| {
            editor.document.zoom = 2.0;
            editor.document.scroll = gpui_excalidraw::Point::new(120.0, 64.0);
        });
    });
    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| {
            assert!(shell.drawing_tick(cx));
        })
    });
    cx.run_until_parked();
    assert_eq!(source_of(&view, cx), "", "平移/缩放不能把空画布写成正文");
    let dirty = cx.update(|_window, app| overlay.read(app).dirty(app));
    assert!(!dirty, "平移/缩放不算画布改动");

    // 视口变化之后，远端更新仍然跟随刷新（不会被误判成冲突而卡住）。
    let remote = rectangle_scene_json();
    view.update(cx, |view, cx| {
        assert!(view.replace_source_text(&remote, cx));
    });
    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| {
            assert!(shell.drawing_tick(cx));
        })
    });
    cx.run_until_parked();
    assert_eq!(
        scene_element_count(&overlay_scene_json(&overlay, cx)),
        1,
        "平移过视口也必须能跟随远端更新"
    );
}

#[gpui::test]
async fn a_dirty_canvas_keeps_local_ink_and_does_not_overwrite_remote_updates(
    cx: &mut TestAppContext,
) {
    // 本机还有未保存笔迹时收到远端更新：不能拿远端覆盖本机，也不能在后台
    // 静默反写远端。
    let (_dir, vault) = temp_vault("canvas-conflict");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    let view = active_view(&host, cx);
    // 本机的笔在 (300, 400)，远端写回的笔在 (12, 24)：只数元素个数区分不了谁赢。
    inject_scene_json(&overlay, &scene_json_with_rect(300.0, 400.0), cx);

    let remote = rectangle_scene_json();
    view.update(cx, |view, cx| {
        assert!(view.replace_source_text(&remote, cx));
    });
    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| {
            assert!(shell.drawing_tick(cx));
        })
    });
    cx.run_until_parked();

    let local = gpui_excalidraw::json_to_scene(&overlay_scene_json(&overlay, cx))
        .expect("场景 JSON 必须合法")
        .0;
    assert_eq!(local.len(), 1, "本机的矩形必须保留（不能被远端覆盖掉）");
    assert_eq!(
        local.elements[0].base().x,
        300.0,
        "保留下来的必须是本机那一笔（x=300），不是远端写回的 x=12"
    );
    assert_eq!(
        source_of(&view, cx),
        remote,
        "冲突时后台刷新必须暂停，不能拿本机场景静默覆盖远端正文"
    );
    assert!(overlay_open(&host, cx));
}

#[gpui::test]
async fn new_drawing_opens_overlay_and_saves_scene_json(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("save");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    // 启动打开的是排序后的第一篇（普通笔记）：没有覆盖层。
    assert!(!overlay_open(&host, cx), "普通笔记不能出现画布覆盖层");
    assert!(
        cx.debug_bounds("drawing-overlay").is_none(),
        "普通笔记不能渲染覆盖层"
    );

    // 侧栏「画布」：新建并直接打开覆盖层。
    click_selector(cx, "sidebar-new-drawing");
    assert!(overlay_open(&host, cx), "新建画布后必须打开覆盖层");
    let bounds = cx
        .debug_bounds("drawing-overlay")
        .expect("覆盖层必须画出来");
    assert!(
        bounds.size.width.as_f32() > 0.0 && bounds.size.height.as_f32() > 0.0,
        "覆盖层必须有真实尺寸：{bounds:?}"
    );
    // 画布像普通笔记一样只占内容区，侧栏保持可见。
    let sidebar = cx.debug_bounds("sidebar").expect("侧栏必须画出来");
    assert!(
        bounds.origin.x >= sidebar.origin.x + sidebar.size.width,
        "覆盖层必须只占内容区（侧栏右边界 {:.1}，覆盖层左边界 {:.1}）",
        (sidebar.origin.x + sidebar.size.width).as_f32(),
        bounds.origin.x.as_f32()
    );
    assert!(
        cx.debug_bounds("drawing-editor").is_some(),
        "`drawing-editor` 必须填满内容区"
    );
    assert!(
        cx.debug_bounds("drawing-title").is_some(),
        "bar 标题必须可见"
    );

    // 新建的标题必须仍是画布笔记（序号在后缀**之前**）。
    let tree = list_tree_sorted(&vault, TreeSort::NameAsc).expect("读树失败");
    let titles: Vec<&str> = tree.iter().map(|entry| entry.title.as_str()).collect();
    assert!(
        titles.contains(&"未命名画布.excalidraw"),
        "新建画布标题必须带后缀：{titles:?}"
    );

    // 打开时正文是空串。
    let view = active_view(&host, cx);
    assert_eq!(source_of(&view, cx), "", "新建画布正文必须为空");

    // 注入矩形 → 保存并关闭。
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    inject_rectangle(&overlay, cx);
    click_selector(cx, "drawing-save");
    assert!(!overlay_open(&host, cx), "保存后必须关闭覆盖层");

    // 源文必须变成合法 `.excalidraw` JSON，且包含注入的矩形。
    let source = source_of(&view, cx);
    assert!(
        source.contains("\"type\": \"excalidraw\""),
        "保存后的正文必须是 .excalidraw 信封：{source}"
    );
    assert!(
        source.contains("\"rectangle\""),
        "保存后的正文必须包含注入的矩形：{source}"
    );
    assert!(
        source.contains("\"version\": 2"),
        "信封版本必须是 2：{source}"
    );
    // 合法 JSON：vendor 的解析器必须能读回。
    let (scene, _) = gpui_excalidraw::json_to_scene(&source).expect("保存后的正文必须是合法 JSON");
    assert_eq!(scene.len(), 1, "必须恰好一个元素：{source}");

    // 重新打开画布笔记：能读回保存的场景。
    let drawing_row = tree_row(&vault, "未命名画布.excalidraw");
    let selector: &'static str = Box::leak(format!("tree-row-{drawing_row}").into_boxed_str());
    // 先切到普通笔记（关闭覆盖层），再切回来。
    let plain_row = tree_row(&vault, "普通笔记");
    let plain_selector: &'static str = Box::leak(format!("tree-row-{plain_row}").into_boxed_str());
    click_selector(cx, plain_selector);
    assert!(!overlay_open(&host, cx), "切到普通笔记必须关闭覆盖层");
    click_selector(cx, selector);
    assert!(overlay_open(&host, cx), "切回画布必须重新打开覆盖层");
    let reopened = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    let scene_json = overlay_scene_json(&reopened, cx);
    assert!(
        scene_json.contains("\"rectangle\""),
        "重开画布必须读回保存的场景：{scene_json}"
    );

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn close_without_saving_keeps_source(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("discard");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let view = active_view(&host, cx);
    let before = source_of(&view, cx);
    assert_eq!(before, "", "新建画布正文必须为空");

    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    inject_rectangle(&overlay, cx);
    click_selector(cx, "drawing-close");
    assert!(!overlay_open(&host, cx), "关闭后必须卸载覆盖层");
    assert_eq!(source_of(&view, cx), before, "关闭（不保存）不能改正文");

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn switching_away_autosaves_unsaved_canvas(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("autosave-switch");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let view = active_view(&host, cx);
    assert_eq!(source_of(&view, cx), "", "新建画布正文必须为空");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    inject_rectangle(&overlay, cx);

    // 不点「保存并关闭」，直接切到普通笔记：必须自动保存（不能静默丢弃）。
    let plain_row = tree_row(&vault, "普通笔记");
    let plain_selector: &'static str = Box::leak(format!("tree-row-{plain_row}").into_boxed_str());
    click_selector(cx, plain_selector);
    assert!(!overlay_open(&host, cx), "切换后覆盖层必须关闭");

    // 切回画布：场景必须已经落库（重新打开读回）。
    let drawing_row = tree_row(&vault, "未命名画布.excalidraw");
    let drawing_selector: &'static str =
        Box::leak(format!("tree-row-{drawing_row}").into_boxed_str());
    click_selector(cx, drawing_selector);
    let reopened = overlay_entity(&host, cx).expect("切回画布必须有覆盖层");
    let scene_json = overlay_scene_json(&reopened, cx);
    assert!(
        scene_json.contains("\"rectangle\""),
        "离开画布时必须自动保存未提交场景：{scene_json}"
    );

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn closing_window_autosaves_unsaved_canvas(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("autosave-close");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    inject_rectangle(&overlay, cx);

    let closed = cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx))
    });
    assert!(closed, "关窗必须成功（画布自动保存后）");

    // 直接读库：关窗路径必须把未提交场景写进正文（不是只留在内存视图里）。
    let tree = list_tree_sorted(&vault, TreeSort::NameAsc).expect("读树失败");
    let entry = tree
        .iter()
        .find(|entry| entry.title == "未命名画布.excalidraw")
        .expect("画布笔记必须存在");
    let body_doc_id = entry.body_doc_id.clone().expect("画布笔记必须有正文");
    let (doc, _) = load_body_doc(&vault, &body_doc_id, 1, None).expect("加载正文失败");
    let source = doc.text();
    assert!(
        source.contains("\"rectangle\""),
        "关窗时必须自动保存未提交场景：{source}"
    );
}

#[gpui::test]
async fn handwriting_mode_status_bar_toggles_canvas_flag(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("handwriting");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    let editor = cx.update(|_window, app| overlay.read(app).editor_entity());
    assert!(
        !cx.update(|_window, app| editor.read(app).handwriting_mode()),
        "默认不开启手写模式"
    );

    click_selector(cx, "drawing-handwriting");
    assert!(
        cx.update(|_window, app| editor.read(app).handwriting_mode()),
        "点状态栏开关后必须进入手写模式"
    );

    click_selector(cx, "drawing-handwriting");
    assert!(
        !cx.update(|_window, app| editor.read(app).handwriting_mode()),
        "再次点击必须退出手写模式"
    );

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

/// 窄屏打开画布：固定顶栏的侧栏开关必须仍然可见、可点（画布覆盖层盖不到它）。
///
/// 真机反馈：开关原来在笔记标题栏里，画布覆盖层把标题栏整个盖住 → 打开画布后
/// 再也打不开侧栏。顶栏在内容区之外，覆盖层只盖内容区。
#[gpui::test]
async fn compact_canvas_keeps_the_fixed_sidebar_toggle_above_the_overlay(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("compact-canvas");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    cx.simulate_resize(size(px(420.0), px(860.0)));
    cx.run_until_parked();
    // 抽屉里点「画布」新建并打开覆盖层（打开笔记会把抽屉收起）。
    click_selector(cx, "compact-sidebar-toggle");
    click_selector(cx, "sidebar-new-drawing");
    assert!(overlay_open(&host, cx), "必须打开画布覆盖层");
    assert!(
        cx.debug_bounds("compact-sidebar-drawer").is_none(),
        "打开画布笔记后抽屉应收起"
    );

    let bar = cx
        .debug_bounds("app-top-bar")
        .expect("窄屏必须渲染固定顶栏");
    let toggle = cx
        .debug_bounds("compact-sidebar-toggle")
        .expect("窄屏必须渲染侧栏开关");
    let overlay = cx
        .debug_bounds("drawing-overlay")
        .expect("画布覆盖层必须存在");
    assert!(
        toggle.origin.y.as_f32() + toggle.size.height.as_f32() <= overlay.origin.y.as_f32() + 0.5,
        "画布覆盖层不得盖住固定顶栏的侧栏开关：toggle={toggle:?} overlay={overlay:?}"
    );
    assert!(
        bar.origin.y.as_f32() + bar.size.height.as_f32() <= overlay.origin.y.as_f32() + 0.5,
        "固定顶栏必须在画布覆盖层之上（内容区之外）：bar={bar:?} overlay={overlay:?}"
    );

    // 开关在画布打开时仍可点：再点一次打开抽屉。
    cx.simulate_click(toggle.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("compact-sidebar-drawer").is_some(),
        "画布打开时固定开关必须仍能打开侧栏"
    );

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn closed_canvas_shows_placeholder_not_json_and_reopens(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("placeholder");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    assert!(overlay_open(&host, cx), "新建画布后必须打开覆盖层");
    click_selector(cx, "drawing-close");
    assert!(!overlay_open(&host, cx), "关闭后覆盖层实体必须卸载");

    // 关闭后**不能**把 .excalidraw JSON 铺到编辑区：必须显示占位页。
    let placeholder = cx
        .debug_bounds("drawing-placeholder")
        .expect("关闭画布后必须显示占位页（而不是 JSON 源码）");
    assert!(
        placeholder.size.width.as_f32() > 0.0 && placeholder.size.height.as_f32() > 0.0,
        "占位页必须有真实尺寸：{placeholder:?}"
    );
    assert!(
        cx.debug_bounds("drawing-open").is_some(),
        "占位页必须有「打开画布」按钮"
    );

    click_selector(cx, "drawing-open");
    assert!(overlay_open(&host, cx), "点「打开画布」必须重新渲染画布");
    assert!(
        cx.debug_bounds("drawing-placeholder").is_none(),
        "画布重新打开后占位页必须消失"
    );

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn second_drawing_gets_numbered_suffix(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("unique");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    click_selector(cx, "sidebar-new-drawing");

    let tree = list_tree_sorted(&vault, TreeSort::NameAsc).expect("读树失败");
    let titles: Vec<&str> = tree.iter().map(|entry| entry.title.as_str()).collect();
    assert!(
        titles.contains(&"未命名画布.excalidraw"),
        "第一篇必须是未命名画布.excalidraw：{titles:?}"
    );
    assert!(
        titles.contains(&"未命名画布 2.excalidraw"),
        "重名必须把序号插在后缀之前（后缀仍在最后）：{titles:?}"
    );

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn switching_to_plain_note_closes_overlay(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("switch");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    assert!(overlay_open(&host, cx), "新建画布后必须打开覆盖层");
    let plain_row = tree_row(&vault, "普通笔记");
    let plain_selector: &'static str = Box::leak(format!("tree-row-{plain_row}").into_boxed_str());
    click_selector(cx, plain_selector);
    assert!(!overlay_open(&host, cx), "切换笔记必须关闭覆盖层");
    assert!(
        cx.debug_bounds("drawing-overlay").is_none(),
        "普通笔记不能渲染覆盖层"
    );

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn canvas_hit_testing_subtracts_content_origin(cx: &mut TestAppContext) {
    use gpui::{point, px, MouseButton};

    let (_dir, vault) = temp_vault("coords");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    let editor = cx.update(|_window, app| overlay.read(app).editor_entity());
    editor.update(cx, |editor, _| {
        editor.set_tool(gpui_excalidraw::ui::Tool::Ellipse);
    });

    let canvas = cx
        .debug_bounds("drawing-editor")
        .expect("画布内容区必须画出来");
    // 点在**内容区**内部 (120,120)，即窗口坐标 = 内容区原点 + 120。
    let start = point(canvas.origin.x + px(120.0), canvas.origin.y + px(120.0));
    let end = point(start.x + px(160.0), start.y + px(100.0));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();

    editor.update(cx, |editor, _| {
        let base = editor
            .document
            .scene
            .elements
            .last()
            .expect("拖拽必须画出椭圆")
            .base();
        assert!(
            (base.x - 120.0).abs() < 2.0 && (base.y - 120.0).abs() < 2.0,
            "画布命中必须扣除内容区原点，实际落在 ({}, {})",
            base.x,
            base.y
        );
    });

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn canvas_hit_testing_survives_dpi_scale(cx: &mut TestAppContext) {
    use gpui::{point, px, MouseButton};

    let (_dir, vault) = temp_vault("coords-dpi");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    let editor = cx.update(|_window, app| overlay.read(app).editor_entity());
    editor.update(cx, |editor, _| {
        editor.set_tool(gpui_excalidraw::ui::Tool::Ellipse);
    });

    cx.simulate_scale_factor_change(1.5);
    cx.run_until_parked();
    let canvas = cx.debug_bounds("drawing-editor").expect("画布内容区");
    let start = point(canvas.origin.x + px(120.0), canvas.origin.y + px(120.0));
    let end = point(start.x + px(160.0), start.y + px(100.0));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();

    editor.update(cx, |editor, _| {
        let base = editor.document.scene.elements.last().expect("椭圆").base();
        assert!(
            (base.x - 120.0).abs() < 2.0 && (base.y - 120.0).abs() < 2.0,
            "DPI 1.5 后画布命中仍须扣除内容区原点，实际 ({}, {})",
            base.x,
            base.y
        );
    });
    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn middle_drag_release_outside_canvas_stops_panning(cx: &mut TestAppContext) {
    use gpui::{point, px};

    let (_dir, vault) = temp_vault("middle-up");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    let editor = cx.update(|_window, app| overlay.read(app).editor_entity());
    let canvas = cx
        .debug_bounds("drawing-editor")
        .expect("画布内容区必须画出来");

    let start = point(canvas.origin.x + px(180.0), canvas.origin.y + px(160.0));
    let mid = point(start.x + px(80.0), start.y + px(40.0));
    // 拖到侧栏外再松开：元素级 hitbox 会漏掉 mouse-up，窗口级监听必须兜底。
    let outside = point(canvas.origin.x - px(60.0), mid.y);
    cx.simulate_mouse_down(start, MouseButton::Middle, Modifiers::default());
    cx.simulate_mouse_move(mid, Some(MouseButton::Middle), Modifiers::default());
    cx.simulate_mouse_move(outside, Some(MouseButton::Middle), Modifiers::default());
    cx.simulate_mouse_up(outside, MouseButton::Middle, Modifiers::default());
    let scroll_after_up = editor.update(cx, |editor, _| editor.document.scroll);
    cx.simulate_mouse_move(
        point(outside.x + px(50.0), outside.y + px(50.0)),
        None,
        Modifiers::default(),
    );
    cx.run_until_parked();

    editor.update(cx, |editor, _| {
        let scroll = editor.document.scroll;
        assert_eq!(
            (scroll.x, scroll.y),
            (scroll_after_up.x, scroll_after_up.y),
            "中键松开后的移动不能再平移"
        );
        assert!(!editor.is_interacting(), "中键松开后不能仍处于 interacting");
    });

    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn frontmatter_renders_property_panel_and_hides_yaml(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties");
    seed_note(
        &vault,
        "属性笔记",
        "---\ntags: []\ndate_created: 2025-08-10T22:23:41\n---\n正文",
    );
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    let view = active_view(&host, cx);

    assert!(
        cx.debug_bounds("note-properties").is_some(),
        "有 frontmatter 时必须渲染属性面板"
    );
    assert!(
        cx.debug_bounds("property-row-0").is_some(),
        "第一条属性必须画出来"
    );
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        !display.contains("date_created") && !display.contains("---"),
        "frontmatter 源码不能被铺进正文：{display:?}"
    );
    assert!(
        display.starts_with("正文"),
        "正文应在属性面板之后：{display:?}"
    );
}

#[gpui::test]
async fn typing_dashes_immediately_opens_a_frontmatter_block(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("frontmatter-convert");
    seed_note(&vault, "空笔记", "");
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    let view = active_view(&host, cx);

    // 单击编辑区，让 caret 落在正文（空文档 = 第 0 行）。
    let pane = cx.debug_bounds("editor-pane").expect("编辑器面板");
    cx.simulate_click(pane.center(), Modifiers::default());
    cx.simulate_input("---");
    cx.run_until_parked();

    let source = source_of(&view, cx);
    assert!(
        source.starts_with("---\n\n---\n"),
        "输入 --- 必须立即补全 frontmatter（不用 Enter），实际 {source:?}"
    );
    assert!(
        cx.debug_bounds("note-properties").is_some(),
        "自动补全后属性面板必须出现"
    );
}

#[gpui::test]
async fn editing_a_property_value_rewrites_the_yaml(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-edit");
    seed_note(&vault, "属性笔记", "---\ntags: []\n---\n正文");
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    let view = active_view(&host, cx);

    click_selector(cx, "property-value-0");
    cx.simulate_input("rust");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    let source = source_of(&view, cx);
    // `tags: []` 按类型推断是 List，Enter 提交仍按列表规范写成 flow sequence
    // （本次改动新增的类型系统；Enter 保存语义不变，只是值格式规范化）。
    assert!(
        source.contains("tags: [rust]"),
        "属性值编辑必须写回 YAML（列表规范写法），实际 {source:?}"
    );
    assert!(
        !source.starts_with("tags"),
        "frontmatter 分隔符必须保留：{source:?}"
    );
}

#[gpui::test]
async fn adding_and_deleting_properties_updates_the_block(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-add");
    seed_note(&vault, "属性笔记", "---\ntags: []\n---\n正文");
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    let view = active_view(&host, cx);

    click_selector(cx, "properties-add");
    assert!(
        cx.debug_bounds("property-edit").is_some(),
        "新增属性后应直接进入 key 编辑"
    );
    cx.simulate_input("status");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let source = source_of(&view, cx);
    assert!(
        source.contains("status:"),
        "新增属性 key 未写回：{source:?}"
    );

    click_selector(cx, "property-delete-1");
    cx.run_until_parked();
    let source = source_of(&view, cx);
    assert!(!source.contains("status:"), "删除属性未写回：{source:?}");
}

#[gpui::test]
async fn typing_dashes_before_existing_content_keeps_the_body(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("frontmatter-existing");
    seed_note(&vault, "已有正文", "第一行\n第二行");
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    let view = active_view(&host, cx);

    // 把 caret 放到文档最开头，再输入 `---` + Enter。
    cx.simulate_keystrokes("ctrl-home");
    cx.simulate_input("---");
    cx.run_until_parked();

    let source = source_of(&view, cx);
    assert!(
        source.starts_with("---\n\n---\n第一行\n第二行"),
        "输入 --- 必须立即补全且不能吞掉已有正文：{source:?}"
    );
    assert!(
        cx.debug_bounds("note-properties").is_some(),
        "已有正文时也要出现属性面板"
    );
}

#[gpui::test]
async fn property_panel_scrolls_with_the_body(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-scroll");
    let mut body = String::from("---\ntags: []\nstatus: active\n---\n");
    for index in 0..80 {
        body.push_str(&format!("第{index}行正文\n"));
    }
    seed_note(&vault, "长属性笔记", &body);
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    let view = active_view(&host, cx);

    let before = cx.debug_bounds("note-properties").expect("属性面板");
    view.update(cx, |view, cx| view.scroll_by(40.0, cx));
    cx.run_until_parked();
    let after = cx
        .debug_bounds("note-properties")
        .expect("滚动后属性面板仍存在");
    let moved = (before.origin.y - after.origin.y).as_f32();
    assert!(
        (moved - 40.0).abs() < 2.0,
        "属性面板必须随正文一起滚动：before={:?} after={:?}",
        before.origin,
        after.origin
    );
}

#[gpui::test]
async fn backspace_at_body_start_does_not_edit_hidden_frontmatter(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-backspace");
    seed_note(&vault, "属性笔记", "---\ntags: []\n---\n正文");
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    let view = active_view(&host, cx);
    let before = source_of(&view, cx);

    // 打开即 caret 在正文起点；Backspace 只能停在正文开头，不能删到隐藏的 `---`。
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(
        source_of(&view, cx),
        before,
        "正文起点的 Backspace 不能改隐藏 frontmatter"
    );
}

#[gpui::test]
async fn property_panel_can_collapse_and_clear_all(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-collapse");
    seed_note(
        &vault,
        "属性笔记",
        "---\ntags: []\nstatus: active\n---\n正文",
    );
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    let view = active_view(&host, cx);

    let expanded = cx.debug_bounds("note-properties").expect("面板");
    click_selector(cx, "properties-collapse");
    let collapsed = cx.debug_bounds("note-properties").expect("折叠后面板");
    assert!(
        collapsed.size.height < expanded.size.height,
        "折叠后高度必须变小：{expanded:?} -> {collapsed:?}"
    );
    assert!(
        cx.debug_bounds("property-row-0").is_none(),
        "折叠后不再画属性行"
    );
    click_selector(cx, "properties-collapse");
    assert!(cx.debug_bounds("property-row-0").is_some(), "再点应展开");

    click_selector(cx, "properties-clear");
    cx.run_until_parked();
    let source = source_of(&view, cx);
    assert!(
        !source.contains("tags:") && !source.contains("status:"),
        "清除后属性行必须为空：{source:?}"
    );
    assert!(
        source.starts_with("---\n---\n"),
        "清除只清属性，frontmatter 分隔符保留：{source:?}"
    );
}

#[gpui::test]
async fn trailing_dashes_render_as_a_thematic_break(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("thematic-break");
    seed_note(
        &vault,
        "分隔线笔记",
        "---\ntags: []\n---\n正文\n\n---\n\n后文",
    );
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    let view = active_view(&host, cx);
    let display = cx.update(|_window, app| view.read(app).display_text());
    assert!(
        !display.contains("---"),
        "正文里的 --- 不能以源码形式铺出来：{display:?}"
    );
    assert!(
        display.contains("正文") && display.contains("后文"),
        "分隔线前后的正文必须保留：{display:?}"
    );
    let mut start = 0usize;
    let thematic = display.split_inclusive('\n').any(|line| {
        let row_start = start;
        start += line.len();
        cx.update(|_window, app| view.read(app).is_thematic_display_row(row_start))
    });
    assert!(thematic, "display 里必须有一行被识别为分隔线：{display:?}");
}

fn active_title(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_window, app| host.read(app).shell.read(app).active_note_title())
}

fn active_path(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_window, app| host.read(app).shell.read(app).active_note_path())
}

#[gpui::test]
async fn note_header_shows_path_and_renames_the_file(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("note-header");
    seed_note(&vault, "旧标题", "正文");
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");

    assert!(
        cx.debug_bounds("note-header").is_some(),
        "顶部标题栏必须存在"
    );
    assert!(cx.debug_bounds("note-path").is_some(), "路径面包屑必须存在");
    assert_eq!(active_title(&host, cx).as_deref(), Some("旧标题"));
    assert_eq!(active_path(&host, cx).as_deref(), Some("旧标题"));

    click_selector(cx, "note-title");
    assert!(
        cx.debug_bounds("note-title-edit").is_some(),
        "点标题进入编辑"
    );
    // 大标题现在**不预选**（点击落点决定光标），覆盖式改名先显式全选。
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("新标题");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    assert_eq!(
        active_title(&host, cx).as_deref(),
        Some("新标题"),
        "标题修改必须同步到文件名"
    );
    assert_eq!(active_path(&host, cx).as_deref(), Some("新标题"));
}

#[gpui::test]
async fn note_history_buttons_and_mouse_side_buttons(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("note-history");
    seed_note(&vault, "第一篇", "A");
    seed_note(&vault, "第二篇", "B");
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "tree-row-0");
    click_selector(cx, "tree-row-1");
    assert_eq!(active_title(&host, cx).as_deref(), Some("第二篇"));

    click_selector(cx, "note-nav-back");
    assert_eq!(active_title(&host, cx).as_deref(), Some("第一篇"));
    click_selector(cx, "note-nav-forward");
    assert_eq!(active_title(&host, cx).as_deref(), Some("第二篇"));

    let editor = cx.debug_bounds("editor-pane").expect("编辑器面板");
    cx.simulate_mouse_down(
        editor.center(),
        MouseButton::Navigate(NavigationDirection::Back),
        Modifiers::default(),
    );
    cx.run_until_parked();
    assert_eq!(
        active_title(&host, cx).as_deref(),
        Some("第一篇"),
        "鼠标侧键后退必须切历史"
    );
    cx.simulate_mouse_down(
        editor.center(),
        MouseButton::Navigate(NavigationDirection::Forward),
        Modifiers::default(),
    );
    cx.run_until_parked();
    assert_eq!(
        active_title(&host, cx).as_deref(),
        Some("第二篇"),
        "鼠标侧键前进必须切历史"
    );
}

#[gpui::test]
async fn note_history_buttons_are_disabled_without_history(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("note-history-disabled");
    seed_note(&vault, "第一篇", "A");
    seed_note(&vault, "第二篇", "B");
    let (host, cx) = open_shell(cx, vault.clone());

    // 刚启动只有当前这一篇：两个方向都没有历史，点击必须被完全拒绝。
    let first = active_title(&host, cx);
    assert!(first.is_some(), "启动应打开第一篇笔记");
    click_selector(cx, "note-nav-back");
    assert_eq!(
        active_title(&host, cx),
        first,
        "还没有后退历史时，后退按钮必须拒绝点击（不能换笔记）"
    );
    click_selector(cx, "note-nav-forward");
    assert_eq!(
        active_title(&host, cx),
        first,
        "还没有前进历史时，前进按钮必须拒绝点击（不能换笔记）"
    );

    // 打开第二篇后：只有“后退”可用。
    click_selector(cx, "tree-row-1");
    assert_eq!(active_title(&host, cx).as_deref(), Some("第二篇"));
    click_selector(cx, "note-nav-back");
    assert_eq!(active_title(&host, cx).as_deref(), Some("第一篇"));
    click_selector(cx, "note-nav-forward");
    assert_eq!(active_title(&host, cx).as_deref(), Some("第二篇"));

    // 已经在最新一篇：前进按钮禁用，再点也不动。
    click_selector(cx, "note-nav-forward");
    assert_eq!(
        active_title(&host, cx).as_deref(),
        Some("第二篇"),
        "历史末尾的前进按钮必须拒绝点击"
    );

    // 退到最早一篇后：后退按钮禁用，再点也不动。
    click_selector(cx, "note-nav-back");
    click_selector(cx, "note-nav-back");
    assert_eq!(
        active_title(&host, cx).as_deref(),
        Some("第一篇"),
        "历史开头的后退按钮必须拒绝点击"
    );
}

#[gpui::test]
async fn embedding_a_blank_canvas_renders_an_empty_preview(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("embed-blank");
    seed_note(&vault, "空画布.excalidraw", "");
    seed_note(&vault, "嵌入页", "![[空画布.excalidraw]]\n");
    let (host, cx) = open_shell(cx, vault.clone());
    let embed_row = tree_row(&vault, "嵌入页");
    let selector: &'static str = Box::leak(format!("tree-row-{embed_row}").into_boxed_str());
    click_selector(cx, selector);
    let view = active_view(&host, cx);

    // 新建画布笔记的正文就是空串（合法空场景）：嵌入必须渲染一张空白画布，
    // 不能把「空场景」误报成「画布笔记不存在」（用户真机反馈）。
    cx.update(|_window, app| {
        view.update(app, |view, cx| {
            assert!(
                view.settle_images(std::time::Duration::from_secs(10), cx),
                "空白画布预览必须在有界时间内完成解码"
            );
        });
    });
    cx.run_until_parked();

    let snapshots = cx.update(|_window, app| view.read(app).drawing_snapshots());
    assert_eq!(snapshots.len(), 1, "必须识别一个画布嵌入");
    let snapshot = &snapshots[0];
    assert_eq!(
        snapshot.state,
        ObjectImageState::Ready,
        "空画布必须显示空白画布预览，而不是「画布笔记不存在」；label={:?}",
        snapshot.label
    );
    assert!(
        snapshot
            .size
            .is_some_and(|(width, height)| width > 0.0 && height > 0.0),
        "空白画布预览必须有非零尺寸"
    );
}

#[gpui::test]
async fn embedded_drawing_renders_with_the_real_vault_provider(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("embed-preview");
    let mut scene = gpui_excalidraw::core::scene::Scene::new();
    scene.add(gpui_excalidraw::core::factory::new_rectangle(
        10.0,
        20.0,
        160.0,
        90.0,
        &gpui_excalidraw::core::factory::ElementOptions::default(),
    ));
    let scene_json =
        gpui_excalidraw::scene_to_json(&scene, &gpui_excalidraw::core::scene::AppState::default())
            .expect("序列化画布失败");
    seed_note(&vault, "流程图.excalidraw", &scene_json);
    seed_note(&vault, "嵌入页", "前文\n\n![[流程图.excalidraw]]\n\n后文\n");

    let (host, cx) = open_shell(cx, vault.clone());
    let embed_row = tree_row(&vault, "嵌入页");
    let selector: &'static str = Box::leak(format!("tree-row-{embed_row}").into_boxed_str());
    click_selector(cx, selector);
    let view = active_view(&host, cx);

    // 真实 provider：读「流程图.excalidraw」正文 → scene_json_to_png → ImageService 解码。
    cx.update(|_window, app| {
        view.update(app, |view, cx| {
            assert!(
                view.settle_images(std::time::Duration::from_secs(10), cx),
                "画布预览必须在有界时间内完成解码"
            );
        });
    });
    cx.run_until_parked();

    let snapshots = cx.update(|_window, app| view.read(app).drawing_snapshots());
    assert_eq!(snapshots.len(), 1, "必须识别一个画布嵌入");
    let snapshot = &snapshots[0];
    assert_eq!(snapshot.target, "流程图.excalidraw");
    assert!(snapshot.display.is_some(), "画布嵌入必须投影成 Object");
    assert!(!snapshot.source_visible, "投影后不能显示 ![[...]] 源码");
    assert_eq!(
        snapshot.state,
        ObjectImageState::Ready,
        "真实 provider 必须渲染出预览图；label={:?}",
        snapshot.label
    );
    assert!(
        snapshot
            .size
            .is_some_and(|(width, height)| width > 0.0 && height > 0.0),
        "预览必须有非零尺寸"
    );
    assert_eq!(
        source_of(&view, cx),
        "前文\n\n![[流程图.excalidraw]]\n\n后文\n",
        "渲染预览不得改写正文"
    );
}

#[gpui::test]
async fn embedded_canvas_preview_follows_a_target_body_update(cx: &mut TestAppContext) {
    // 另一台设备保存了这张画布 → 本机开着嵌入页时，预览必须自己更新（不必重开笔记）。
    let (_dir, vault) = temp_vault("embed-refresh");
    seed_note(&vault, "流程图.excalidraw", &rectangle_scene_json());
    seed_note(&vault, "嵌入页", "![[流程图.excalidraw]]\n");
    let (host, cx) = open_shell(cx, vault.clone());
    let embed_row = tree_row(&vault, "嵌入页");
    let selector: &'static str = Box::leak(format!("tree-row-{embed_row}").into_boxed_str());
    click_selector(cx, selector);
    let view = active_view(&host, cx);

    cx.update(|_window, app| {
        view.update(app, |view, cx| {
            assert!(
                view.settle_images(std::time::Duration::from_secs(10), cx),
                "首次画布预览必须在有界时间内完成解码"
            );
        });
    });
    force_frame(cx);
    let before = cx.update(|_window, app| view.read(app).drawing_snapshots());
    assert_eq!(before[0].state, ObjectImageState::Ready);
    let size_before = before[0].size.expect("就绪预览必须有尺寸");

    // 外部（远端）整篇替换画布正文并物化：内容从 120×80 变成 900×700。
    replace_body_externally(
        &vault,
        "流程图.excalidraw",
        &large_rectangle_scene_json(),
        2,
    );
    // 排空 `BodyMaterialized` 事件的 ticker（500ms 一拍）。
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();

    // 失效后下一帧会重新登记渲染。
    force_frame(cx);
    cx.update(|_window, app| {
        view.update(app, |view, cx| {
            assert!(
                view.settle_images(std::time::Duration::from_secs(10), cx),
                "失效后的预览必须重新渲染完成"
            );
        });
    });
    force_frame(cx);
    let after = cx.update(|_window, app| view.read(app).drawing_snapshots());
    assert_eq!(
        after[0].state,
        ObjectImageState::Ready,
        "刷新后必须仍是就绪态"
    );
    let size_after = after[0].size.expect("刷新后预览必须有尺寸");
    assert_ne!(
        size_before, size_after,
        "预览尺寸必须跟随新场景变化（旧图没有失效重渲染才会相等）"
    );
}

#[gpui::test]
async fn clicking_embedded_drawing_opens_the_target_canvas(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("embed-open");
    let mut scene = gpui_excalidraw::core::scene::Scene::new();
    scene.add(gpui_excalidraw::core::factory::new_rectangle(
        10.0,
        20.0,
        120.0,
        80.0,
        &gpui_excalidraw::core::factory::ElementOptions::default(),
    ));
    let scene_json =
        gpui_excalidraw::scene_to_json(&scene, &gpui_excalidraw::core::scene::AppState::default())
            .expect("序列化画布失败");
    seed_note(&vault, "目标画布.excalidraw", &scene_json);
    seed_note(&vault, "嵌入入口", "![[目标画布.excalidraw]]\n");

    let (host, cx) = open_shell(cx, vault.clone());
    let row = tree_row(&vault, "嵌入入口");
    let selector: &'static str = Box::leak(format!("tree-row-{row}").into_boxed_str());
    click_selector(cx, selector);
    let view = active_view(&host, cx);
    cx.update(|_window, app| {
        view.update(app, |view, cx| {
            assert!(view.settle_images(std::time::Duration::from_secs(10), cx));
        });
    });
    cx.run_until_parked();
    let rect = cx
        .update(|_window, app| view.read(app).object_rects())
        .into_iter()
        .next()
        .map(|(_, rect)| rect)
        .expect("嵌入预览必须有可点击矩形");
    cx.simulate_click(rect.center(), Modifiers::default());
    cx.run_until_parked();

    assert_eq!(
        cx.update(|_window, app| host.read(app).shell.read(app).active_note_title()),
        Some("目标画布.excalidraw".to_owned()),
        "点击嵌入预览必须打开目标画布笔记"
    );
    assert!(
        cx.debug_bounds("drawing-overlay").is_some(),
        "打开画布后必须出现覆盖层"
    );
}

/// `Ctrl+S` 必须**直接保存**画布笔记正文（写回活动编辑器），不能弹 vendor 的
/// 「Save to…」文件对话框（那是导出场景文件，不是笔记保存）。
#[gpui::test]
async fn ctrl_s_saves_in_place_without_vendor_save_dialog(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("ctrl-s");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());

    click_selector(cx, "sidebar-new-drawing");
    let overlay = overlay_entity(&host, cx).expect("覆盖层实体必须存在");
    inject_rectangle(&overlay, cx);
    assert!(
        cx.update(|_window, app| overlay.read(app).dirty(app)),
        "注入矩形后场景必须是脏的"
    );

    let editor = cx.update(|_window, app| overlay.read(app).editor_entity());
    assert!(
        !cx.update(|_window, app| editor.read(app).save_dialog_open()),
        "Ctrl+S 之前不能有 vendor 保存对话框"
    );

    // 点击画布确保焦点在覆盖层内（vendor 每帧自抢焦点，点击只是兜底）。
    let bounds = cx.debug_bounds("drawing-editor").expect("画布必须可见");
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();

    assert!(overlay_open(&host, cx), "Ctrl+S 必须保持覆盖层打开");
    assert!(
        !cx.update(|_window, app| editor.read(app).save_dialog_open()),
        "Ctrl+S 不能弹 vendor 的「Save to…」对话框"
    );
    assert!(
        !cx.update(|_window, app| overlay.read(app).dirty(app)),
        "Ctrl+S 后场景必须回到干净状态"
    );

    let view = active_view(&host, cx);
    let source = source_of(&view, cx);
    assert!(
        source.contains("\"type\": \"rectangle\""),
        "Ctrl+S 必须把矩形写回正文：{source}"
    );
    assert_eq!(
        source,
        overlay_scene_json(&overlay, cx),
        "正文必须与覆盖层当前场景逐字一致"
    );
}

/// 点击内嵌画布块**之外**的空白（同一行右侧 / 块下方内边距）不能打开目标画布；
/// 只有落在预览矩形内部才打开（真机反馈：点块末尾会误跳转）。
#[gpui::test]
async fn clicking_whitespace_around_embedded_drawing_does_not_open_it(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("embed-whitespace");
    let mut scene = gpui_excalidraw::core::scene::Scene::new();
    scene.add(gpui_excalidraw::core::factory::new_rectangle(
        10.0,
        20.0,
        120.0,
        80.0,
        &gpui_excalidraw::core::factory::ElementOptions::default(),
    ));
    let scene_json =
        gpui_excalidraw::scene_to_json(&scene, &gpui_excalidraw::core::scene::AppState::default())
            .expect("序列化画布失败");
    seed_note(&vault, "目标画布.excalidraw", &scene_json);
    seed_note(&vault, "嵌入入口", "![[目标画布.excalidraw]]\n");

    let (host, cx) = open_shell(cx, vault.clone());
    let row = tree_row(&vault, "嵌入入口");
    let selector: &'static str = Box::leak(format!("tree-row-{row}").into_boxed_str());
    click_selector(cx, selector);
    let view = active_view(&host, cx);
    cx.update(|_window, app| {
        view.update(app, |view, cx| {
            assert!(view.settle_images(std::time::Duration::from_secs(10), cx));
        });
    });
    cx.run_until_parked();
    let rect = cx
        .update(|_window, app| view.read(app).object_rects())
        .into_iter()
        .next()
        .map(|(_, rect)| rect)
        .expect("嵌入预览必须有矩形");

    for (label, position) in [
        (
            "块右侧空白",
            point(rect.origin.x + rect.size.width + px(24.0), rect.center().y),
        ),
        (
            "块下方空白",
            point(rect.center().x, rect.origin.y + rect.size.height + px(4.0)),
        ),
    ] {
        cx.simulate_click(position, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            cx.update(|_window, app| host.read(app).shell.read(app).active_note_title()),
            Some("嵌入入口".to_owned()),
            "{label}不能打开目标画布"
        );
        assert!(
            cx.debug_bounds("drawing-overlay").is_none(),
            "{label}不能出现画布覆盖层"
        );
    }
}

/// 画布笔记重命名时，画布覆盖层必须**让位**给行内输入框：vendor 编辑器每帧自抢
/// 焦点，若不让位，键入会全进画布（真机反馈：Excalidraw 文件改不了名）。
#[gpui::test]
async fn renaming_a_canvas_note_keeps_keys_in_the_rename_input(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("rename-canvas");
    seed_note(&vault, "普通笔记", "普通正文");
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "sidebar-new-drawing");
    assert!(overlay_open(&host, cx), "新建画布后必须打开覆盖层");

    let row = tree_row(&vault, "未命名画布.excalidraw");
    let selector: &'static str = Box::leak(format!("tree-row-{row}").into_boxed_str());
    let bounds = cx.debug_bounds(selector).expect("画布行必须可见");
    cx.simulate_mouse_down(bounds.center(), MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    let rename = cx.debug_bounds("menu-item-0").expect("菜单第一项是重命名");
    cx.simulate_click(rename.center(), Modifiers::default());
    cx.run_until_parked();

    assert!(
        cx.update(|_window, app| host.read(app).shell.read(app).is_renaming()),
        "右键「重命名」必须进入行内编辑"
    );
    assert!(
        cx.debug_bounds("drawing-overlay").is_none(),
        "重命名时画布覆盖层必须让位（否则 vendor 会抢走键盘焦点）"
    );
    let input = cx
        .update(|_window, app| host.read(app).shell.read(app).rename_input())
        .expect("重命名输入框必须存在");
    let (text, selected, focused) = cx.update(|window, app| {
        let input = input.read(app);
        (
            input.state().text().to_owned(),
            input.state().selected_byte_range(),
            input.is_focused(window),
        )
    });
    assert_eq!(text, "未命名画布.excalidraw", "初始标题");
    assert_eq!(
        selected,
        0.."未命名画布".len(),
        "默认只选主名，不选 .excalidraw 后缀"
    );
    assert!(focused, "焦点必须在重命名输入框，而不是画布");

    cx.simulate_input("新画布");
    cx.run_until_parked();
    let typed = cx.update(|_window, app| input.read(app).state().text().to_owned());
    assert_eq!(
        typed, "新画布.excalidraw",
        "键入只替换主名，后缀原位保留；按键必须进输入框"
    );

    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let tree = list_tree_sorted(&vault, TreeSort::NameAsc).expect("读树失败");
    assert!(
        tree.iter().any(|entry| entry.title == "新画布.excalidraw"),
        "重命名必须落库：{:?}",
        tree.iter()
            .map(|entry| entry.title.clone())
            .collect::<Vec<_>>()
    );
    assert!(overlay_open(&host, cx), "重命名后画布应重新打开");
}

/// 重命名画布笔记后，其它笔记里已有的 `![[旧名.excalidraw]]` 必须自动改写。
#[gpui::test]
async fn renaming_canvas_rewrites_existing_embeds(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("rename-embed");
    let mut scene = gpui_excalidraw::core::scene::Scene::new();
    scene.add(gpui_excalidraw::core::factory::new_rectangle(
        10.0,
        20.0,
        120.0,
        80.0,
        &gpui_excalidraw::core::factory::ElementOptions::default(),
    ));
    let scene_json =
        gpui_excalidraw::scene_to_json(&scene, &gpui_excalidraw::core::scene::AppState::default())
            .expect("序列化画布失败");
    seed_note(&vault, "旧画布.excalidraw", &scene_json);
    seed_note(&vault, "入口", "前文\n\n![[旧画布.excalidraw]]\n\n后文\n");

    let (host, cx) = open_shell(cx, vault.clone());
    let entry_row = tree_row(&vault, "入口");
    let entry_selector: &'static str = Box::leak(format!("tree-row-{entry_row}").into_boxed_str());
    click_selector(cx, entry_selector);
    let view = active_view(&host, cx);

    let canvas_row = tree_row(&vault, "旧画布.excalidraw");
    let canvas_selector: &'static str =
        Box::leak(format!("tree-row-{canvas_row}").into_boxed_str());
    let bounds = cx.debug_bounds(canvas_selector).expect("画布行必须可见");
    cx.simulate_mouse_down(bounds.center(), MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    let rename = cx.debug_bounds("menu-item-0").expect("菜单第一项是重命名");
    cx.simulate_click(rename.center(), Modifiers::default());
    cx.run_until_parked();
    cx.simulate_input("新画布");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    assert_eq!(
        source_of(&view, cx),
        "前文\n\n![[新画布.excalidraw]]\n\n后文\n",
        "重命名必须联动改写内嵌笔记目标"
    );
}

/// 内嵌画布的悬浮工具条：只给**放大**（Obsidian 同款右上角展开按钮），
/// 不给「编辑源码」；放大后走图片同款遮罩。
#[gpui::test]
async fn embedded_drawing_toolbar_offers_zoom_but_not_edit_source(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("embed-zoom");
    let mut scene = gpui_excalidraw::core::scene::Scene::new();
    scene.add(gpui_excalidraw::core::factory::new_rectangle(
        10.0,
        20.0,
        120.0,
        80.0,
        &gpui_excalidraw::core::factory::ElementOptions::default(),
    ));
    let scene_json =
        gpui_excalidraw::scene_to_json(&scene, &gpui_excalidraw::core::scene::AppState::default())
            .expect("序列化画布失败");
    seed_note(&vault, "目标画布.excalidraw", &scene_json);
    seed_note(&vault, "入口", "![[目标画布.excalidraw]]\n");

    let (host, cx) = open_shell(cx, vault.clone());
    let row = tree_row(&vault, "入口");
    let selector: &'static str = Box::leak(format!("tree-row-{row}").into_boxed_str());
    click_selector(cx, selector);
    let view = active_view(&host, cx);
    cx.update(|_window, app| {
        view.update(app, |view, cx| {
            assert!(view.settle_images(std::time::Duration::from_secs(10), cx));
        });
    });
    cx.run_until_parked();
    // 常驻按钮：**不需要**悬停就该在（真机反馈：只有 hover 才出现，用户找不到）。
    assert!(
        cx.debug_bounds("object-toolbar").is_none(),
        "内嵌画布不再走悬浮工具条"
    );
    assert!(
        cx.debug_bounds("object-toolbar-edit").is_none(),
        "内嵌画布不给「编辑源码」按钮"
    );
    let zoom = cx
        .debug_bounds("drawing-zoom-0")
        .expect("内嵌画布右上角必须常驻放大按钮");
    cx.simulate_click(zoom.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("image-zoom-overlay").is_some(),
        "点击放大必须打开遮罩"
    );
    assert!(
        cx.debug_bounds("image-zoom-image").is_some(),
        "遮罩里必须有放大后的预览图"
    );
}

/// 允许用户手动改类型后缀（去掉 `.excalidraw`），但必须提醒类型可能变化。
#[gpui::test]
async fn removing_canvas_suffix_warns_but_is_allowed(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("rename-suffix-warn");
    seed_note(&vault, "普通笔记", "正文");
    let (host, cx) = open_shell(cx, vault.clone());
    click_selector(cx, "sidebar-new-drawing");

    let row = tree_row(&vault, "未命名画布.excalidraw");
    let selector: &'static str = Box::leak(format!("tree-row-{row}").into_boxed_str());
    let bounds = cx.debug_bounds(selector).expect("画布行必须可见");
    cx.simulate_mouse_down(bounds.center(), MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    let rename = cx.debug_bounds("menu-item-0").expect("菜单第一项是重命名");
    cx.simulate_click(rename.center(), Modifiers::default());
    cx.run_until_parked();

    // 默认只选中主名；移到末尾后手动删掉 `.excalidraw` 后缀。
    cx.simulate_keystrokes("end");
    for _ in 0..".excalidraw".len() {
        cx.simulate_keystrokes("backspace");
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    let tree = list_tree_sorted(&vault, TreeSort::NameAsc).expect("读树失败");
    assert!(
        tree.iter().any(|entry| entry.title == "未命名画布"),
        "后缀修改必须真的落库：{:?}",
        tree.iter()
            .map(|entry| entry.title.clone())
            .collect::<Vec<_>>()
    );
    let notice = cx
        .update(|_window, app| {
            host.read(app)
                .shell
                .read(app)
                .notice_text()
                .map(str::to_owned)
        })
        .unwrap_or_default();
    assert!(
        notice.contains("后缀"),
        "改后缀必须明确提醒用户类型可能变化：{notice:?}"
    );
}

/// 嵌入式画布是整行块：点在预览右侧空白只选中块，不跳转、不落 caret（真机反馈：
/// 块后面不该出现一条与块同高的光标）。
#[gpui::test]
async fn clicking_embedded_drawing_row_blank_selects_block_without_caret(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("embed-row-blank");
    let mut scene = gpui_excalidraw::core::scene::Scene::new();
    scene.add(gpui_excalidraw::core::factory::new_rectangle(
        10.0,
        20.0,
        120.0,
        80.0,
        &gpui_excalidraw::core::factory::ElementOptions::default(),
    ));
    let scene_json =
        gpui_excalidraw::scene_to_json(&scene, &gpui_excalidraw::core::scene::AppState::default())
            .expect("序列化画布失败");
    seed_note(&vault, "目标画布.excalidraw", &scene_json);
    seed_note(&vault, "入口", "![[目标画布.excalidraw]]\n");

    let (host, cx) = open_shell(cx, vault.clone());
    let row = tree_row(&vault, "入口");
    let selector: &'static str = Box::leak(format!("tree-row-{row}").into_boxed_str());
    click_selector(cx, selector);
    let view = active_view(&host, cx);
    cx.update(|_window, app| {
        view.update(app, |view, cx| {
            assert!(view.settle_images(std::time::Duration::from_secs(10), cx));
        });
    });
    cx.run_until_parked();
    let preview = cx
        .update(|_window, app| view.read(app).object_rects())
        .into_iter()
        .next()
        .map(|(_, rect)| rect)
        .expect("嵌入预览必须有矩形");
    // 预览右侧仍在整行块内：点击只选中块。
    let blank = point(
        preview.origin.x + preview.size.width + px(24.0),
        preview.center().y,
    );
    cx.simulate_click(blank, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_window, app| host.read(app).shell.read(app).active_note_title()),
        Some("入口".to_owned()),
        "点整行空白不能跳转目标画布"
    );
    assert!(
        cx.update(|_window, app| view.read(app).object_selected()),
        "点整行空白必须选中块"
    );
}
