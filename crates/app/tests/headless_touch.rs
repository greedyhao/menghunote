//! ADR 0035：触摸输入（轻触 / 拖动 / 长按）的 headless 集成测试。
//!
//! 这里喂的是**平台层的原始触点**（`gpui::TouchEvent`），与 Windows 子类化把
//! `WM_POINTER` 转出来的完全同形；识别与分发走 gpui 自带的跨平台触摸识别器：
//!
//! 1. **轻触** = 合成鼠标按下 + 抬起 → 侧栏行打开笔记、正文落 caret；
//! 2. **拖动** = 逐像素滚动 → 长文档向下滚；
//! 3. **长按** = `LongPressEvent` → 侧栏行弹出右键菜单；
//! 4. **鼠标/键盘不受影响**：`simulate_click` / `simulate_keystroke` 行为与触摸前一致。
//!
//! 像素级观感（触点跟手程度、惯性曲线、真实触摸屏/DPI）仍必须 Windows 真机验证；
//! 这里证明"触点 → 识别 → 状态变化"的链路，以及鼠标路径没有被触摸改动带偏。

use std::path::Path;
use std::time::Duration;

use gpui::{
    div, point, px, size, AppContext as _, Entity, InteractiveElement as _, Modifiers,
    ParentElement as _, Pixels, Point, Styled as _, TestAppContext, TouchEvent, TouchId,
    TouchPhase, VisualTestContext,
};
use menghunote_app::dev_vault::{self, DevVault, DEMO_TITLE};
use menghunote_app::editor::view::EditorView;
use menghunote_app::shell::AppShell;
use menghunote_storage::{append_updates, load_body_doc, StructureWriter, UpdateRecord, Vault};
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

fn temp_root(prefix: &str) -> TempDir {
    let root =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{prefix}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("创建 target/tmp 下的测试根目录失败");
    TempDirBuilder::new()
        .prefix("vault-")
        .tempdir_in(&root)
        .expect("在 target/tmp 下创建临时目录失败")
}

/// 空 vault（不播种演示树）：测试自己建笔记，行序稳定。
fn open_empty_vault(prefix: &str) -> (TempDir, Vault) {
    let dir = temp_root(prefix);
    let vault = Vault::open(dir.path().join("vault.sqlite3")).expect("打开临时 vault");
    (dir, vault)
}

/// dev vault（播种演示树）：验证"轻触 = 点击"用真实内容更接近用户路径。
fn open_dev_vault(prefix: &str) -> (TempDir, DevVault) {
    let dir = temp_root(prefix);
    let dev = dev_vault::open_vault_at(&dir.path().join("vault.sqlite3"))
        .expect("打开临时 dev vault 失败");
    (dir, dev)
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-touch".to_owned(), cx));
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

fn bounds_of(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("必须画出 selector={selector}"))
}

/// 结构树里某标题的行 selector（`debug_bounds` 只吃 `&'static str`，泄漏一次）。
fn row_selector(host: &Entity<ShellHost>, cx: &mut VisualTestContext, title: &str) -> &'static str {
    let index = cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .tree_snapshot()
            .iter()
            .position(|entry| entry.title == title)
            .unwrap_or_else(|| panic!("结构树里没有「{title}」"))
    });
    Box::leak(format!("tree-row-{index}").into_boxed_str())
}

fn active_view(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Entity<EditorView> {
    cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .active_editor_view()
            .expect("当前必须有打开的笔记")
    })
}

fn active_title(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_window, app| host.read(app).shell.read(app).active_note_title())
}

/// 一次原始触点（与 Windows 平台层喂给 gpui 的 `TouchEvent` 同形）。
fn touch(phase: TouchPhase, id: u64, position: Point<Pixels>) -> TouchEvent {
    TouchEvent {
        id: TouchId(id),
        phase,
        position,
        predicted_position: None,
        force: None,
    }
}

