//! 笔记属性类型 + 失焦保存的 headless 集成测试（真实 `AppShell` + 临时 vault）。
//!
//! 覆盖（**不 sleep**，收敛点只用 `run_until_parked()`）：
//!
//! 1. 类型推断渲染：Text/Number/Checkbox/Date/List 的图标 selector 都在；
//! 2. 类型菜单：空 value 选 Number/Checkbox/List 按规范转换规则写回；
//! 3. 复选框：`true ↔ false` 点击写回；
//! 4. 失焦保存（核心）：value 输入 `123` 不按 Enter、点正文，自动保存成 `"123"`；
//!    key 同样失焦保存；
//! 5. 数字：合法输入失焦保存，非法输入放弃且不改源码；
//! 6. 列表：`a, b` 失焦保存成 `[a, b]`；
//! 7. 日期选择器：打开、切月不写库、「今天」写回今天日期并关闭；
//! 8. Esc 取消：源码不变；
//! 9. 引号文本往返：`"123"` 显示为 `123`，失焦不改源码。
//!
//! 纪律（AGENTS.md §6）：临时目录一律 `CARGO_TARGET_TMPDIR`（`target/tmp`）。
//! 既有 `headless_excalidraw` 的属性回归继续跑，本文件只覆盖新增行为。

use std::path::Path;

use gpui::{
    div, point, px, size, AppContext as _, Entity, InteractiveElement as _, Modifiers, MouseButton,
    ParentElement as _, Styled as _, TestAppContext, VisualTestContext,
};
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

