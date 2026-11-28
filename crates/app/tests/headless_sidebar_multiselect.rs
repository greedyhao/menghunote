//! 侧栏多选（Shift 范围 / Alt·Ctrl 切换）的 headless 集成测试（真实 `AppShell` + 临时 vault）。
//!
//! 对齐 Obsidian / 资源管理器的行为：
//!
//! 1. **普通点击** = 单选并打开（既有行为不变）；点空白 = 放弃多选（单选 lead 不动）。
//! 2. **Shift+点击** = 锚点到点击行的**可见区间**多选，**不打开**笔记；连续 Shift+点击
//!    复用同一个锚点（不是上次落点）；折叠目录后区间只覆盖可见行。
//! 3. **Alt / Ctrl / Cmd+点击** = 单个切换多选，**不打开**笔记；唯一选中项再点一次
//!    仍然保持单选（不出现"零选中"）。Obsidian 用 Alt+点击，资源管理器用 Ctrl+点击，
//!    本应用两种都接受。
//! 4. 多选里的"已打开笔记"继续画蓝底（`-selected`），其它选中行画浅底（`-multi`）。
//!
//! 边界（AGENTS.md §6）：`run_until_parked()` 是唯一收敛点，不 sleep；临时目录建在
//! `CARGO_TARGET_TMPDIR` 下。像素/DPI 观感仍需 Windows 真机验，这里只断言状态、
//! 命中与调试标记。

use std::path::Path;

use gpui::{
    div, AppContext as _, Entity, InteractiveElement as _, Modifiers, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext,
};
use menghunote_app::shell::AppShell;
use menghunote_storage::{append_updates, load_body_doc, StructureWriter, UpdateRecord, Vault};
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
        "headless-sidebar-multiselect-{prefix}-{}",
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

/// 正文 A 事务：把 `text` 写进已存在的 body doc。
fn write_body(vault: &Vault, body_doc_id: &str, text: &str) {
    let (doc, head) = load_body_doc(vault, body_doc_id, 1, None).expect("加载正文失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 VV 失败");
    let update = doc.pending_update(&base).expect("导出增量失败");
    append_updates(
        vault,
        body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-sidebar-multiselect", update)],
    )
    .expect("A 事务写入正文失败");
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-sidebar".to_owned(), cx));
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

/// 一次性种下根级笔记（标题决定 NameAsc 顺序）并写一篇正文。
fn seed_root_notes(vault: &Vault, titles: &[&str]) -> Vec<(String, String)> {
    let mut writer = StructureWriter::open(vault, 1).expect("打开结构写入口失败");
    let mut seeds = Vec::new();
    for title in titles {
        let seed = writer.doc().create_note(title, 1).expect("新建笔记失败");
        seeds.push((seed.node_id, seed.body_doc_id));
    }
    writer.commit("seed-notes").expect("结构提交失败");
    for (title, (_, body_doc_id)) in titles.iter().zip(seeds.iter()) {
        write_body(vault, body_doc_id, title);
    }
    seeds
}

fn bounds_of(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Bounds<gpui::Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("必须画出 selector={selector}"))
}

fn leaked(selector: String) -> &'static str {
    Box::leak(selector.into_boxed_str())
}

fn row_selector(index: usize) -> &'static str {
    leaked(format!("tree-row-{index}"))
}

fn multi_selector(index: usize) -> &'static str {
    leaked(format!("tree-row-{index}-multi"))
}

/// 某行（按标题定位）的屏幕矩形：拆成两步，避免同时可变借用 `cx`。
fn row_bounds(
    host: &Entity<ShellHost>,
    cx: &mut VisualTestContext,
    title: &str,
) -> gpui::Bounds<gpui::Pixels> {
    let index = row_index_of(host, cx, title);
    bounds_of(cx, row_selector(index))
}

/// 结构树里的先序下标（未折叠时等于渲染行下标）。
fn row_index_of(host: &Entity<ShellHost>, cx: &mut VisualTestContext, title: &str) -> usize {
    cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .tree_snapshot()
            .iter()
            .position(|entry| entry.title == title)
            .unwrap_or_else(|| panic!("结构树里没有「{title}」"))
    })
}