/// 画一帧：`run_until_parked` 不负责重绘，而 `debug_bounds` 读的是最近一帧的
/// 命中矩形（与 `simulate_click` 之后能查到 bounds 的机制一致）。
fn force_frame(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

fn tap_at(cx: &mut VisualTestContext, position: Point<Pixels>) {
    cx.simulate_event(touch(TouchPhase::Started, 1, position));
    cx.simulate_event(touch(TouchPhase::Ended, 1, position));
    cx.run_until_parked();
}

fn caret_byte(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> usize {
    let source = cx.update(|_window, app| view.read(app).source_text());
    cx.update(|_window, app| {
        view.read(app)
            .selection()
            .head()
            .to_source_byte(&source)
            .expect("caret 必须落在 source 边界")
            .get()
    })
}

/// 在空 vault 里建一篇正文（结构 CRDT → 投影 → 正文 A 事务）。
fn seed_note(vault: &Vault, title: &str, text: &str) {
    let mut writer = StructureWriter::open(vault, 1).expect("打开结构写入口失败");
    let seed = writer
        .doc()
        .create_note(title, 1)
        .expect("结构 CRDT 新建笔记失败");
    writer.commit("headless-touch-seed").expect("结构提交失败");

    let (doc, head) = load_body_doc(vault, &seed.body_doc_id, 1, None).expect("加载正文文档失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 head VV 失败");
    let update = doc.pending_update(&base).expect("导出正文增量失败");
    append_updates(
        vault,
        &seed.body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-touch", update)],
    )
    .expect("提交正文增量失败");
}

// ---------------------------------------------------------------------------
// 1. 轻触 = 点击
// ---------------------------------------------------------------------------

/// 轻触侧栏行 = 打开这篇笔记（合成鼠标按下/抬起，复用既有 `on_click`）。
#[gpui::test]
async fn tap_on_sidebar_row_opens_the_note(cx: &mut TestAppContext) {
    let (_dir, dev) = open_dev_vault("headless-touch-tap");
    let (host, cx) = open_shell(cx, dev.vault.clone());

    // 先打开另一篇，确保接下来的打开是"切换"而不是初始状态。
    let selector = row_selector(&host, cx, DEMO_TITLE);
    let row = bounds_of(cx, selector);
    assert_ne!(
        active_title(&host, cx),
        Some(DEMO_TITLE.to_owned()),
        "初始不应已经打开目标笔记"
    );

    tap_at(cx, row.center());

    assert_eq!(
        active_title(&host, cx),
        Some(DEMO_TITLE.to_owned()),
        "轻触侧栏行必须打开笔记"
    );
    close_shell(&host, cx);
}

/// 轻触正文 = 落 caret（不是滚动、不是选中整段）。
#[gpui::test]
async fn tap_on_body_places_the_caret(cx: &mut TestAppContext) {
    let (_dir, vault) = open_empty_vault("headless-touch-caret");
    seed_note(
        &vault,
        "触摸落 caret",
        "第一行文本\n第二行文本\n第三行文本\n",
    );
    let (host, cx) = open_shell(cx, vault);

    let view = active_view(&host, cx);
    let before = caret_byte(&view, cx);
    let pane = bounds_of(cx, "editor-pane");
    // 点正文靠下一点的位置：落 caret 到非零字节。
    let target = point(
        pane.origin.x + px(60.0),
        pane.origin.y + pane.size.height * 0.5,
    );
    tap_at(cx, target);

    let after = caret_byte(&view, cx);
    assert_ne!(
        before, after,
        "轻触正文必须移动 caret（before={before}, after={after}）"
    );
    assert!(after > 0, "caret 应落在正文内部（after={after}）");
    close_shell(&host, cx);
}

// ---------------------------------------------------------------------------
// 2. 拖动 = 滚动
// ---------------------------------------------------------------------------

/// 在正文上向上拖动 = 向下滚动（内容跟手），且不产生点击/选区。
#[gpui::test]
async fn touch_pan_scrolls_the_editor(cx: &mut TestAppContext) {
    let (_dir, vault) = open_empty_vault("headless-touch-pan");
    // 足够长：测试窗口约 1656×963，正文必须明显超过视口才可滚动。
    let long: String = (0..200)
        .map(|index| format!("第 {index:03} 行：触摸拖动应滚动正文\n"))
        .collect();
    seed_note(&vault, "长文档", &long);
    let (host, cx) = open_shell(cx, vault);

    let view = active_view(&host, cx);
    let before_scroll = cx.update(|_window, app| view.read(app).scroll_y());
    let before_caret = caret_byte(&view, cx);
    let pane = bounds_of(cx, "editor-pane");
    let start = point(
        pane.origin.x + pane.size.width * 0.5,
        pane.origin.y + pane.size.height * 0.6,
    );
    let end = point(start.x, start.y - px(120.0));

    cx.simulate_event(touch(TouchPhase::Started, 1, start));
    cx.simulate_event(touch(TouchPhase::Moved, 1, end));
    cx.run_until_parked();

    let after_scroll = cx.update(|_window, app| view.read(app).scroll_y());
    assert!(
        after_scroll > before_scroll + 1.0,
        "向上拖动必须向下滚动（before={before_scroll}, after={after_scroll}）"
    );
    assert_eq!(
        caret_byte(&view, cx),
        before_caret,
        "拖动是滚动，不能落 caret / 改选区"
    );

    cx.simulate_event(touch(TouchPhase::Ended, 1, end));
    cx.run_until_parked();
    close_shell(&host, cx);
}

/// 反向拖动（向下）= 向上滚回顶部。
#[gpui::test]
async fn touch_pan_back_towards_the_top(cx: &mut TestAppContext) {
    let (_dir, vault) = open_empty_vault("headless-touch-pan-back");
    let long: String = (0..200)
        .map(|index| format!("第 {index:03} 行：往回拖动\n"))
        .collect();
    seed_note(&vault, "长文档", &long);
    let (host, cx) = open_shell(cx, vault);

    let view = active_view(&host, cx);
    let pane = bounds_of(cx, "editor-pane");
    let start = point(
        pane.origin.x + pane.size.width * 0.5,
        pane.origin.y + pane.size.height * 0.6,
    );

    // 先向下滚一段。
    cx.simulate_event(touch(TouchPhase::Started, 1, start));
    cx.simulate_event(touch(
        TouchPhase::Moved,
        1,
        point(start.x, start.y - px(80.0)),
    ));
    cx.simulate_event(touch(
        TouchPhase::Ended,
        1,
        point(start.x, start.y - px(80.0)),
    ));
    cx.run_until_parked();
    let scrolled = cx.update(|_window, app| view.read(app).scroll_y());
    assert!(scrolled > 1.0, "第一段拖动应已滚下去（{scrolled}）");

    // 再向下拖回去。
    cx.simulate_event(touch(TouchPhase::Started, 2, start));
    cx.simulate_event(touch(
        TouchPhase::Moved,
        2,
        point(start.x, start.y + px(80.0)),
    ));
    cx.run_until_parked();
    let back = cx.update(|_window, app| view.read(app).scroll_y());
    assert!(
        back < scrolled,
        "向下拖动必须往回滚（scrolled={scrolled}, back={back}）"
    );
    cx.simulate_event(touch(
        TouchPhase::Ended,
        2,
        point(start.x, start.y + px(80.0)),
    ));
    cx.run_until_parked();
    close_shell(&host, cx);
}

// ---------------------------------------------------------------------------
// 3. 双指轻触 = 右键菜单
// ---------------------------------------------------------------------------

/// 双指轻触（平台层判定后入队的右键请求）→ 合成右键按下 → 打开该行的右键菜单。
#[gpui::test]
async fn two_finger_tap_request_opens_the_row_context_menu(cx: &mut TestAppContext) {
    let (_dir, dev) = open_dev_vault("headless-touch-twofinger");
    let (host, cx) = open_shell(cx, dev.vault.clone());

    let selector = row_selector(&host, cx, DEMO_TITLE);
    let row = bounds_of(cx, selector);
    assert!(cx.debug_bounds("menu-item-0").is_none(), "前置：还没有菜单");

    // 平台层（Windows 子类）判定"双指轻触"后走的就是这个入口。
    menghunote_app::platform::touch::request_context_menu(row.center());
    force_frame(cx); // render 消费队列 → window.defer
    cx.run_until_parked(); // defer 回调里合成右键按下
    force_frame(cx); // 画出菜单

    assert!(
        cx.debug_bounds("menu-item-0").is_some(),
        "双指轻触必须打开右键菜单（第一项「重命名…」）"
    );
    close_shell(&host, cx);
}

// ---------------------------------------------------------------------------
// 4. 长按 = 右键菜单
// ---------------------------------------------------------------------------

/// 长按侧栏行 = 弹出该行的右键菜单（合成一次右键按下，复用 `open_row_menu`）。
#[gpui::test]
async fn long_press_opens_the_row_context_menu(cx: &mut TestAppContext) {
    let (_dir, dev) = open_dev_vault("headless-touch-longpress");
    let (host, cx) = open_shell(cx, dev.vault.clone());

    let selector = row_selector(&host, cx, DEMO_TITLE);
    let row = bounds_of(cx, selector);
    let _ = row;

    cx.simulate_event(touch(TouchPhase::Started, 1, row.center()));
    // 长按阈值 500ms：推进测试时钟让识别器的定时器触发；长按监听只记位置，
    // 下一帧 `AppShell::render` 才把右键按下派发出去（`window.defer`），
    // 菜单状态落定后再画一帧，`debug_bounds` 才能查到菜单。
    cx.executor().advance_clock(Duration::from_millis(650));
    cx.run_until_parked();
    force_frame(cx);

    assert!(
        cx.debug_bounds("menu-item-0").is_some(),
        "长按侧栏行必须打开右键菜单（第一项「重命名…」）"
    );

    // 抬手：长按已经消费了这次触摸，不应再合成点击。
    cx.simulate_event(touch(TouchPhase::Ended, 1, row.center()));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("menu-item-0").is_some(),
        "抬手不应关掉刚打开的菜单"
    );
    close_shell(&host, cx);
}

/// 短按（< 长按阈值）不弹菜单，而是正常点击。
#[gpui::test]
async fn short_tap_does_not_open_the_context_menu(cx: &mut TestAppContext) {
    let (_dir, dev) = open_dev_vault("headless-touch-shorttap");
    let (host, cx) = open_shell(cx, dev.vault.clone());

    let selector = row_selector(&host, cx, DEMO_TITLE);
    let row = bounds_of(cx, selector);
    cx.simulate_event(touch(TouchPhase::Started, 1, row.center()));
    cx.simulate_event(touch(TouchPhase::Ended, 1, row.center()));
    cx.run_until_parked();

    assert!(
        cx.debug_bounds("menu-item-0").is_none(),
        "短按不能弹右键菜单"
    );
    assert_eq!(
        active_title(&host, cx),
        Some(DEMO_TITLE.to_owned()),
        "短按要按点击处理"
    );
    close_shell(&host, cx);
}

// ---------------------------------------------------------------------------
// 5. 鼠标/键盘不受影响
// ---------------------------------------------------------------------------

/// 触摸接入后，物理鼠标点击仍然打开笔记（`simulate_click` 走 `PlatformInput::Mouse*`）。
#[gpui::test]
async fn mouse_click_still_opens_rows(cx: &mut TestAppContext) {
    let (_dir, dev) = open_dev_vault("headless-touch-mouse");
    let (host, cx) = open_shell(cx, dev.vault.clone());

    let selector = row_selector(&host, cx, DEMO_TITLE);
    let row = bounds_of(cx, selector);
    cx.simulate_click(row.center(), Modifiers::default());
    cx.run_until_parked();

    assert_eq!(
        active_title(&host, cx),
        Some(DEMO_TITLE.to_owned()),
        "鼠标点击路径必须保持原样"
    );
    assert!(
        cx.debug_bounds("menu-item-0").is_none(),
        "左键点击不能顺带弹菜单"
    );
    close_shell(&host, cx);
}

/// 触摸之后键盘仍可编辑（合成点击落 caret + 键盘输入改变正文）。
#[gpui::test]
async fn keyboard_still_edits_after_touch(cx: &mut TestAppContext) {
    let (_dir, vault) = open_empty_vault("headless-touch-keyboard");
    seed_note(&vault, "键盘", "abc\n");
    let (host, cx) = open_shell(cx, vault);

    let view = active_view(&host, cx);
    let pane = bounds_of(cx, "editor-pane");
    tap_at(
        cx,
        point(
            pane.origin.x + px(40.0),
            pane.origin.y + pane.size.height * 0.5,
        ),
    );
    cx.simulate_keystrokes("hello");
    cx.run_until_parked();

    let source = cx.update(|_window, app| view.read(app).source_text());
    assert!(
        source.contains("hello"),
        "触摸落 caret 后键盘输入应写进正文：{source:?}"
    );
    close_shell(&host, cx);
}

// ---------------------------------------------------------------------------
// 6. 紧凑布局（窄窗口 / 手机竖屏）
// ---------------------------------------------------------------------------

/// 窄窗口：侧栏/图标栏收进抽屉，标题栏「☰」打开抽屉，点抽屉外关闭。
#[gpui::test]
async fn compact_window_hides_sidebars_until_the_drawer_opens(cx: &mut TestAppContext) {
    let (_dir, dev) = open_dev_vault("headless-touch-compact");
    let (host, cx) = open_shell(cx, dev.vault.clone());

    // 宽窗口（测试默认 1656 宽）：侧栏常驻；宽屏**没有**整条空白顶栏，
    // 手动折叠开关在左侧图标栏（ribbon）首项，笔记区直接顶到窗口顶部。
    assert!(cx.debug_bounds("ribbon").is_some(), "宽窗口图标栏应常驻");
    assert!(
        cx.debug_bounds("app-top-bar").is_none(),
        "宽窗口不应有整条空白顶栏"
    );
    let wide_ribbon = bounds_of(cx, "ribbon");
    let wide_toggle = bounds_of(cx, "compact-sidebar-toggle");
    assert!(
        wide_toggle.origin.y.as_f32() >= wide_ribbon.origin.y.as_f32() - 0.5
            && wide_toggle.origin.y.as_f32() + wide_toggle.size.height.as_f32()
                <= wide_ribbon.origin.y.as_f32() + wide_ribbon.size.height.as_f32() + 0.5,
        "宽屏开关必须在 ribbon 内：ribbon={wide_ribbon:?} toggle={wide_toggle:?}"
    );

    // 手机竖屏尺寸（420×860 逻辑像素）。
    cx.simulate_resize(size(px(420.0), px(860.0)));
    force_frame(cx);
    assert!(
        cx.debug_bounds("ribbon").is_none(),
        "紧凑布局图标栏应收进抽屉"
    );
    assert!(
        cx.debug_bounds("tree-row-0").is_none(),
        "紧凑布局侧栏应收起"
    );

    // 轻触「☰」→ 抽屉展开（同时验证紧凑控件也能被触摸点到）。
    // 开关在**固定顶栏**里：抽屉从顶栏下方展开，开关始终可点（Obsidian 式）。
    let bar = bounds_of(cx, "app-top-bar");
    let toggle = bounds_of(cx, "compact-sidebar-toggle");
    assert!(
        toggle.origin.y.as_f32() >= bar.origin.y.as_f32() - 0.5
            && toggle.origin.y.as_f32() + toggle.size.height.as_f32()
                <= bar.origin.y.as_f32() + bar.size.height.as_f32() + 0.5,
        "侧栏开关必须固定在顶栏内：bar={bar:?} toggle={toggle:?}"
    );
    tap_at(cx, toggle.center());
    force_frame(cx);
    assert!(
        cx.debug_bounds("compact-sidebar-drawer").is_some(),
        "轻触 ☰ 必须展开抽屉"
    );
    let drawer = bounds_of(cx, "compact-sidebar-drawer");
    assert!(
        drawer.origin.y.as_f32() >= bar.origin.y.as_f32() + bar.size.height.as_f32() - 0.5,
        "抽屉必须从固定顶栏下方展开（开关不被抽屉盖住）：drawer={drawer:?} bar={bar:?}"
    );
    assert!(cx.debug_bounds("ribbon").is_some(), "抽屉里应包含图标栏");
    assert!(
        cx.debug_bounds("tree-row-0").is_some(),
        "抽屉里应包含笔记树"
    );

    // 点抽屉外 → 关闭。
    cx.simulate_click(point(px(400.0), px(400.0)), Modifiers::default());
    force_frame(cx);
    assert!(
        cx.debug_bounds("compact-sidebar-drawer").is_none(),
        "点抽屉外必须收起抽屉"
    );
    close_shell(&host, cx);
}

// ---------------------------------------------------------------------------
// 6b. 宽屏手动折叠侧栏（不再只能靠窄屏自动收起）
// ---------------------------------------------------------------------------

/// 宽窗口：ribbon 首项的固定开关可以**手动**折叠侧栏面板，再点恢复；
/// 折叠时**左侧图标快捷栏（ribbon）保留**、正文吃掉侧栏让出的宽度，
/// 开关仍可点（不再只能靠窄屏自动收起）。宽屏没有整条空白顶栏。
#[gpui::test]
async fn wide_window_toggle_manually_collapses_and_restores_the_sidebar(cx: &mut TestAppContext) {
    let (_dir, dev) = open_dev_vault("headless-touch-wide-collapse");
    let (host, cx) = open_shell(cx, dev.vault.clone());

    // 宽窗口默认展开：ribbon + 侧栏都在，开关在 ribbon 首项；
    // 没有整条空白顶栏，笔记区直接从窗口顶部开始。
    assert!(cx.debug_bounds("ribbon").is_some(), "宽窗口图标栏默认常驻");
    assert!(cx.debug_bounds("sidebar").is_some(), "宽窗口侧栏默认常驻");
    assert!(
        cx.debug_bounds("app-top-bar").is_none(),
        "宽窗口不应有整条空白顶栏"
    );
    let ribbon = bounds_of(cx, "ribbon");
    let toggle = bounds_of(cx, "compact-sidebar-toggle");
    assert!(
        toggle.origin.y.as_f32() >= ribbon.origin.y.as_f32() - 0.5
            && toggle.origin.y.as_f32() + toggle.size.height.as_f32()
                <= ribbon.origin.y.as_f32() + ribbon.size.height.as_f32() + 0.5,
        "侧栏开关必须在 ribbon 内：ribbon={ribbon:?} toggle={toggle:?}"
    );
    let expanded_pane = bounds_of(cx, "editor-pane");
    assert!(
        expanded_pane.origin.y.as_f32() <= 0.5,
        "宽屏笔记区必须顶到窗口顶部（不能为开关留空行）：{expanded_pane:?}"
    );

    // 点「☰」→ 宽屏手动折叠：只收起侧栏面板，ribbon（快捷栏）与笔记树对比。
    cx.simulate_click(toggle.center(), Modifiers::default());
    force_frame(cx);
    assert!(
        cx.debug_bounds("ribbon").is_some(),
        "手动折叠后左侧图标快捷栏（ribbon）必须保留"
    );
    assert!(
        cx.debug_bounds("sidebar").is_none(),
        "手动折叠后侧栏面板必须隐藏"
    );
    assert!(
        cx.debug_bounds("tree-row-0").is_none(),
        "手动折叠后笔记树必须隐藏"
    );
    assert!(
        cx.debug_bounds("compact-sidebar-drawer").is_none(),
        "宽屏折叠不是抽屉（不应出现 compact-sidebar-drawer）"
    );
    assert!(
        cx.debug_bounds("compact-sidebar-toggle").is_some(),
        "折叠后固定开关必须保留（否则无法展开）"
    );
    let collapsed_pane = bounds_of(cx, "editor-pane");
    assert!(
        collapsed_pane.size.width.as_f32() > expanded_pane.size.width.as_f32(),
        "折叠后正文必须变宽：expanded={expanded_pane:?} collapsed={collapsed_pane:?}"
    );
    assert!(
        collapsed_pane.origin.x.as_f32() < expanded_pane.origin.x.as_f32() + 0.5,
        "折叠后正文必须左移：expanded={expanded_pane:?} collapsed={collapsed_pane:?}"
    );

    // 再点一次恢复。
    let toggle = bounds_of(cx, "compact-sidebar-toggle");
    cx.simulate_click(toggle.center(), Modifiers::default());
    force_frame(cx);
    assert!(cx.debug_bounds("ribbon").is_some(), "再点必须恢复图标栏");
    assert!(cx.debug_bounds("sidebar").is_some(), "再点必须恢复侧栏");
    assert!(
        cx.update(|_window, app| !host.read(app).shell.read(app).sidebar_collapsed()),
        "恢复后折叠状态必须复位"
    );
    close_shell(&host, cx);
}