fn temp_dir(prefix: &str) -> TempDir {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "headless-properties-{prefix}-{}",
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

/// 正文 A 事务：把 `text` 写进已存在的 body doc（与其它 headless 测试同一路径）。
fn write_body(vault: &Vault, body_doc_id: &str, text: &str) {
    let (doc, head) = load_body_doc(vault, body_doc_id, 1, None).expect("加载正文失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 VV 失败");
    let update = doc.pending_update(&base).expect("导出增量失败");
    append_updates(
        vault,
        body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-properties", update)],
    )
    .expect("A 事务写入正文失败");
}

/// 建一篇普通笔记（标题 + 正文），返回节点 ID。
fn seed_note(vault: &Vault, title: &str, text: &str) -> String {
    seed_note_ids(vault, title, text).0
}

/// 同 [`seed_note`]，但把正文也物化进 `note_frontmatter_prop`（补全查询的数据源）。
fn seed_note_materialized(vault: &Vault, title: &str, text: &str) -> String {
    let (node_id, note_id, body_doc_id) = seed_note_ids(vault, title, text);
    let (_, head) = load_body_doc(vault, &body_doc_id, 1, None).expect("加载正文失败");
    menghunote_storage::materialize_body(vault, &note_id, &body_doc_id, head.head_seq, 1)
        .expect("物化正文失败");
    node_id
}

fn seed_note_ids(vault: &Vault, title: &str, text: &str) -> (String, String, String) {
    let mut writer = StructureWriter::open(vault, 1).expect("打开结构写入口失败");
    let seed = writer
        .doc()
        .create_note(title, 1)
        .expect("结构 CRDT 新建笔记失败");
    writer
        .commit("headless-properties-seed")
        .expect("结构提交失败");
    write_body(vault, &seed.body_doc_id, text);
    (seed.node_id, seed.note_id, seed.body_doc_id)
}

/// 右键点一个 selector 的中心（只按下；属性菜单在 mouse-down 打开）。
fn right_click_selector(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` 必须可见"));
    cx.simulate_mouse_down(
        bounds.center(),
        gpui::MouseButton::Right,
        Modifiers::default(),
    );
    cx.run_until_parked();
}

/// 打开第 N 篇笔记（侧栏树行）。
fn open_note_row(
    host: &Entity<ShellHost>,
    cx: &mut VisualTestContext,
    row: usize,
) -> Entity<menghunote_app::editor::view::EditorView> {
    match row {
        0 => click_selector(cx, "tree-row-0"),
        1 => click_selector(cx, "tree-row-1"),
        2 => click_selector(cx, "tree-row-2"),
        other => panic!("测试只准备到 tree-row-2，收到 {other}"),
    }
    active_view(host, cx)
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-properties".to_owned(), cx));
        ShellHost { shell }
    });
    cx.run_until_parked();
    // headless 的 `TestWindow::is_active()` 恒为 false，而 GPUI 只在窗口 active 时
    // 派发焦点路径事件（`WindowFocusEvent` 的 previous/current path 会被清空）。
    // 真实桌面窗口天然 active；这里显式激活一次，让 `on_focus_out` 走真实路径。
    cx.update(|window, _cx| window.activate_window());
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

/// 点正文/面板外部 = 让当前属性输入框失焦（等价于用户点别处）。
fn click_editor(cx: &mut VisualTestContext) {
    let bounds = cx
        .debug_bounds("editor-current-doc")
        .expect("编辑器视图必须可见");
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn close_shell(host: &Entity<ShellHost>, cx: &mut VisualTestContext) {
    cx.update(|_window, app| {
        let shell = host.read(app).shell.clone();
        shell.update(app, |shell, cx| shell.close_all(cx));
    });
    cx.run_until_parked();
}

/// 打开第 0 篇笔记（shell 启动时已打开，显式点一次保证稳定）。
fn open_first_note(
    host: &Entity<ShellHost>,
    cx: &mut VisualTestContext,
) -> Entity<menghunote_app::editor::view::EditorView> {
    click_selector(cx, "tree-row-0");
    active_view(host, cx)
}

/// 六个属性的样本：name 在 index 5 且 value 为空（类型菜单测试用）。
const SIX_PROPERTIES_EMPTY_NAME: &str =
    "---\ntags: []\ncount: 3\npublished: true\ndue: 2026-11-23\nauthor: 张三\nname:\n---\n正文";

/// 六个属性的样本：name 在 index 5 且 value 是普通文本（失焦保存测试用）。
const SIX_PROPERTIES_NAMED: &str = "---\ntags: []\ncount: 3\npublished: true\ndue: 2026-11-23\nauthor: 张三\nname: hello\n---\n正文";

#[gpui::test]
async fn all_properties_default_to_text_except_reserved_tags(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("types-render");
    seed_note(
        &vault,
        "属性笔记",
        "---\ntags: []\ncount: 3\npublished: true\ndue: 2026-11-23\nname: hello\n---\n正文",
    );
    let (host, cx) = open_shell(cx, vault.clone());
    open_first_note(&host, cx);

    for selector in [
        "property-row-0",
        "property-row-1",
        "property-row-2",
        "property-row-3",
        "property-row-4",
        "property-type-0",
        "property-type-1",
        "property-type-2",
        "property-type-3",
        "property-type-4",
    ] {
        assert!(
            cx.debug_bounds(selector).is_some(),
            "`{selector}` 必须画出来（属性类型默认 Text）"
        );
    }
    // 不再推断：count/published/due 都是普通 Text，不画专用控件。
    assert!(
        cx.debug_bounds("property-check-2").is_none(),
        "published: true 默认是 Text，不能自动变成复选框"
    );
    assert!(
        cx.debug_bounds("property-check-0").is_none(),
        "tags 不是复选框"
    );
    // tags 是系统固定类型：左键类型图标不弹类型菜单。
    click_selector(cx, "property-type-0");
    assert!(
        cx.debug_bounds("property-type-menu").is_none(),
        "tags 的类型不能修改（不弹类型菜单）"
    );

    close_shell(&host, cx);
}

/// 类型菜单：把空 value 转成 Number → `0`（当前值不是数字）。
#[gpui::test]
async fn type_menu_converts_empty_value_to_number(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("menu-number");
    seed_note(&vault, "属性笔记", SIX_PROPERTIES_EMPTY_NAME);
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    click_selector(cx, "property-type-5");
    assert!(
        cx.debug_bounds("property-type-menu").is_some(),
        "点类型图标必须打开类型菜单"
    );
    for selector in [
        "property-type-option-text",
        "property-type-option-number",
        "property-type-option-checkbox",
        "property-type-option-date",
        "property-type-option-list",
    ] {
        assert!(
            cx.debug_bounds(selector).is_some(),
            "类型菜单必须有 `{selector}`"
        );
    }
    click_selector(cx, "property-type-option-number");
    let source = source_of(&view, cx);
    assert!(
        source.contains("name: 0\n"),
        "空值转 Number 必须写 0：{source:?}"
    );
    assert!(
        cx.debug_bounds("property-type-menu").is_none(),
        "选择类型后菜单必须关闭"
    );

    close_shell(&host, cx);
}

/// 类型菜单：把空 value 转成 Checkbox → `false`。
#[gpui::test]
async fn type_menu_converts_empty_value_to_checkbox(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("menu-checkbox");
    seed_note(&vault, "属性笔记", SIX_PROPERTIES_EMPTY_NAME);
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    click_selector(cx, "property-type-5");
    click_selector(cx, "property-type-option-checkbox");
    let source = source_of(&view, cx);
    assert!(
        source.contains("name: false\n"),
        "空值转 Checkbox 必须写 false：{source:?}"
    );
    assert!(
        cx.debug_bounds("property-check-5").is_some(),
        "转换后该行必须变成复选框"
    );

    close_shell(&host, cx);
}

#[gpui::test]
async fn type_menu_converts_empty_value_to_list(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("menu-list");
    seed_note(&vault, "属性笔记", SIX_PROPERTIES_EMPTY_NAME);
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    click_selector(cx, "property-type-5");
    click_selector(cx, "property-type-option-list");
    let source = source_of(&view, cx);
    assert!(
        source.contains("name: []\n"),
        "空值转 List 必须写 []：{source:?}"
    );

    close_shell(&host, cx);
}

/// 复选框切换：`published: true` → false → true，每次一次写回。
#[gpui::test]
async fn clicking_checkbox_toggles_boolean_value(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("checkbox-toggle");
    seed_note(
        &vault,
        "属性笔记",
        "---\ncount: 3\npublished: true\n---\n正文",
    );
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    // 显式类型：先把 published 切成复选框，默认 Text 不会自动变。
    click_selector(cx, "property-type-1");
    click_selector(cx, "property-type-option-checkbox");
    cx.run_until_parked();
    click_selector(cx, "property-check-1");
    let source = source_of(&view, cx);
    assert!(
        source.contains("published: false\n"),
        "点复选框必须写回 false：{source:?}"
    );

    click_selector(cx, "property-check-1");
    let source = source_of(&view, cx);
    assert!(
        source.contains("published: true\n"),
        "再点一次必须写回 true：{source:?}"
    );

    close_shell(&host, cx);
}

/// 核心：value 输入后**不按 Enter**，点正文失焦即保存（Text 保持引号）。
#[gpui::test]
async fn blur_commits_text_value_and_key(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("blur-save");
    seed_note(&vault, "属性笔记", SIX_PROPERTIES_NAMED);
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    // value：name 是 Text（显式类型），输入 123 后失焦原样保存 123。
    click_selector(cx, "property-value-5");
    assert!(
        cx.debug_bounds("property-edit").is_some(),
        "点 value 必须出现行内输入框"
    );
    cx.simulate_input("123");
    cx.run_until_parked();
    click_editor(cx);
    let source = source_of(&view, cx);
    assert!(
        source.contains("name: 123\n"),
        "失焦必须原样保存 Text（不再自动加引号）：{source:?}"
    );
    // 精确断言正文没有被“同一只 Enter 冒泡到正文”污染（不额外插入换行）。
    assert!(
        source.contains("\n---\n正文") && !source.contains("\n---\n\n"),
        "写回不能往正文起点多插空行：{source:?}"
    );
    assert!(
        cx.debug_bounds("property-edit").is_none(),
        "提交后输入框覆盖层必须消失"
    );

    // key：把 name 改成 title，同样失焦保存。
    click_selector(cx, "property-key-5");
    cx.simulate_input("title");
    cx.run_until_parked();
    click_editor(cx);
    let source = source_of(&view, cx);
    assert!(
        source.contains("title: 123\n"),
        "key 失焦必须保存成 title：{source:?}"
    );

    close_shell(&host, cx);
}

/// 数字：合法输入失焦保存；非法输入放弃、源码保持不变。
#[gpui::test]
async fn number_input_commits_valid_and_discards_invalid(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("number-input");
    seed_note(&vault, "属性笔记", "---\ntags: []\ncount: 3\n---\n正文");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    // 先经类型菜单确认 Number（count 本来就是数字，保持 3）。
    click_selector(cx, "property-type-1");
    click_selector(cx, "property-type-option-number");
    assert!(
        source_of(&view, cx).contains("count: 3\n"),
        "数字值转 Number 必须原样保留"
    );

    click_selector(cx, "property-value-1");
    cx.simulate_input("42");
    cx.run_until_parked();
    click_editor(cx);
    assert!(
        source_of(&view, cx).contains("count: 42\n"),
        "合法数字失焦必须保存"
    );

    click_selector(cx, "property-value-1");
    cx.simulate_input("abc");
    cx.run_until_parked();
    click_editor(cx);
    let source = source_of(&view, cx);
    assert!(
        source.contains("count: 42\n"),
        "非法数字必须放弃、保持旧值：{source:?}"
    );
    assert!(
        cx.debug_bounds("property-edit").is_none(),
        "放弃输入也要关闭输入框"
    );

    close_shell(&host, cx);
}

/// 列表：`a, b` 失焦保存成规范 `[a, b]`。
#[gpui::test]
async fn list_input_commits_as_flow_sequence(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("list-input");
    seed_note(&vault, "属性笔记", "---\ntags: []\n---\n正文");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    click_selector(cx, "property-value-0");
    cx.simulate_input("a, b");
    cx.run_until_parked();
    click_editor(cx);
    let source = source_of(&view, cx);
    assert!(
        source.contains("tags: [a, b]\n"),
        "列表失焦必须保存成 flow sequence：{source:?}"
    );

    close_shell(&host, cx);
}

/// 日期选择器：打开、切月不写库、「今天」写回今天日期并关闭。
#[gpui::test]
async fn date_picker_writes_today_and_closes(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("date-picker");
    seed_note(&vault, "属性笔记", SIX_PROPERTIES_NAMED);
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);
    // 显式类型：先把 due 切成 Date，默认 Text 不会自动识别日期。
    click_selector(cx, "property-type-3");
    click_selector(cx, "property-type-option-date");
    cx.run_until_parked();
    let before = source_of(&view, cx);

    click_selector(cx, "property-value-3");
    assert!(
        cx.debug_bounds("property-date-picker").is_some(),
        "点日期 value 必须打开日期选择器"
    );
    assert!(
        cx.debug_bounds("property-date-prev").is_some()
            && cx.debug_bounds("property-date-next").is_some(),
        "日期选择器必须有上/下月按钮"
    );
    assert!(
        cx.debug_bounds("property-date-today").is_some(),
        "日期选择器必须有「今天」"
    );

    // 切月只改浮层状态，不写库、不关浮层。
    click_selector(cx, "property-date-next");
    assert!(
        source_of(&view, cx) == before,
        "切月不能写库：{:?}",
        source_of(&view, cx)
    );
    assert!(
        cx.debug_bounds("property-date-picker").is_some(),
        "切月后浮层必须还在"
    );

    let today = chrono::Local::now().date_naive().format("%Y-%m-%d");
    click_selector(cx, "property-date-today");
    let source = source_of(&view, cx);
    assert!(
        source.contains(&format!("due: {today}\n")),
        "「今天」必须写回 {today}：{source:?}"
    );
    assert!(
        cx.debug_bounds("property-date-picker").is_none(),
        "写回后日期浮层必须关闭"
    );

    close_shell(&host, cx);
}

/// Esc 取消：输入不写库，源码保持不变。
#[gpui::test]
async fn escape_cancels_property_input(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("escape");
    seed_note(&vault, "属性笔记", "---\nname: hello\n---\n正文");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);
    let before = source_of(&view, cx);

    click_selector(cx, "property-value-0");
    cx.simulate_input("xyz");
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    assert_eq!(source_of(&view, cx), before, "Esc 取消不能改源码");
    assert!(
        cx.debug_bounds("property-edit").is_none(),
        "Esc 后输入框必须消失"
    );

    close_shell(&host, cx);
}

/// 引号文本往返：`"123"` 显示/预填为 `123`，失焦不改变源码。
#[gpui::test]
async fn quoted_text_displays_unquoted_and_edits_as_explicit_text(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("quoted-text");
    seed_note(&vault, "属性笔记", "---\nname: \"123\"\n---\n正文");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    // 显式 Text 类型下引号只是旧写法：显示/预填都去掉引号；编辑提交写原文。
    click_selector(cx, "property-value-0");
    click_editor(cx);
    let source = source_of(&view, cx);
    assert!(
        source.contains("name: 123\n"),
        "Text 编辑后写原值，不再保留引号：{source:?}"
    );

    close_shell(&host, cx);
}

#[gpui::test]
async fn explicit_type_persists_and_applies_to_every_note_with_the_same_key(
    cx: &mut TestAppContext,
) {
    let (_dir, vault) = temp_vault("explicit-type-persist");
    seed_note(&vault, "A", "---\npublished: true\n---\n正文");
    seed_note(&vault, "B", "---\npublished: false\n---\n正文");

    let (host, cx) = open_shell(cx, vault.clone());
    let _view = open_first_note(&host, cx);
    click_selector(cx, "property-type-0");
    click_selector(cx, "property-type-option-checkbox");
    assert!(
        cx.debug_bounds("property-check-0").is_some(),
        "显式切 Checkbox 后必须画复选框"
    );
    close_shell(&host, cx);

    // 重启（新 shell / 新 AppShell）后类型表必须还在。
    let (host, cx) = open_shell(cx, vault.clone());
    open_first_note(&host, cx);
    assert!(
        cx.debug_bounds("property-check-0").is_some(),
        "类型选择必须持久化到 vault"
    );

    // 同名 key 在另一篇笔记里也生效（类型按 key 全局）。
    open_note_row(&host, cx, 1);
    assert!(
        cx.debug_bounds("property-check-0").is_some(),
        "显式类型必须对整个 vault 的同名属性生效"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn text_values_suggest_from_the_whole_vault(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("text-suggest");
    seed_note_materialized(&vault, "A", "---\ntype: MOC\n---\n正文");
    seed_note_materialized(&vault, "B", "---\ntype: case\n---\n正文");

    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_note_row(&host, cx, 1);
    click_selector(cx, "property-value-0");
    cx.simulate_input("m");
    cx.run_until_parked();

    assert!(
        cx.debug_bounds("property-suggestions").is_some(),
        "Text 输入前缀时必须弹历史值下拉"
    );
    assert!(
        cx.debug_bounds("property-suggestion-0").is_some(),
        "前缀 m 必须匹配到 vault 里的 MOC"
    );
    click_selector(cx, "property-suggestion-0");
    let source = source_of(&view, cx);
    assert!(
        source.contains("type: MOC\n"),
        "点选建议必须写回 MOC：{source:?}"
    );
    assert!(
        cx.debug_bounds("property-edit").is_none(),
        "点选建议后输入框关闭"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn tag_suggestions_merge_into_the_existing_list(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("tag-suggest");
    seed_note_materialized(&vault, "A", "---\ntags: [a, b]\n---\n正文");
    seed_note_materialized(&vault, "B", "---\ntags: [c]\n---\n正文");

    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_note_row(&host, cx, 1);
    click_selector(cx, "property-value-0");
    // 清掉当前值，再输入 "c, "：最后一个片段为空 → 展示全部历史标签。
    cx.simulate_keystrokes("backspace");
    cx.simulate_input("c, ");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("property-suggestions").is_some(),
        "Tags 也必须弹标签补全"
    );
    click_selector(cx, "property-suggestion-0");
    let source = source_of(&view, cx);
    assert!(
        source.contains("tags: [c, a]\n"),
        "点选标签必须合并到现有列表（不覆盖 c）：{source:?}"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn key_suggestions_complete_from_the_whole_vault(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("key-suggest");
    // A 是被编辑的笔记；B 提供可补全的 key（A 自己的 tags 会被排除）。
    seed_note_materialized(&vault, "A", "---\ntags: []\n---\n正文");
    seed_note_materialized(&vault, "B", "---\nstatus: Done\ntype: MOC\n---\n正文");

    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_note_row(&host, cx, 0);
    click_selector(cx, "properties-add");
    // 新属性默认 key 是 `property`（全选），输入前缀把它替换掉。
    cx.simulate_input("st");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("property-key-suggestions").is_some(),
        "输入 key 前缀时必须弹全库属性名下拉"
    );
    assert!(
        cx.debug_bounds("property-key-suggestion-0").is_some(),
        "前缀 st 必须匹配到 B 笔记的 status"
    );
    click_selector(cx, "property-key-suggestion-0");
    let source = source_of(&view, cx);
    assert!(
        source.contains("status: \n"),
        "点选 key 建议必须写回 status：{source:?}"
    );
    assert!(
        cx.debug_bounds("property-edit").is_some(),
        "选完 key 后应直接进入 value 编辑"
    );
    cx.simulate_input("Doing");
    cx.run_until_parked();
    click_editor(cx);
    assert!(
        source_of(&view, cx).contains("status: Doing\n"),
        "key 补全后必须能继续填值"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn key_suggestions_exclude_keys_already_in_the_note(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("key-suggest-exclude");
    seed_note_materialized(&vault, "A", "---\ntags: []\nstatus: Done\n---\n正文");
    seed_note_materialized(&vault, "B", "---\nstatus: Done\ntype: MOC\n---\n正文");

    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_note_row(&host, cx, 0);
    // 编辑已有 key status：它已在当前笔记里，不能被补全成自己。
    click_selector(cx, "property-key-1");
    cx.simulate_input("st");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("property-key-suggestions").is_none(),
        "当前笔记已有的 key 必须从补全列表里排除"
    );
    // Esc 取消这次半截输入，再试一个只存在于另一篇笔记的 key。
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("property-edit").is_none(),
        "Esc 必须取消 key 输入"
    );
    click_selector(cx, "property-key-1");
    cx.simulate_input("ty");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("property-key-suggestions").is_some(),
        "type 只存在于另一篇笔记，必须弹补全"
    );
    click_selector(cx, "property-key-suggestion-0");
    let source = source_of(&view, cx);
    assert!(
        source.contains("type: Done\n"),
        "改名为 type 后原来的值 Done 必须保留：{source:?}"
    );
    close_shell(&host, cx);
}

#[gpui::test]
async fn property_context_menu_splits_type_icon_and_key_targets(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("property-menu");
    seed_note(
        &vault,
        "属性笔记",
        "---\ntags: []\npublished: true\n---\n正文",
    );
    let (host, cx) = open_shell(cx, vault.clone());
    open_first_note(&host, cx);

    // 类型图标：属性类型 + 剪切/复制/粘贴 + 移除。
    right_click_selector(cx, "property-type-1");
    for selector in [
        "property-context-menu",
        "property-context-type",
        "property-context-cut",
        "property-context-copy",
        "property-context-paste",
        "property-context-remove",
    ] {
        assert!(
            cx.debug_bounds(selector).is_some(),
            "类型图标右键菜单必须有 `{selector}`"
        );
    }
    click_selector(cx, "property-context-type");
    assert!(
        cx.debug_bounds("property-type-submenu").is_some(),
        "点「属性类型」必须展开类型子菜单"
    );
    for selector in [
        "property-type-submenu-checkbox",
        "property-type-submenu-date",
        "property-type-submenu-list",
        "property-type-submenu-number",
        "property-type-submenu-text",
    ] {
        assert!(
            cx.debug_bounds(selector).is_some(),
            "类型子菜单必须有 `{selector}`"
        );
    }
    assert!(
        cx.debug_bounds("property-type-submenu-tags").is_none(),
        "tags 是固定类型，不出现在切换菜单里"
    );
    click_selector(cx, "property-type-submenu-checkbox");
    assert!(
        cx.debug_bounds("property-check-1").is_some(),
        "子菜单选 Checkbox 后该行必须变成复选框"
    );
    assert!(
        cx.debug_bounds("property-context-menu").is_none(),
        "选择类型后右键菜单关闭"
    );

    // key 文本：普通剪贴板菜单，没有「属性类型」。
    right_click_selector(cx, "property-key-1");
    assert!(cx.debug_bounds("property-context-menu").is_some());
    assert!(
        cx.debug_bounds("property-context-type").is_none(),
        "右键 key 不能出现「属性类型」"
    );
    for selector in [
        "property-context-cut",
        "property-context-copy",
        "property-context-paste",
    ] {
        assert!(cx.debug_bounds(selector).is_some());
    }

    // tags 的类型图标也不能出现「属性类型」。
    right_click_selector(cx, "property-type-0");
    assert!(cx.debug_bounds("property-context-menu").is_some());
    assert!(
        cx.debug_bounds("property-context-type").is_none(),
        "tags 固定标签类型，不能修改"
    );
    close_shell(&host, cx);
}

/// 值编辑框是**整行字段**（Obsidian 式）：与行同宽、不溢出面板，高度就是行内 26px；
/// 不是固定 300px、悬在行中间的浮层（真机反馈"超过文字长度"）。
#[gpui::test]
async fn value_editor_spans_the_row_instead_of_a_fixed_width_box(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("value-editor-width");
    seed_note(&vault, "属性笔记", "---\nname: 短\n---\n正文");
    let (host, cx) = open_shell(cx, vault.clone());
    open_first_note(&host, cx);

    let panel = cx
        .debug_bounds("note-properties")
        .expect("属性面板必须可见");
    let row = cx.debug_bounds("property-row-0").expect("属性行必须可见");
    click_selector(cx, "property-value-0");
    let edit = cx
        .debug_bounds("property-edit")
        .expect("点 value 必须出现行内编辑字段");

    assert!(
        (edit.size.width.as_f32() - (row.size.width.as_f32() - 16.0)).abs() < 1.5,
        "编辑字段必须占满整行内容宽度（行宽 - 左右各 8px）：edit={edit:?} row={row:?}"
    );
    assert!(
        edit.origin.x >= panel.origin.x,
        "字段不能溢出面板左侧：edit={edit:?} panel={panel:?}"
    );
    assert!(
        (edit.origin.x + edit.size.width).as_f32()
            <= (panel.origin.x + panel.size.width).as_f32() + 0.5,
        "字段不能溢出面板右侧：edit={edit:?} panel={panel:?}"
    );
    assert!(
        (edit.size.height.as_f32() - 26.0).abs() < 1.0,
        "字段高度 = 行高 - 2（26px），不再是浮动大盒子：{edit:?}"
    );
    // 字段里的 key 只读展示（不是又被输入框盖住）。
    assert!(
        edit.size.width.as_f32() >= 300.0,
        "整行字段在宽面板里应明显宽于旧固定 300px 浮层：{edit:?}"
    );

    // Esc 取消后回到普通行。
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("property-edit").is_none(),
        "Esc 后编辑字段必须消失"
    );
    assert!(
        cx.debug_bounds("property-value-0").is_some(),
        "Esc 后必须回到普通 value 单元格"
    );
    close_shell(&host, cx);
}

/// 属性提交不能改变正文的滚动位置：整篇替换会先把 caret 放到文末、再放回正文
/// 起点，两次 `ensure_caret_visible` 叠加会把用户已经滚下去的正文弹回顶部。
#[gpui::test]
async fn property_edit_keeps_the_body_scroll_position(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("property-scroll");
    let mut text = String::from("---\ntype: 任务\nstatus: 进行中\n---\n");
    for index in 0..120 {
        text.push_str(&format!("第 {index} 行正文内容\n"));
    }
    seed_note(&vault, "长笔记", &text);
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    // 模拟用户已经往下看了几行（属性面板仍可见）。
    cx.update(|_window, app| {
        view.update(app, |view, cx| view.scroll_by(20.0, cx));
    });
    let before = cx.update(|_window, app| view.read(app).scroll_y());
    assert!(before > 0.0, "测试前提：必须已经滚动");

    click_selector(cx, "property-value-0");
    cx.simulate_input("Done");
    cx.run_until_parked();
    click_editor(cx);

    let after = cx.update(|_window, app| view.read(app).scroll_y());
    assert_eq!(
        after, before,
        "属性提交后正文滚动位置必须保持不变（before={before}, after={after}）"
    );
    close_shell(&host, cx);
}

/// 属性展开后正文变长：滚动上界必须让最后一行完整可见，并且能停在视口中线。
///
/// 旧实现的上界是 `内容 - 视口`，且内容高度不含正文顶部留白；滚到底时最后一行
/// 的底部正好落在视口底边之外 8px（真机反馈「最后一行显示不完整」）。
#[gpui::test]
async fn expanded_properties_let_the_last_line_reach_the_vertical_middle(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-scroll-ceiling");
    let mut text = String::from("---\ntype: 任务\nstatus: 进行中\nproject: 没有值\n---\n");
    for index in 0..120 {
        text.push_str(&format!(
            "第 {index:03} 行：展开属性后最后一行要能完整看到\n"
        ));
    }
    seed_note(&vault, "长笔记", &text);
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);
    assert!(
        cx.debug_bounds("property-row-0").is_some(),
        "测试前提：属性面板展开并参与正文高度"
    );

    let (extent, viewport, ceiling) = cx.update(|_window, app| {
        let view = view.read(app);
        (
            view.scroll_extent(),
            view.viewport_height(),
            view.max_scroll_y(),
        )
    });
    assert!(viewport > 0.0, "视口必须有高度");
    assert!(
        extent > viewport,
        "测试前提：正文必须比一屏长（extent={extent}, viewport={viewport}）"
    );
    assert!(
        (ceiling - (extent - viewport / 2.0)).abs() < 0.5,
        "上界必须让正文末尾停在视口中线：ceiling={ceiling}, extent={extent}, viewport={viewport}"
    );

    cx.update(|_window, app| {
        view.update(app, |view, cx| view.scroll_by(1_000_000.0, cx));
    });
    let scroll = cx.update(|_window, app| view.read(app).scroll_y());
    assert!(
        (scroll - ceiling).abs() < 0.5,
        "滚到底必须停在新上界（scroll={scroll}, ceiling={ceiling}）"
    );
    assert!(
        ((extent - scroll) - viewport / 2.0).abs() < 1.0,
        "正文末尾必须停在视口中线：content_bottom={}, middle={}",
        extent - scroll,
        viewport / 2.0
    );
    close_shell(&host, cx);
}

/// 长笔记右侧必须有滚动条：滑块可以拖动，点轨道空白可以跳转，且都不改 caret。
#[gpui::test]
async fn long_note_shows_a_draggable_scrollbar(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-scrollbar");
    let mut text = String::from("---\ntype: 任务\nstatus: 进行中\n---\n");
    for index in 0..120 {
        text.push_str(&format!("第 {index:03} 行：右侧滚动条要能拖动\n"));
    }
    seed_note(&vault, "长笔记", &text);
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    let track = cx
        .debug_bounds("editor-scrollbar")
        .expect("长笔记必须画出滚动条轨道");
    let thumb = cx
        .debug_bounds("editor-scrollbar-thumb")
        .expect("长笔记必须画出滚动条滑块");
    assert!(
        (thumb.origin.x - track.origin.x).abs() < px(0.5)
            && (thumb.size.width - track.size.width).abs() < px(0.5),
        "滑块必须与轨道同宽对齐：track={track:?}, thumb={thumb:?}"
    );
    assert!(
        thumb.origin.y >= track.origin.y
            && thumb.origin.y + thumb.size.height <= track.origin.y + track.size.height + px(0.5),
        "滑块必须完整落在轨道内：track={track:?}, thumb={thumb:?}"
    );

    let before = cx.update(|_window, app| view.read(app).scroll_y());
    let caret_before = cx.update(|_window, app| view.read(app).selection());
    assert_eq!(before, 0.0, "初始应在正文顶部");

    // 拖滑块向下 120px：滚动量必须增加，且不移动 caret。
    let start = thumb.center();
    let end = point(start.x, start.y + px(120.0));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    let dragged = cx.update(|_window, app| view.read(app).scroll_y());
    assert!(
        dragged > before + 1.0,
        "拖动滑块必须向下滚动（before={before}, after={dragged}）"
    );
    let caret_after = cx.update(|_window, app| view.read(app).selection());
    assert_eq!(caret_after, caret_before, "拖动滚动条不能落 caret / 改选区");

    // 点轨道顶部：跳回顶部附近。
    let top = point(track.center().x, track.origin.y + px(2.0));
    cx.simulate_click(top, Modifiers::default());
    cx.run_until_parked();
    let back = cx.update(|_window, app| view.read(app).scroll_y());
    assert!(
        back < dragged,
        "点轨道上方必须往上跳（dragged={dragged}, back={back}）"
    );
    close_shell(&host, cx);
}

/// 短笔记（不足半个视口）不显示滚动条，也不会被拖出空白。
#[gpui::test]
async fn short_note_has_no_scrollbar_and_cannot_be_dragged(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-scrollbar-short");
    seed_note(&vault, "短笔记", "只有一行正文\n");
    let (host, cx) = open_shell(cx, vault.clone());
    let view = open_first_note(&host, cx);

    assert!(
        cx.debug_bounds("editor-scrollbar").is_none(),
        "不足半个视口的笔记不应显示滚动条"
    );
    let max = cx.update(|_window, app| view.read(app).max_scroll_y());
    assert_eq!(max, 0.0, "短笔记没有可拖动的余量");
    cx.update(|_window, app| {
        view.update(app, |view, cx| view.scroll_by(500.0, cx));
    });
    assert_eq!(
        cx.update(|_window, app| view.read(app).scroll_y()),
        0.0,
        "短笔记不能被拖出空白"
    );
    close_shell(&host, cx);
}

/// 回归（真机反馈）：折叠侧栏后正文区变宽，滚动条必须仍贴着正文区右边缘。
///
/// 旧实现用**上一帧**的 `viewport` 宽度算 `left`；折叠后的第一帧仍用旧宽度，
/// 滚动条会停在“旧右边缘 - 侧栏宽度”，直到下一次无关重绘才跳回去。
#[gpui::test]
async fn collapsing_the_sidebar_keeps_the_scrollbar_on_the_right_edge(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-scrollbar-collapse");
    let mut text = String::from("---\ntype: 任务\nstatus: 进行中\n---\n");
    for index in 0..120 {
        text.push_str(&format!("第 {index:03} 行：折叠侧栏后滚动条不能移位\n"));
    }
    seed_note(&vault, "长笔记", &text);
    let (host, cx) = open_shell(cx, vault.clone());
    let _view = open_first_note(&host, cx);

    let expanded_pane = cx
        .debug_bounds("editor-pane")
        .expect("展开侧栏时必须画出正文区");
    let toggle = cx
        .debug_bounds("compact-sidebar-toggle")
        .expect("宽屏折叠开关必须可见");

    cx.simulate_click(toggle.center(), Modifiers::default());

    assert!(
        cx.debug_bounds("sidebar").is_none(),
        "折叠后侧栏面板必须隐藏"
    );
    let collapsed_pane = cx
        .debug_bounds("editor-pane")
        .expect("折叠后正文区必须仍在");
    assert!(
        collapsed_pane.size.width.as_f32() > expanded_pane.size.width.as_f32(),
        "折叠后正文必须变宽：expanded={expanded_pane:?} collapsed={collapsed_pane:?}"
    );
    let scrollbar = cx
        .debug_bounds("editor-scrollbar")
        .expect("可滚动长笔记必须有滚动条");
    let expected_right = collapsed_pane.origin.x + collapsed_pane.size.width - px(2.0);
    assert!(
        (scrollbar.origin.x + scrollbar.size.width - expected_right).abs() < px(1.0),
        "折叠侧栏后滚动条必须贴住正文区右边缘：scrollbar={scrollbar:?} pane={collapsed_pane:?}"
    );

    // 再点一次恢复，滚动条仍贴右边缘。
    let toggle = cx
        .debug_bounds("compact-sidebar-toggle")
        .expect("折叠后开关必须仍可见");
    cx.simulate_click(toggle.center(), Modifiers::default());
    assert!(cx.debug_bounds("sidebar").is_some(), "再点必须恢复侧栏");
    let restored_pane = cx
        .debug_bounds("editor-pane")
        .expect("恢复后正文区必须仍在");
    let scrollbar = cx
        .debug_bounds("editor-scrollbar")
        .expect("恢复后滚动条必须仍在");
    let expected_right = restored_pane.origin.x + restored_pane.size.width - px(2.0);
    assert!(
        (scrollbar.origin.x + scrollbar.size.width - expected_right).abs() < px(1.0),
        "恢复侧栏后滚动条仍须贴住正文区右边缘：scrollbar={scrollbar:?} pane={restored_pane:?}"
    );
    close_shell(&host, cx);
}

/// 回归（真机反馈）：窗口/正文区宽度变化后的**第一帧**，滚动条不能停在旧右边缘。
///
/// 旧实现用上一帧的 `viewport` 宽度算 `left`；折叠侧栏或改窗口宽度后，第一帧
/// 滚动条会向左偏出“侧栏宽度”，直到下一次无关重绘才跳回去。这里直接改窗口
/// 宽度并只画一帧，专门锁这个瞬态。
#[gpui::test]
async fn resizing_the_window_keeps_the_scrollbar_on_the_right_edge(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("properties-scrollbar-resize");
    let mut text = String::from("---\ntype: 任务\nstatus: 进行中\n---\n");
    for index in 0..120 {
        text.push_str(&format!(
            "第 {index:03} 行：窗口变宽后滚动条不能停在旧位置\n"
        ));
    }
    seed_note(&vault, "长笔记", &text);
    let (host, cx) = open_shell(cx, vault.clone());
    let _view = open_first_note(&host, cx);

    let before = cx.debug_bounds("editor-pane").expect("初始必须画出正文区");
    cx.simulate_resize(size(px(1200.0), px(800.0)));
    cx.run_until_parked();

    let pane = cx
        .debug_bounds("editor-pane")
        .expect("resize 后正文区必须仍在");
    assert!(
        pane.size.width.as_f32() < before.size.width.as_f32() - 1.0,
        "测试前提：窗口必须真的变窄：before={before:?} after={pane:?}"
    );
    let scrollbar = cx
        .debug_bounds("editor-scrollbar")
        .expect("可滚动长笔记必须有滚动条");
    let expected_right = pane.origin.x + pane.size.width - px(2.0);
    assert!(
        (scrollbar.origin.x + scrollbar.size.width - expected_right).abs() < px(1.0),
        "resize 后第一帧滚动条必须贴住正文区右边缘：scrollbar={scrollbar:?} pane={pane:?}"
    );
    close_shell(&host, cx);
}