fn node_id_of(host: &Entity<ShellHost>, cx: &mut VisualTestContext, title: &str) -> String {
    let index = row_index_of(host, cx, title);
    cx.update(|_window, app| {
        host.read(app).shell.read(app).tree_snapshot()[index]
            .node_id
            .clone()
    })
}

fn click_row(
    host: &Entity<ShellHost>,
    cx: &mut VisualTestContext,
    title: &str,
    modifiers: Modifiers,
) {
    let selector = row_selector(row_index_of(host, cx, title));
    let bounds = bounds_of(cx, selector);
    cx.simulate_click(bounds.center(), modifiers);
    cx.run_until_parked();
}

fn click_plain(host: &Entity<ShellHost>, cx: &mut VisualTestContext, title: &str) {
    click_row(host, cx, title, Modifiers::default());
}

fn click_shift(host: &Entity<ShellHost>, cx: &mut VisualTestContext, title: &str) {
    click_row(host, cx, title, Modifiers::shift());
}

fn click_ctrl(host: &Entity<ShellHost>, cx: &mut VisualTestContext, title: &str) {
    click_row(host, cx, title, Modifiers::control());
}

/// Obsidian 的切换键是 Alt+点击（与 Ctrl 等价）。
fn click_alt(host: &Entity<ShellHost>, cx: &mut VisualTestContext, title: &str) {
    click_row(
        host,
        cx,
        title,
        Modifiers {
            alt: true,
            ..Default::default()
        },
    );
}

fn active_title(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_window, app| host.read(app).shell.read(app).active_note_title())
}

fn selected_id(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .selected_node()
            .map(str::to_owned)
    })
}

fn multi_ids(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .multi_selected_node_ids()
            .to_vec()
    })
}

fn has_bounds(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

// ---------- 1. Shift 范围多选（不打开笔记） ----------

#[gpui::test]
async fn shift_click_selects_visible_range_without_opening(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("range");
    seed_root_notes(&vault, &["笔记A", "笔记B", "笔记C", "笔记D"]);
    let (host, cx) = open_shell(cx, vault.clone());

    // 先普通点击 A：打开它（单选）。
    click_plain(&host, cx, "笔记A");
    assert_eq!(active_title(&host, cx).as_deref(), Some("笔记A"));
    assert!(multi_ids(&host, cx).is_empty(), "普通点击之后不应残留多选");

    // Shift 点 C：A→C 的可见区间（A/B/C）全部选中，**不打开** C。
    click_shift(&host, cx, "笔记C");
    let a = node_id_of(&host, cx, "笔记A");
    let b = node_id_of(&host, cx, "笔记B");
    let c = node_id_of(&host, cx, "笔记C");
    let d = node_id_of(&host, cx, "笔记D");
    let ids = multi_ids(&host, cx);
    assert_eq!(
        ids,
        vec![a.clone(), b.clone(), c.clone()],
        "Shift 必须选中锚点到点击行的整个可见区间"
    );
    assert!(!ids.contains(&d), "D 不在区间里，不能进多选集合");
    assert_eq!(
        active_title(&host, cx).as_deref(),
        Some("笔记A"),
        "Shift 范围选择不能顺手打开被点中的笔记"
    );
    assert_eq!(
        selected_id(&host, cx).as_deref(),
        Some(c.as_str()),
        "lead 应指向最后点击的行"
    );

    // 视觉：已打开的 A 仍是蓝底（-selected），B/C 是浅色多选（-multi），D 不在区间里。
    let index_a = row_index_of(&host, cx, "笔记A");
    let index_b = row_index_of(&host, cx, "笔记B");
    let index_c = row_index_of(&host, cx, "笔记C");
    let index_d = row_index_of(&host, cx, "笔记D");
    assert!(
        has_bounds(cx, multi_selector(index_b)),
        "B 行应显示多选浅底"
    );
    assert!(
        has_bounds(cx, multi_selector(index_c)),
        "C 行应显示多选浅底"
    );
    assert!(
        !has_bounds(cx, multi_selector(index_d)),
        "D 行不在区间里，不应有多选标记"
    );
    assert!(has_bounds(cx, row_selector(index_a)), "A 行必须仍然渲染");

    close_shell(&host, cx);
}

// ---------- 2. 连续 Shift 复用原锚点 ----------

#[gpui::test]
async fn repeated_shift_click_recomputes_range_from_original_anchor(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("anchor");
    seed_root_notes(&vault, &["笔记A", "笔记B", "笔记C", "笔记D"]);
    let (host, cx) = open_shell(cx, vault.clone());

    click_plain(&host, cx, "笔记A");
    click_shift(&host, cx, "笔记D");
    assert_eq!(multi_ids(&host, cx).len(), 4, "A→D 全部选中");

    // 再 Shift 点 B：应从**原锚点 A** 重算，而不是从上次落点 D 收缩。
    click_shift(&host, cx, "笔记B");
    let a = node_id_of(&host, cx, "笔记A");
    let b = node_id_of(&host, cx, "笔记B");
    assert_eq!(multi_ids(&host, cx), vec![a, b], "连续 Shift 复用原锚点");
    assert_eq!(
        active_title(&host, cx).as_deref(),
        Some("笔记A"),
        "扩展/收缩区间都不打开笔记"
    );

    close_shell(&host, cx);
}

// ---------- 3. 普通点击与点空白都会结束多选 ----------

#[gpui::test]
async fn plain_click_and_blank_click_clear_multi_selection(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("clear");
    seed_root_notes(&vault, &["笔记A", "笔记B", "笔记C"]);
    let (host, cx) = open_shell(cx, vault.clone());

    click_plain(&host, cx, "笔记A");
    click_shift(&host, cx, "笔记C");
    assert_eq!(multi_ids(&host, cx).len(), 3, "前置条件：A/B/C 多选");

    // 点空白：放弃多选，但单选 lead 不动（新建笔记仍落到它下面）。
    let c = node_id_of(&host, cx, "笔记C");
    let blank = bounds_of(cx, "sidebar-tree-blank");
    cx.simulate_click(blank.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(multi_ids(&host, cx).is_empty(), "点空白必须结束多选");
    assert_eq!(selected_id(&host, cx).as_deref(), Some(c.as_str()));
    assert_eq!(active_title(&host, cx).as_deref(), Some("笔记A"));

    // 重新多选后普通点击另一行 = 单选 + 打开，多选结束。
    click_shift(&host, cx, "笔记C");
    click_plain(&host, cx, "笔记B");
    assert!(
        multi_ids(&host, cx).is_empty(),
        "普通点击必须结束多选并回到单选"
    );
    assert_eq!(active_title(&host, cx).as_deref(), Some("笔记B"));

    close_shell(&host, cx);
}

// ---------- 4. Ctrl/Cmd 单个切换 ----------

#[gpui::test]
async fn ctrl_click_toggles_individual_rows_without_opening(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("toggle");
    seed_root_notes(&vault, &["笔记A", "笔记B", "笔记C"]);
    let (host, cx) = open_shell(cx, vault.clone());

    click_plain(&host, cx, "笔记A");
    // Ctrl 点 C：只加 C，不把中间的 B 带进来。
    click_ctrl(&host, cx, "笔记C");
    let a = node_id_of(&host, cx, "笔记A");
    let b = node_id_of(&host, cx, "笔记B");
    let c = node_id_of(&host, cx, "笔记C");
    assert_eq!(multi_ids(&host, cx), vec![a.clone(), c.clone()]);
    assert_eq!(
        active_title(&host, cx).as_deref(),
        Some("笔记A"),
        "Ctrl 切换同样不打开笔记"
    );

    // Ctrl 再点 A：把它移出集合，只剩 C → 回到单选（lead = C）。
    click_ctrl(&host, cx, "笔记A");
    assert!(multi_ids(&host, cx).is_empty(), "只剩一项时应回到单选");
    assert_eq!(selected_id(&host, cx).as_deref(), Some(c.as_str()));

    // Ctrl 点 B：C+B 两项多选（插入顺序与点击顺序一致）。
    click_ctrl(&host, cx, "笔记B");
    assert_eq!(multi_ids(&host, cx), vec![c.clone(), b.clone()]);

    // 单选状态下 Ctrl 点唯一项：保持单选（不出现零选中）。
    click_plain(&host, cx, "笔记C");
    click_ctrl(&host, cx, "笔记C");
    assert!(multi_ids(&host, cx).is_empty());
    assert_eq!(selected_id(&host, cx).as_deref(), Some(c.as_str()));

    // Alt+点击（Obsidian 的切换键）与 Ctrl 等价：加一项、再点一次减一项。
    click_plain(&host, cx, "笔记A");
    click_alt(&host, cx, "笔记C");
    assert_eq!(multi_ids(&host, cx), vec![a.clone(), c.clone()]);
    click_alt(&host, cx, "笔记C");
    assert!(
        multi_ids(&host, cx).is_empty(),
        "Alt 再点一次应把该项移出集合"
    );
    assert_eq!(selected_id(&host, cx).as_deref(), Some(a.as_str()));

    close_shell(&host, cx);
}

// ---------- 5. 范围包含目录行，且 Shift 点目录不折叠 ----------

#[gpui::test]
async fn shift_range_includes_folder_rows_and_does_not_toggle_them(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("folder");
    let mut writer = StructureWriter::open(&vault, 1).expect("打开结构写入口失败");
    let folder = writer
        .doc()
        .create_folder("00_Inbox", 1)
        .expect("新建目录失败");
    let child = writer
        .doc()
        .create_note("子笔记A", 2)
        .expect("新建笔记失败");
    let child2 = writer
        .doc()
        .create_note("子笔记B", 3)
        .expect("新建笔记失败");
    writer
        .doc()
        .move_node(&child.node_id, Some(&folder), 4)
        .expect("移动子笔记失败");
    writer
        .doc()
        .move_node(&child2.node_id, Some(&folder), 5)
        .expect("移动子笔记失败");
    let root = writer.doc().create_note("根笔记", 6).expect("新建笔记失败");
    writer.commit("seed-folder").expect("结构提交失败");
    write_body(&vault, &child.body_doc_id, "子A");
    write_body(&vault, &child2.body_doc_id, "子B");
    write_body(&vault, &root.body_doc_id, "根");
    let (host, cx) = open_shell(cx, vault.clone());

    // 先点开子笔记 A，再 Shift 点目录行：区间 = 目录 + 子 A（可见顺序里目录在上）。
    click_plain(&host, cx, "子笔记A");
    click_shift(&host, cx, "00_Inbox");
    let folder_id = node_id_of(&host, cx, "00_Inbox");
    let child_a = node_id_of(&host, cx, "子笔记A");
    assert_eq!(multi_ids(&host, cx), vec![folder_id, child_a]);

    // Shift 点目录不应折叠它：子笔记行必须还在，且目录仍显示展开标记。
    let index_b = row_index_of(&host, cx, "子笔记B");
    assert!(
        has_bounds(cx, row_selector(index_b)),
        "Shift 点目录不能顺手折叠（子笔记行仍在渲染）"
    );

    close_shell(&host, cx);
}

// ---------- 6. 多选后拖拽整组移动 ----------

fn parent_title_of(
    host: &Entity<ShellHost>,
    cx: &mut VisualTestContext,
    title: &str,
) -> Option<String> {
    cx.update(|_window, app| {
        let shell = host.read(app).shell.read(app);
        let tree = shell.tree_snapshot();
        let entry = tree
            .iter()
            .find(|entry| entry.title == title)
            .unwrap_or_else(|| panic!("结构树里没有「{title}」"));
        entry.parent_id.as_deref().map(|parent_id| {
            tree.iter()
                .find(|entry| entry.node_id == parent_id)
                .map_or_else(
                    || panic!("父节点 {parent_id} 不在树里"),
                    |entry| entry.title.clone(),
                )
        })
    })
}

fn notice_of(host: &Entity<ShellHost>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .notice_text()
            .map(str::to_owned)
    })
}

/// 拖拽手势：按下 `from`，先越过阈值再移到 `to`；放手前可断言 ghost。
fn start_drag(
    cx: &mut VisualTestContext,
    from: gpui::Point<gpui::Pixels>,
    to: gpui::Point<gpui::Pixels>,
) {
    cx.simulate_mouse_down(from, gpui::MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(
        gpui::point(from.x + gpui::px(2.0), from.y + gpui::px(4.0)),
        Some(gpui::MouseButton::Left),
        Modifiers::default(),
    );
    cx.simulate_mouse_move(to, Some(gpui::MouseButton::Left), Modifiers::default());
    cx.run_until_parked();
}

fn finish_drag(cx: &mut VisualTestContext, to: gpui::Point<gpui::Pixels>) {
    cx.simulate_mouse_up(to, gpui::MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
async fn dragging_a_selected_row_moves_the_whole_selection(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("drag-multi");
    let mut writer = StructureWriter::open(&vault, 1).expect("打开结构写入口失败");
    let _folder = writer.doc().create_folder("归档", 1).expect("新建目录失败");
    let mut seeds = Vec::new();
    for (index, title) in ["笔记A", "笔记B", "笔记C", "笔记D"].iter().enumerate() {
        let seed = writer
            .doc()
            .create_note(title, 2 + index as i64)
            .expect("新建笔记失败");
        seeds.push((title.to_owned(), seed));
    }
    writer.commit("seed-drag-multi").expect("结构提交失败");
    for (title, seed) in &seeds {
        write_body(&vault, &seed.body_doc_id, title);
    }
    let (host, cx) = open_shell(cx, vault.clone());

    click_plain(&host, cx, "笔记A");
    click_shift(&host, cx, "笔记C");
    assert_eq!(multi_ids(&host, cx).len(), 3, "前置条件：A/B/C 多选");

    // 从 B 行（在多选里、但不是 lead）拖到目录行：整组应该一起移动。
    let from = row_bounds(&host, cx, "笔记B").center();
    let to = row_bounds(&host, cx, "归档").center();
    start_drag(cx, from, to);
    assert!(
        has_bounds(cx, "sidebar-drag-ghost"),
        "多选拖拽同样必须出现 ghost"
    );
    finish_drag(cx, to);

    for title in ["笔记A", "笔记B", "笔记C"] {
        assert_eq!(
            parent_title_of(&host, cx, title),
            Some("归档".to_owned()),
            "多选里的「{title}」必须一起移动"
        );
    }
    assert_eq!(
        parent_title_of(&host, cx, "笔记D"),
        None,
        "没选中的 D 不能被顺带移动"
    );
    assert_eq!(
        notice_of(&host, cx).as_deref(),
        Some("已移动 3 项"),
        "整组移动要给一次汇总提示"
    );
    // 拖拽不能触发"打开笔记"。
    assert_eq!(active_title(&host, cx).as_deref(), Some("笔记A"));

    close_shell(&host, cx);
}

#[gpui::test]
async fn dragging_an_unselected_row_still_moves_only_it(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("drag-single");
    let mut writer = StructureWriter::open(&vault, 1).expect("打开结构写入口失败");
    let _folder = writer.doc().create_folder("归档", 1).expect("新建目录失败");
    let mut seeds = Vec::new();
    for (index, title) in ["笔记A", "笔记B", "笔记C", "笔记D"].iter().enumerate() {
        let seed = writer
            .doc()
            .create_note(title, 2 + index as i64)
            .expect("新建笔记失败");
        seeds.push(seed);
    }
    writer.commit("seed-drag-single").expect("结构提交失败");
    for (index, seed) in seeds.iter().enumerate() {
        write_body(&vault, &seed.body_doc_id, &format!("正文{index}"));
    }
    let (host, cx) = open_shell(cx, vault.clone());

    click_plain(&host, cx, "笔记A");
    click_shift(&host, cx, "笔记C");
    assert_eq!(multi_ids(&host, cx).len(), 3);

    // 拖没选中的 D：只移动 D，多选随之失效（lead 变成 D）。
    let from = row_bounds(&host, cx, "笔记D").center();
    let to = row_bounds(&host, cx, "归档").center();
    start_drag(cx, from, to);
    finish_drag(cx, to);

    assert_eq!(
        parent_title_of(&host, cx, "笔记D"),
        Some("归档".to_owned()),
        "没选中的行被拖时只移动它自己"
    );
    for title in ["笔记A", "笔记B", "笔记C"] {
        assert_eq!(
            parent_title_of(&host, cx, title),
            None,
            "没被拖的「{title}」不能被顺带移动"
        );
    }
    assert!(
        multi_ids(&host, cx).is_empty(),
        "拖未选中行后旧多选必须失效（不留下悬空高亮）"
    );

    close_shell(&host, cx);
}

#[gpui::test]
async fn dragging_folder_and_child_selection_keeps_child_inside_folder(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("drag-nested");
    let mut writer = StructureWriter::open(&vault, 1).expect("打开结构写入口失败");
    let source = writer.doc().create_folder("来源", 1).expect("新建目录失败");
    let _target = writer.doc().create_folder("目标", 2).expect("新建目录失败");
    let child = writer.doc().create_note("子笔记", 3).expect("新建笔记失败");
    writer
        .doc()
        .move_node(&child.node_id, Some(&source), 4)
        .expect("移动子笔记失败");
    let outside = writer
        .doc()
        .create_note("外部笔记", 5)
        .expect("新建笔记失败");
    writer.commit("seed-drag-nested").expect("结构提交失败");
    write_body(&vault, &child.body_doc_id, "子");
    write_body(&vault, &outside.body_doc_id, "外部");
    let (host, cx) = open_shell(cx, vault.clone());

    // 点开子笔记（选中它），Shift 点目录行 → 区间 = 来源 + 子笔记。
    click_plain(&host, cx, "子笔记");
    click_shift(&host, cx, "来源");
    let ids = multi_ids(&host, cx);
    assert_eq!(ids.len(), 2, "前置条件：目录 + 子笔记都在多选里");

    // 拖目录到目标：子树整体跟走，子笔记**不应**被单独再移一次（否则会被拆出来）。
    let from = row_bounds(&host, cx, "来源").center();
    let to = row_bounds(&host, cx, "目标").center();
    start_drag(cx, from, to);
    finish_drag(cx, to);

    assert_eq!(
        parent_title_of(&host, cx, "来源"),
        Some("目标".to_owned()),
        "目录必须移动到目标下"
    );
    assert_eq!(
        parent_title_of(&host, cx, "子笔记"),
        Some("来源".to_owned()),
        "子笔记必须留在目录里（不能被单独移到目标下）"
    );
    assert_eq!(
        notice_of(&host, cx),
        None,
        "去重后只剩父目录 = 走单项移动路径（与普通拖拽同一条，不额外留提示）"
    );

    close_shell(&host, cx);
}

#[gpui::test]
async fn batch_move_rejects_duplicate_titles_in_target(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("drag-duplicate");
    let mut writer = StructureWriter::open(&vault, 1).expect("打开结构写入口失败");
    let left = writer.doc().create_folder("左", 1).expect("新建目录失败");
    let right = writer.doc().create_folder("右", 2).expect("新建目录失败");
    writer.doc().create_folder("目标", 3).expect("新建目录失败");
    let first = writer.doc().create_note("同名", 4).expect("新建笔记失败");
    let second = writer.doc().create_note("同名", 5).expect("新建笔记失败");
    writer
        .doc()
        .move_node(&first.node_id, Some(&left), 6)
        .expect("移动失败");
    writer
        .doc()
        .move_node(&second.node_id, Some(&right), 7)
        .expect("移动失败");
    writer.commit("seed-drag-duplicate").expect("结构提交失败");
    write_body(&vault, &first.body_doc_id, "第一");
    write_body(&vault, &second.body_doc_id, "第二");
    let (host, cx) = open_shell(cx, vault.clone());

    // 两篇同名笔记（分别在「左」「右」下）：Alt 点选两行，不能用 Shift（不相邻）。
    let indices = row_indices_of(&host, cx, "同名");
    assert_eq!(indices.len(), 2, "必须有两篇「同名」");
    let first_bounds = bounds_of(cx, row_selector(indices[0]));
    cx.simulate_click(first_bounds.center(), Modifiers::default());
    cx.run_until_parked();
    let second_bounds = bounds_of(cx, row_selector(indices[1]));
    cx.simulate_click(
        second_bounds.center(),
        Modifiers {
            alt: true,
            ..Default::default()
        },
    );
    cx.run_until_parked();
    assert_eq!(multi_ids(&host, cx).len(), 2, "两篇同名笔记都要进多选");

    // 记录两篇当前的父级，拖拽后必须原样（整批拒绝 = 不写库）。
    let before: Vec<(String, Option<String>)> = cx.update(|_window, app| {
        let shell = host.read(app).shell.read(app);
        shell
            .tree_snapshot()
            .iter()
            .filter(|entry| entry.title == "同名")
            .map(|entry| (entry.node_id.clone(), entry.parent_id.clone()))
            .collect()
    });

    let from = bounds_of(cx, row_selector(indices[0])).center();
    let to = row_bounds(&host, cx, "目标").center();
    start_drag(cx, from, to);
    finish_drag(cx, to);

    let notice = notice_of(&host, cx).expect("重名拒绝必须给提示");
    assert!(notice.contains("同名"), "提示要说清是哪两篇撞名：{notice}");
    let after: Vec<(String, Option<String>)> = cx.update(|_window, app| {
        let shell = host.read(app).shell.read(app);
        shell
            .tree_snapshot()
            .iter()
            .filter(|entry| entry.title == "同名")
            .map(|entry| (entry.node_id.clone(), entry.parent_id.clone()))
            .collect()
    });
    assert_eq!(before, after, "整批拒绝后两篇都不能移动");

    close_shell(&host, cx);
}

/// 某标题的全部行下标（重名测试用）。
fn row_indices_of(host: &Entity<ShellHost>, cx: &mut VisualTestContext, title: &str) -> Vec<usize> {
    cx.update(|_window, app| {
        host.read(app)
            .shell
            .read(app)
            .tree_snapshot()
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.title == title)
            .map(|(index, _)| index)
            .collect()
    })
}

// ---------- 7. 右键把多选收起到该行 ----------

#[gpui::test]
async fn right_click_collapses_multi_selection_to_the_context_row(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("right-click");
    seed_root_notes(&vault, &["笔记A", "笔记B", "笔记C"]);
    let (host, cx) = open_shell(cx, vault.clone());

    click_plain(&host, cx, "笔记A");
    click_shift(&host, cx, "笔记C");
    assert_eq!(multi_ids(&host, cx).len(), 3);

    // 右键 B：菜单只作用于这一行，多选必须收起、选中态指到 B。
    let bounds = row_bounds(&host, cx, "笔记B");
    cx.simulate_mouse_down(
        bounds.center(),
        gpui::MouseButton::Right,
        Modifiers::default(),
    );
    cx.run_until_parked();

    let b = node_id_of(&host, cx, "笔记B");
    assert!(
        multi_ids(&host, cx).is_empty(),
        "右键后不应继续亮着多选（v1 菜单没有批量动作）"
    );
    assert_eq!(selected_id(&host, cx).as_deref(), Some(b.as_str()));
    assert!(has_bounds(cx, "context-menu"), "右键必须照常打开菜单");
    assert_eq!(
        active_title(&host, cx).as_deref(),
        Some("笔记A"),
        "右键不得切换活动笔记"
    );

    close_shell(&host, cx);
}
