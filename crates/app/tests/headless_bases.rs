//! Bases M3e：`.base` 文档打开 / 表格视图 / 源码切换 / 视图写回（headless，真实 `AppShell`）。
//!
//! 覆盖 ADR 0027 §6.3-D 的用户可见行为：
//! 1. `.base` 默认进 Table 视图（列 / 行 / 汇总），普通笔记不建 BaseView；
//! 2. 表头点击循环排序（ASC → DESC → 无）→ 写回 `.base` 正文（只改目标字段区间）；
//! 3. 筛选 chips 增删 → 写回 `filters`；
//! 4. 「编辑源码」切到普通编辑器，再切回表格；
//! 5. 解析失败 → 错误条 + 源码视图（不丢内容）；
//! 6. kanban 暂不实现 → 空态（保留配置、不崩）；
//! 7. 行点击打开目标笔记；
//! 8. 正文快照校验：外部修改时重载而不是覆盖；自己的连续写回不误判；
//! 9. 中文 / emoji 标题不 panic；map 视图空态；视图 tabs 切换。
//!
//! 纪律（AGENTS.md §6）：临时目录用 `CARGO_TARGET_TMPDIR`；收敛点只用
//! `run_until_parked()`（不 sleep、不依赖系统时间/窗口焦点）。

use std::path::Path;

use gpui::{
    div, px, AppContext as _, Entity, InteractiveElement as _, Modifiers, ParentElement as _,
    Render, Styled as _, TestAppContext, VisualTestContext,
};
use menghunote_app::bases::view::{BasePanel, BaseSnapshot, FilterOperator, KanbanDrag};
use menghunote_app::bases::BaseMode;
use menghunote_app::shell::AppShell;
use menghunote_bases_query::{parse_base_config, FilterNode};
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
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("headless-bases-{prefix}-{}", std::process::id()));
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

/// 正文 A 事务：把 `text` 写进已存在的 body doc（与 `headless_note_title` 同一条路径）。
fn write_body(vault: &Vault, body_doc_id: &str, text: &str) -> u64 {
    let (doc, head) = load_body_doc(vault, body_doc_id, 1, None).expect("加载正文失败");
    doc.insert_scalars(0, text).expect("写入正文失败");
    let base = head.version_vector().expect("解码 VV 失败");
    let update = doc.pending_update(&base).expect("导出增量失败");
    let head = append_updates(
        vault,
        body_doc_id,
        head.head_seq,
        &[UpdateRecord::new("headless-bases", update)],
    )
    .expect("A 事务写入正文失败");
    head.head_seq
}

/// 建一篇笔记（标题 + 正文），返回 `(node_id, body_doc_id)`。
fn seed_note(vault: &Vault, title: &str, text: &str) -> (String, String) {
    let mut writer = StructureWriter::open(vault, 1).expect("打开结构写入口失败");
    let seed = writer
        .doc()
        .create_note(title, 1)
        .expect("结构 CRDT 新建笔记失败");
    writer.commit("headless-bases-seed").expect("结构提交失败");
    let seq = write_body(vault, &seed.body_doc_id, text);
    menghunote_storage::materialize_body(vault, &seed.note_id, &seed.body_doc_id, seq, 1)
        .expect("物化正文/属性失败");
    (seed.node_id, seed.body_doc_id)
}

fn open_shell(
    cx: &mut TestAppContext,
    vault: Vault,
) -> (Entity<ShellHost>, &mut VisualTestContext) {
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "headless-bases".to_owned(), cx));
        ShellHost { shell }
    });
    cx.run_until_parked();
    (host, cx)
}

fn shell_of(cx: &mut VisualTestContext, host: &Entity<ShellHost>) -> Entity<AppShell> {
    cx.update(|_window, app| host.read(app).shell.clone())
}

fn click_selector(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` 必须可见"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn open_note(cx: &mut VisualTestContext, shell: &Entity<AppShell>, title: &str) {
    let index = cx.update(|_window, app| {
        let titles = shell.read(app).sidebar_titles();
        titles
            .iter()
            .position(|candidate| *candidate == title)
            .unwrap_or_else(|| panic!("侧栏必须有「{title}」：{titles:?}"))
    });
    cx.update(|_window, app| {
        shell.update(app, |shell, cx| shell.open_note_by_index(index, cx));
    });
    cx.run_until_parked();
}

fn base_snapshot(cx: &mut VisualTestContext, shell: &Entity<AppShell>) -> BaseSnapshot {
    cx.update(|_window, app| {
        shell
            .read(app)
            .active_base_view()
            .expect("`.base` 文档必须有 BaseView")
            .read(app)
            .snapshot()
    })
}

fn editor_text(cx: &mut VisualTestContext, shell: &Entity<AppShell>) -> String {
    cx.update(|_window, app| {
        shell
            .read(app)
            .active_editor_view()
            .expect("必须有编辑器视图")
            .read(app)
            .source_text()
    })
}

fn click_base_header(cx: &mut VisualTestContext, shell: &Entity<AppShell>, property: &str) {
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.click_header(property, cx));
    });
    cx.run_until_parked();
}

fn click_base_view_add(cx: &mut VisualTestContext, shell: &Entity<AppShell>) {
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.add_view(cx));
    });
    cx.run_until_parked();
}

fn cycle_base_view_type(cx: &mut VisualTestContext, shell: &Entity<AppShell>) {
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.cycle_view_type(cx));
    });
    cx.run_until_parked();
}

/// 新看板空态：点「选择属性」→ 选 `note.status`（headless 夹具唯一笔记属性）。
fn choose_kanban_status(cx: &mut VisualTestContext) {
    click_selector(cx, "base-kanban-add-group");
    click_selector(cx, "base-kanban-group-option-0");
}

fn click_base_add_kanban_view(cx: &mut VisualTestContext, shell: &Entity<AppShell>) {
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.add_kanban_view(cx));
    });
    cx.run_until_parked();
}

fn click_base_view_duplicate(cx: &mut VisualTestContext, shell: &Entity<AppShell>) {
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.duplicate_view(cx));
    });
    cx.run_until_parked();
}

fn click_base_view_delete(cx: &mut VisualTestContext, shell: &Entity<AppShell>) {
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.delete_view(cx));
    });
    cx.run_until_parked();
}

fn click_base_source_toggle(cx: &mut VisualTestContext, shell: &Entity<AppShell>) {
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.click_source_toggle(cx));
    });
    cx.run_until_parked();
}

fn click_base_row(cx: &mut VisualTestContext, shell: &Entity<AppShell>, index: usize) {
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.click_row(index, cx));
    });
    cx.run_until_parked();
}

fn click_base_tab(cx: &mut VisualTestContext, shell: &Entity<AppShell>, index: usize) {
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.click_view_tab(index, cx));
    });
    cx.run_until_parked();
}

const TABLE_YAML: &str = "views:\n  - type: table\n    name: Books\n    order:\n      - file.name\n    summaries:\n      file.name: Count\n";

/// 带嵌套筛选组的 `.base`（根 and + or 子组）。
const NESTED_FILTERS_YAML: &str = "\
views:
  - type: table
    name: Nested
    filters:
      and:
        - 'file.name != \"Beta\"'
        - or:
            - 'file.name == \"Alpha\"'
    order:
      - file.name
";

/// 两篇普通笔记 + 一篇 `.base`（按标题打开）。
fn seed_books(vault: &Vault) -> (String, String) {
    let (alpha, _) = seed_note(vault, "Alpha", "Alpha 正文");
    let (beta, _) = seed_note(vault, "Beta", "Beta 正文");
    let _base = seed_note(vault, "Books.base", TABLE_YAML);
    (alpha, beta)
}

#[gpui::test]
fn base_document_opens_in_table_mode(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("table");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.mode, BaseMode::Table);
    assert_eq!(snapshot.columns, vec!["name"]);
    assert_eq!(snapshot.rows.len(), 2, "两篇普通笔记（.base 不进行源）");
    assert_eq!(
        snapshot.summaries,
        vec![("file.name".to_owned(), "2".to_owned())]
    );
    assert!(snapshot.error.is_none());
}

#[gpui::test]
fn header_click_cycles_sort_and_writes_back(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("sort");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    click_base_header(cx, &shell, "file.name");
    let source = editor_text(cx, &shell);
    let parsed = parse_base_config(&source).expect("写回后必须仍是合法 YAML");
    assert_eq!(parsed.config.views[0].sort.len(), 1);
    assert_eq!(parsed.config.views[0].sort[0].property, "file.name");
    assert_eq!(
        parsed.config.views[0].sort[0].direction,
        menghunote_bases_query::SortDirection::Asc
    );

    click_base_header(cx, &shell, "file.name");
    let source = editor_text(cx, &shell);
    let parsed = parse_base_config(&source).expect("写回后必须仍是合法 YAML");
    assert_eq!(
        parsed.config.views[0].sort[0].direction,
        menghunote_bases_query::SortDirection::Desc
    );

    click_base_header(cx, &shell, "file.name");
    let source = editor_text(cx, &shell);
    let parsed = parse_base_config(&source).expect("写回后必须仍是合法 YAML");
    assert!(parsed.config.views[0].sort.is_empty(), "第三次点击移除排序");
}

#[gpui::test]
fn filter_chips_add_and_remove_write_back(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("filter");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.add_filter("file.name == \"Alpha\"".to_owned(), cx);
        });
    });
    cx.run_until_parked();
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.filter_chips, vec!["file.name == \"Alpha\""]);
    assert_eq!(snapshot.rows.len(), 1, "筛选后只剩 Alpha");

    let source = editor_text(cx, &shell);
    let parsed = parse_base_config(&source).expect("写回后必须仍是合法 YAML");
    assert!(parsed.config.views[0].filters.is_some());

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.remove_filter(0, cx));
    });
    cx.run_until_parked();
    let snapshot = base_snapshot(cx, &shell);
    assert!(snapshot.filter_chips.is_empty());
    assert_eq!(snapshot.rows.len(), 2);
}

#[gpui::test]
fn filter_builder_condition_writes_back(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("filter-builder");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.add_filter_condition(cx);
            view.set_filter_property(0, "file.name".to_owned(), cx);
            view.set_filter_operator(0, FilterOperator::Is, cx);
            view.set_filter_value(0, "Alpha".to_owned(), cx);
        });
    });
    cx.run_until_parked();

    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.filter_conditions.len(), 1);
    assert_eq!(snapshot.result_count, 1, "筛选后只剩 Alpha");
    let source = editor_text(cx, &shell);
    let parsed = parse_base_config(&source).expect("写回后必须仍是合法 YAML");
    assert!(parsed.config.views[0].filters.is_some());
    assert!(
        source.contains("file.name == \"Alpha\""),
        "写回必须生成结构化条件表达式：{source}"
    );
}

#[gpui::test]
fn nested_filter_group_panel_writes_back_tree(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("nested-filter");
    seed_books(&vault);
    seed_note(&vault, "Nested.base", NESTED_FILTERS_YAML);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Nested.base");

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.toggle_panel(BasePanel::Filter, cx));
    });
    cx.run_until_parked();

    // 组层级渲染：根 and 的第二个子节点是 or 子组，组内条件用扁平下标定位。
    assert!(cx.debug_bounds("base-filter-group-1").is_some(), "子组容器");
    assert!(cx.debug_bounds("base-filter-group-combinator-1").is_some());
    assert!(cx.debug_bounds("base-filter-group-remove-1").is_some());
    assert!(cx.debug_bounds("base-filter-condition-0").is_some());
    assert!(cx.debug_bounds("base-filter-condition-1").is_some());
    assert!(cx
        .debug_bounds("base-filter-group-add-condition-1")
        .is_some());
    assert!(cx.debug_bounds("base-filters-read-only").is_none());

    // 切组组合器 ANY → NOT：写回树结构，其它字段原样保留。
    click_selector(cx, "base-filter-group-combinator-1");
    let source = editor_text(cx, &shell);
    let parsed = parse_base_config(&source).expect("写回后必须仍是合法 YAML");
    let filters = parsed.config.views[0]
        .filters
        .as_ref()
        .expect("filters 保留");
    match filters {
        FilterNode::And { items, .. } => {
            assert_eq!(items.len(), 2, "根组两个子节点：{filters:?}");
            assert!(
                matches!(&items[1], FilterNode::Not { .. }),
                "组组合器切到 not：{filters:?}"
            );
        }
        other => panic!("期望根 and，实际 {other:?}"),
    }
    assert_eq!(parsed.config.views[0].name.as_deref(), Some("Nested"));
    assert_eq!(parsed.config.views[0].order, vec!["file.name".to_owned()]);
    assert!(
        source.contains("name: Nested"),
        "其它字段必须原样保留：{source}"
    );
    assert!(
        source.contains("order:\n      - file.name"),
        "order 字段必须原样保留：{source}"
    );

    // 组内加条件（默认 file.name == ""）：仍写进 not 子组。
    click_selector(cx, "base-filter-group-add-condition-1");
    assert!(
        cx.debug_bounds("base-filter-property-picker").is_some(),
        "组内新条件必须展开属性弹层"
    );
    click_selector(cx, "base-filter-property-option-file.name");
    let source = editor_text(cx, &shell);
    let parsed = parse_base_config(&source).expect("写回后必须仍是合法 YAML");
    let filters = parsed.config.views[0]
        .filters
        .as_ref()
        .expect("filters 保留");
    match filters {
        FilterNode::And { items, .. } => match &items[1] {
            FilterNode::Not { items, .. } => {
                assert_eq!(items.len(), 2, "组内新增一条条件：{filters:?}");
            }
            other => panic!("期望 not 子组，实际 {other:?}"),
        },
        other => panic!("期望根 and，实际 {other:?}"),
    }
    assert!(
        source.contains("file.name == \"\""),
        "新条件必须写回组内：{source}"
    );
}

#[gpui::test]
fn filter_property_option_click_selects(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("filter-picker");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx);
            view.add_filter_condition(cx);
        });
    });
    cx.run_until_parked();
    // 添加条件时已自动展开属性弹层；真实点击「名称」选项。
    click_selector(cx, "base-filter-property-option-file.name");
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(
        snapshot.filter_conditions[0].property, "file.name",
        "点击属性选项必须选中"
    );
}

#[gpui::test]
fn filter_value_picker_selects_name_and_filters_rows(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("filter-value-picker");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.toggle_panel(BasePanel::Filter, cx);
            view.add_filter_condition(cx);
        });
    });
    cx.run_until_parked();
    // 属性选「名称」→ 值按钮变成值选择器入口（候选来自笔记标题）。
    click_selector(cx, "base-filter-property-option-file.name");
    click_selector(cx, "base-filter-value-0");
    assert!(
        cx.debug_bounds("base-filter-value-picker").is_some(),
        "有候选的属性必须打开值选择器"
    );
    assert!(
        cx.debug_bounds("base-filter-value-option-Alpha").is_some(),
        "值选择器必须列出笔记标题"
    );
    assert!(cx.debug_bounds("base-filter-value-option-Beta").is_some());
    click_selector(cx, "base-filter-value-option-Alpha");

    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.filter_conditions[0].value, "Alpha");
    assert_eq!(snapshot.result_count, 1, "筛选后只剩 Alpha");
    assert_eq!(snapshot.rows[0][0], "Alpha");
    let source = editor_text(cx, &shell);
    assert!(
        source.contains("file.name == \"Alpha\""),
        "写回必须生成结构化条件：{source}"
    );
}

#[gpui::test]
fn source_toggle_switches_rendering(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("source");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");
    assert_eq!(base_snapshot(cx, &shell).mode, BaseMode::Table);

    click_base_source_toggle(cx, &shell);
    assert_eq!(base_snapshot(cx, &shell).mode, BaseMode::Source);
    // 源码模式下编辑器可编辑（正文仍是 `.base` 原文）。
    let editor =
        cx.update(|_window, app| shell.read(app).active_editor_view().expect("编辑器视图"));
    editor.update(cx, |view, cx| {
        view.replace_source_text(
            "views:\n  - type: table\n    order:\n      - file.name\n",
            cx,
        )
    });
    cx.run_until_parked();
    assert!(editor_text(cx, &shell).contains("type: table"));

    click_base_source_toggle(cx, &shell);
    assert_eq!(base_snapshot(cx, &shell).mode, BaseMode::Table);
}

#[gpui::test]
fn parse_error_shows_error_bar_and_source(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("error");
    seed_note(&vault, "Broken.base", "views: [\n");
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Broken.base");
    let snapshot = base_snapshot(cx, &shell);
    assert!(snapshot.error.is_some(), "解析失败必须有错误条");
    assert!(snapshot.rows.is_empty());

    click_base_source_toggle(cx, &shell);
    assert_eq!(base_snapshot(cx, &shell).mode, BaseMode::Source);
    assert!(editor_text(cx, &shell).contains("views: ["));
}

#[gpui::test]
fn kanban_view_groups_and_drag_changes_group(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("kanban");
    seed_note(&vault, "Alpha", "---\nstatus: Doing\n---\nAlpha 正文");
    seed_note(&vault, "Beta", "---\nstatus: Done\n---\nBeta 正文");
    seed_note(
        &vault,
        "Board.base",
        "views:\n  - type: kanban\n    groupBy:\n      property: note.status\n",
    );
    let vault_check = vault.clone();
    let alpha_note_id = menghunote_storage::list_notes(&vault_check)
        .expect("列出笔记")
        .into_iter()
        .find(|entry| entry.title == "Alpha")
        .and_then(|entry| entry.note_id)
        .expect("Alpha note_id");
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Board.base");

    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(
        snapshot
            .kanban_columns
            .iter()
            .map(|column| (column.key.as_str(), column.card_count))
            .collect::<Vec<_>>(),
        vec![("Doing", 1), ("Done", 1)],
        "kanban 按 groupBy 分列"
    );

    // 把 Alpha（Doing）拖到 Done 列。
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.drop_kanban_card(
                &KanbanDrag {
                    note_id: alpha_note_id.clone(),
                    title: "Alpha".to_owned(),
                },
                "Done".to_owned(),
                "Done".to_owned(),
                cx,
            );
        });
    });
    cx.run_until_parked();
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(
        snapshot
            .kanban_columns
            .iter()
            .map(|column| (column.key.as_str(), column.card_count))
            .collect::<Vec<_>>(),
        vec![("Done", 2)],
        "Alpha 移出 Doing 后该列消失，Done 列两张卡"
    );
    let alpha_raw = menghunote_storage::note_by_id(&vault_check, &alpha_note_id)
        .expect("读取目标笔记")
        .expect("存在");
    assert!(
        alpha_raw.body_md.contains("status: Done"),
        "目标笔记 frontmatter 必须改成 Done：{}",
        alpha_raw.body_md
    );
}

#[gpui::test]
fn new_view_switch_to_kanban_renders_columns(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("kanban-view-manage");
    seed_note(&vault, "Alpha", "---\nstatus: Done\n---\nAlpha 正文");
    seed_note(&vault, "Beta", "---\nstatus: Todo\n---\nBeta 正文");
    seed_note(&vault, "Books.base", TABLE_YAML);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    // 新建视图 → 自动选中新视图。
    click_base_view_add(cx, &shell);
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.view_tabs.len(), 2, "应有 2 个视图");
    assert_eq!(snapshot.active_view, 1, "新增后选中新视图");

    // table → cards → list → kanban。
    cycle_base_view_type(cx, &shell);
    cycle_base_view_type(cx, &shell);
    cycle_base_view_type(cx, &shell);

    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.group_by, None, "新看板不自动设分组属性");
    assert!(
        cx.debug_bounds("base-kanban-setup").is_some(),
        "切到看板后先显示添加列空态"
    );
    assert!(
        cx.debug_bounds("base-kanban").is_none(),
        "未选分组属性前不出列"
    );

    choose_kanban_status(cx);
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(
        snapshot
            .kanban_columns
            .iter()
            .map(|column| (column.key.as_str(), column.card_count))
            .collect::<Vec<_>>(),
        vec![("Done", 1), ("Todo", 1)],
        "选分组属性后出列"
    );
    assert!(
        cx.debug_bounds("base-kanban").is_some(),
        "kanban 列容器必须可见"
    );
    let source = editor_text(cx, &shell);
    assert!(
        source.contains("type: kanban"),
        "源码应写回 kanban：{source}"
    );
    assert!(
        source.contains("groupBy:"),
        "源码应写回所选 groupBy：{source}"
    );
}

#[gpui::test]
fn add_kanban_view_button_opens_board(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("kanban-quick");
    seed_note(&vault, "Alpha", "---\nstatus: Done\n---\nAlpha 正文");
    seed_note(&vault, "Beta", "---\nstatus: Todo\n---\nBeta 正文");
    seed_note(&vault, "Books.base", TABLE_YAML);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    click_base_add_kanban_view(cx, &shell);
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.view_tabs.len(), 2, "新增看板视图");
    assert_eq!(snapshot.active_view, 1, "新增后直接选中看板");
    assert_eq!(snapshot.group_by, None, "新看板先不设分组");
    assert!(cx.debug_bounds("base-kanban-setup").is_some());

    choose_kanban_status(cx);
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(
        snapshot
            .kanban_columns
            .iter()
            .map(|column| (column.key.as_str(), column.card_count))
            .collect::<Vec<_>>(),
        vec![("Done", 1), ("Todo", 1)]
    );
    assert!(cx.debug_bounds("base-kanban").is_some());
}

#[gpui::test]
fn duplicate_and_delete_view_update_tabs(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("view-manage-tabs");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    click_base_view_add(cx, &shell);
    assert_eq!(base_snapshot(cx, &shell).view_tabs.len(), 2);

    click_base_view_duplicate(cx, &shell);
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.view_tabs.len(), 3, "复制后 3 个视图");
    assert_eq!(snapshot.active_view, 2, "复制后选中副本");

    click_base_view_delete(cx, &shell);
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.view_tabs.len(), 2, "删除后回到 2 个视图");
    assert_eq!(snapshot.active_view, 1, "删除后选中前一个视图");
}

#[gpui::test]
fn column_menu_summary_writes_source(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("column-summary");
    seed_note(&vault, "Alpha", "Alpha 正文");
    seed_note(&vault, "Beta", "Beta 正文");
    seed_note(&vault, "Books.base", TABLE_YAML);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.toggle_column_menu("file.name", cx);
            view.apply_column_menu_item(
                menghunote_app::bases::column_menu::ColumnMenuItem::Summaries,
                cx,
            );
        });
    });
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("base-summary-menu").is_some(),
        "汇总子菜单可见"
    );

    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.set_summary(
                "file.name",
                Some(menghunote_app::bases::column_menu::SummaryChoice::Sum),
                cx,
            );
        });
    });
    cx.run_until_parked();
    assert!(
        editor_text(cx, &shell).contains("file.name: Sum"),
        "源码应写入汇总"
    );

    cx.update(|_window, app| {
        base.update(app, |view, cx| view.set_summary("file.name", None, cx));
    });
    cx.run_until_parked();
    assert!(
        !editor_text(cx, &shell).contains("file.name: Sum"),
        "清除后源码不再有该汇总"
    );
}

#[gpui::test]
fn map_view_shows_unsupported_empty_state(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("map");
    seed_note(&vault, "Map.base", "views:\n  - type: map\n");
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Map.base");
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.unsupported.as_deref(), Some("map"));
    assert!(snapshot.rows.is_empty());
}

#[gpui::test]
fn row_click_opens_target_note(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("row");
    let (alpha, _beta) = seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");
    click_base_row(cx, &shell, 0);
    let _ = alpha;
    assert_eq!(
        cx.update(|_window, app| shell.read(app).active_note_title()),
        Some("Alpha".to_owned())
    );
}

#[gpui::test]
fn cards_view_click_opens_target_note(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("cards");
    seed_note(&vault, "Alpha", "Alpha 正文");
    seed_note(&vault, "Beta", "Beta 正文");
    seed_note(
        &vault,
        "Cards.base",
        "views:\n  - type: cards\n    order:\n      - file.name\n",
    );
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Cards.base");

    assert_eq!(base_snapshot(cx, &shell).rows.len(), 2);
    assert!(
        cx.debug_bounds("base-cards").is_some(),
        "cards 视图必须渲染卡片容器"
    );
    assert!(
        cx.debug_bounds("base-table").is_none(),
        "cards 视图不渲染表格"
    );
    click_selector(cx, "base-card-0");
    assert_eq!(
        cx.update(|_window, app| shell.read(app).active_note_title()),
        Some("Alpha".to_owned()),
        "点击卡片必须打开对应笔记"
    );
}

#[gpui::test]
fn list_view_click_opens_target_note(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("list");
    seed_note(&vault, "Alpha", "Alpha 正文");
    seed_note(&vault, "Beta", "Beta 正文");
    seed_note(
        &vault,
        "List.base",
        "views:\n  - type: list\n    order:\n      - file.name\n",
    );
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "List.base");

    assert_eq!(base_snapshot(cx, &shell).rows.len(), 2);
    assert!(
        cx.debug_bounds("base-list").is_some(),
        "list 视图必须渲染行列表"
    );
    assert!(
        cx.debug_bounds("base-table").is_none(),
        "list 视图不渲染表格"
    );
    click_selector(cx, "base-list-row-0");
    assert_eq!(
        cx.update(|_window, app| shell.read(app).active_note_title()),
        Some("Alpha".to_owned()),
        "点击列表行必须打开对应笔记"
    );
}

#[gpui::test]
fn external_source_change_reloads_instead_of_overwriting(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("conflict");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    // 模拟其它路径修改正文：BaseView 仍持有旧 source 快照。
    let editor =
        cx.update(|_window, app| shell.read(app).active_editor_view().expect("编辑器视图"));
    cx.update(|_window, app| {
        editor.update(app, |view, cx| {
            view.replace_source_text("views:\n  - type: table\n", cx)
        });
    });
    cx.run_until_parked();
    let source_before = editor_text(cx, &shell);
    click_base_header(cx, &shell, "file.name");
    assert!(
        cx.update(|_window, app| shell
            .read(app)
            .notice_text()
            .is_some_and(|notice| notice.contains("文档已变化"))),
        "正文快照不一致必须提示重载"
    );
    assert_eq!(
        editor_text(cx, &shell),
        source_before,
        "冲突时不得覆盖其它路径的修改"
    );
}

#[gpui::test]
fn stale_body_seq_does_not_block_writeback(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("stale-seq");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    // 人为漂移 body_seq、但正文完全相同：内容校验必须放行。
    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        let document = base.read(app).document();
        let stale = menghunote_app::bases::BaseDocument::load(
            document.source().to_owned(),
            document.notes().clone(),
            document.this_note().cloned(),
            document.body_seq().wrapping_add(97),
            document.view_index(),
            &menghunote_bases_query::SystemClock,
            &mut menghunote_bases_query::fresh_rng(11),
        );
        base.update(app, |view, cx| view.replace_document(stale, cx));
    });
    cx.run_until_parked();
    click_base_header(cx, &shell, "file.name");
    assert!(
        cx.update(|_window, app| shell
            .read(app)
            .notice_text()
            .is_some_and(|notice| notice.contains("视图已保存"))),
        "正文相同则 body_seq 漂移不应阻止写回"
    );
    assert!(
        editor_text(cx, &shell).contains("sort:"),
        "排序必须写回正文"
    );
}

#[gpui::test]
fn consecutive_filter_edits_apply_without_reload(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("consecutive-filter");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    // 模拟构建器的真实点击节奏：添加 → 属性 → 操作符 → 值，每步之间让写回完成。
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.add_filter_condition(cx));
    });
    cx.run_until_parked();
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.set_filter_property(0, "file.name".to_owned(), cx)
        });
    });
    cx.run_until_parked();
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.set_filter_operator(0, FilterOperator::Is, cx)
        });
    });
    cx.run_until_parked();
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.set_filter_value(0, "Alpha".to_owned(), cx)
        });
    });
    cx.run_until_parked();

    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.result_count, 1, "筛选后只剩 Alpha");
    assert!(editor_text(cx, &shell).contains("file.name == \"Alpha\""));

    // 写回之后的第二次修改：不能因为上一轮写回而丢掉。
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.set_filter_value(0, "Beta".to_owned(), cx)
        });
    });
    cx.run_until_parked();
    assert_eq!(
        base_snapshot(cx, &shell).result_count,
        1,
        "第二次修改也必须生效（Beta）"
    );
    assert!(editor_text(cx, &shell).contains("file.name == \"Beta\""));
    assert!(
        !cx.update(|_window, app| shell
            .read(app)
            .notice_text()
            .is_some_and(|notice| notice.contains("文档已变化"))),
        "自己的连续写回不应被判成外部冲突"
    );
}

#[gpui::test]
fn search_filters_rows_and_clear_restores(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("search");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");
    assert_eq!(base_snapshot(cx, &shell).result_count, 2);

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.set_search("Alpha".to_owned(), cx));
    });
    cx.run_until_parked();
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.result_count, 1);
    assert_eq!(snapshot.rows.len(), 1);

    cx.update(|_window, app| {
        base.update(app, |view, cx| view.clear_search(cx));
    });
    cx.run_until_parked();
    assert_eq!(base_snapshot(cx, &shell).result_count, 2);
}

#[gpui::test]
fn properties_panel_reorders_columns_and_writes_back(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("order");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.add_column("file.path".to_owned(), cx));
    });
    cx.run_until_parked();
    let source = editor_text(cx, &shell);
    let parsed = parse_base_config(&source).expect("写回后必须仍是合法 YAML");
    assert_eq!(
        parsed.config.views[0].order,
        vec!["file.name".to_owned(), "file.path".to_owned()]
    );
    assert_eq!(base_snapshot(cx, &shell).columns, vec!["name", "path"]);

    cx.update(|_window, app| {
        base.update(app, |view, cx| view.move_column(1, -1, cx));
    });
    cx.run_until_parked();
    let source = editor_text(cx, &shell);
    let parsed = parse_base_config(&source).expect("写回后必须仍是合法 YAML");
    assert_eq!(
        parsed.config.views[0].order,
        vec!["file.path".to_owned(), "file.name".to_owned()]
    );
}

#[gpui::test]
fn new_note_button_creates_note(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("new-note");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");
    let before = cx.update(|_window, app| shell.read(app).sidebar_titles().len());

    let base = cx.update(|_window, app| shell.read(app).active_base_view().expect("BaseView"));
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.click_new_note(cx));
    });
    cx.run_until_parked();
    let after = cx.update(|_window, app| shell.read(app).sidebar_titles().len());
    assert_eq!(after, before + 1, "「＋ 新建」必须创建一篇笔记");
}

#[gpui::test]
fn sidebar_new_base_creates_and_opens_table(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("sidebar-new-base");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);

    click_selector(cx, "sidebar-new-base");
    let titles = cx.update(|_window, app| {
        shell
            .read(app)
            .sidebar_titles()
            .iter()
            .map(|title| (*title).to_owned())
            .collect::<Vec<_>>()
    });
    assert!(
        titles.contains(&"未命名.base".to_owned()),
        "侧栏必须出现「未命名.base」：{titles:?}"
    );
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.mode, BaseMode::Table);
    assert_eq!(snapshot.columns, vec!["name"]);
    assert_eq!(snapshot.rows.len(), 2, "`.base` 自身不进行源");
    assert!(editor_text(cx, &shell).contains("type: table"));

    // 第二次点击：后缀拼在 `.base` 之前（`未命名 2.base`）。
    click_selector(cx, "sidebar-new-base");
    let titles = cx.update(|_window, app| {
        shell
            .read(app)
            .sidebar_titles()
            .iter()
            .map(|title| (*title).to_owned())
            .collect::<Vec<_>>()
    });
    assert!(
        titles.contains(&"未命名 2.base".to_owned()),
        "去重后缀必须保留 .base：{titles:?}"
    );
}

#[gpui::test]
fn view_tabs_switch_active_view(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("tabs");
    seed_note(
        &vault,
        "Tabs.base",
        "views:\n  - type: table\n    name: 第一个\n    order:\n      - file.name\n  - type: table\n    name: 第二个\n    order:\n      - file.name\n",
    );
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Tabs.base");
    assert_eq!(base_snapshot(cx, &shell).active_view, 0);
    click_base_tab(cx, &shell, 1);
    assert_eq!(base_snapshot(cx, &shell).active_view, 1);
}

#[gpui::test]
fn chinese_and_emoji_titles_render(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("unicode");
    seed_note(&vault, "中文📚", "正文");
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "中文📚");
    // 普通笔记不建 BaseView（doc_kind 只认 `.base` 后缀）。
    assert!(cx.update(|_window, app| shell.read(app).active_base_view().is_none()));
    assert!(cx.update(|_window, app| shell.read(app).active_note_id().is_some()));
}

/// 视图重命名 UI（task-18）：面板「重命名」→ 行内输入 → `WriteBackDoc(Rename)` 写回
/// `.base` 正文 → 重建后输入态关闭、视图 tab 与源码 `name:` 同步更新。
#[gpui::test]
fn view_rename_button_writes_back_name(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("view-rename");
    seed_books(&vault);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");
    assert_eq!(
        base_snapshot(cx, &shell).view_tabs,
        vec!["Books".to_owned()]
    );

    // 视图下拉 →「› 配置视图」→ 名称行内输入（初始全选，键入即整体替换）。
    click_selector(cx, "base-view-selector");
    assert!(
        cx.debug_bounds("base-panel-view").is_some(),
        "视图选择器必须展开视图面板"
    );
    assert!(
        cx.debug_bounds("base-view-search").is_some(),
        "视图下拉顶部必须有搜索框"
    );
    click_selector(cx, "base-view-config-open");
    assert!(
        cx.debug_bounds("base-view-config").is_some(),
        "› 必须打开配置视图面板"
    );
    assert!(
        cx.debug_bounds("base-view-rename-input").is_some(),
        "配置视图必须进入名称行内输入"
    );
    cx.simulate_input("我的视图");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.view_tabs[0], "我的视图", "视图 tab 名必须更新");
    let source = editor_text(cx, &shell);
    assert!(
        source.contains("我的视图"),
        "源码 `name:` 必须写回：\n{source}"
    );
    let parsed = parse_base_config(&source).expect("写回后源码仍可解析");
    assert_eq!(
        parsed.config.views[0].name.as_deref(),
        Some("我的视图"),
        "写回后的视图名"
    );
    assert!(
        cx.debug_bounds("base-view-rename-input").is_none(),
        "写回重建后输入态必须关闭"
    );
    assert!(
        cx.debug_bounds("base-view-config").is_none(),
        "写回重载后配置视图收起"
    );
    assert!(
        cx.debug_bounds("base-panel-view").is_some(),
        "写回后视图下拉保持展开"
    );
}

/// 视图下拉（task-20）：搜索过滤 →「＋ 添加视图」→ 看板 → `base-kanban` 可见。
#[gpui::test]
fn view_dropdown_search_and_add_kanban(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("view-dropdown-kanban");
    seed_note(&vault, "Alpha", "---\nstatus: Done\n---\nAlpha 正文");
    seed_note(&vault, "Beta", "---\nstatus: Todo\n---\nBeta 正文");
    seed_note(&vault, "Books.base", TABLE_YAML);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    click_selector(cx, "base-view-selector");
    assert!(
        cx.debug_bounds("base-view-search").is_some(),
        "下拉顶部必须有搜索框"
    );
    // 搜索「视图」：唯一视图名 Books 不匹配 → 列表过滤为空（添加入口仍在）。
    cx.simulate_input("视图");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("base-tab-0").is_none(),
        "不匹配的视图必须被过滤"
    );
    // 清空搜索 → 列表恢复。
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("base-tab-0").is_some(),
        "清空搜索后列表恢复"
    );

    // 「＋ 添加视图」→ 看板 → `base-kanban` 可见。
    click_selector(cx, "base-view-add");
    assert!(
        cx.debug_bounds("base-view-add-kanban").is_some(),
        "「＋ 添加视图」必须展开 4 种布局"
    );
    click_selector(cx, "base-view-add-kanban");
    let snapshot = base_snapshot(cx, &shell);
    assert_eq!(snapshot.view_tabs.len(), 2, "新增看板视图");
    assert_eq!(snapshot.active_view, 1, "新增后选中看板");
    assert!(
        cx.debug_bounds("base-kanban-setup").is_some(),
        "新看板先显示选择分组属性空态"
    );
    let source = editor_text(cx, &shell);
    assert!(
        source.contains("type: kanban"),
        "源码必须写回 kanban：\n{source}"
    );
    assert!(
        !source.contains("groupBy:"),
        "未选分组属性前不写 groupBy：\n{source}"
    );

    choose_kanban_status(cx);
    assert!(cx.debug_bounds("base-kanban").is_some(), "选完属性出列");
    let source = editor_text(cx, &shell);
    assert!(
        source.contains("groupBy:"),
        "选完属性写回 groupBy：\n{source}"
    );
}

/// 配置视图（task-20）：改名 → 行高（低 24 / 高 40，不写回）→ 布局切卡片。
#[gpui::test]
fn view_config_rename_layout_and_row_height(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("view-config");
    seed_note(&vault, "Alpha", "Alpha 正文");
    seed_note(&vault, "Beta", "Beta 正文");
    seed_note(&vault, "Books.base", TABLE_YAML);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Books.base");

    // 改名：配置视图 → 名称行内输入（全选，键入即整体替换）。
    click_selector(cx, "base-view-selector");
    click_selector(cx, "base-view-config-open");
    assert!(
        cx.debug_bounds("base-view-config").is_some(),
        "配置视图面板必须打开"
    );
    cx.simulate_input("我的视图");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        base_snapshot(cx, &shell).view_tabs,
        vec!["我的视图".to_owned()],
        "改名必须写回"
    );
    assert!(
        cx.debug_bounds("base-view-config").is_none(),
        "写回重载后配置视图收起"
    );

    // 行高：默认低 24 → 高 40（只改会话内 UI，不写 `.base`）。
    click_selector(cx, "base-view-config-open");
    assert_eq!(
        cx.debug_bounds("base-row-0")
            .expect("表格行必须可见")
            .size
            .height,
        px(24.0),
        "默认低行高 24"
    );
    click_selector(cx, "base-view-row-height");
    click_selector(cx, "base-view-row-height-high");
    assert_eq!(
        cx.debug_bounds("base-row-0")
            .expect("表格行必须可见")
            .size
            .height,
        px(40.0),
        "高行高 40"
    );
    assert!(
        !editor_text(cx, &shell).contains("rowHeight"),
        "行高不得写回 `.base`"
    );

    // 布局：表格 → 卡片（写回 `type: cards`，渲染卡片）。
    click_selector(cx, "base-view-layout");
    click_selector(cx, "base-view-layout-cards");
    assert!(
        cx.debug_bounds("base-cards").is_some(),
        "切换布局后必须渲染卡片视图"
    );
    let source = editor_text(cx, &shell);
    assert!(
        source.contains("type: cards"),
        "布局必须写回 cards：\n{source}"
    );
}

#[gpui::test]
fn embedded_base_renders_snapshot_and_click_opens_base(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("base-embed");
    seed_note(&vault, "Alpha", "Alpha 正文");
    seed_note(&vault, "Beta", "Beta 正文");
    seed_note(&vault, "Books.base", TABLE_YAML);
    seed_note(&vault, "Home", "前言\n\n![[Books.base]]\n\n后文\n");
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Home");
    cx.run_until_parked();

    let editor = cx.update(|_window, app| {
        shell
            .read(app)
            .active_editor_view()
            .expect("普通笔记必须有 EditorView")
    });
    let base = cx
        .read(|app| editor.read(app).embedded_base("Books.base").cloned())
        .expect("嵌入的 .base 视图必须注入");
    let drawings = cx.read(|app| editor.read(app).drawing_snapshots());
    assert!(
        drawings
            .iter()
            .any(|drawing| drawing.target == "Books.base"),
        "整行嵌入必须投影成 Object：{drawings:?}"
    );
    let names: Vec<String> = cx.read(|app| {
        let base = base.read(app);
        let table = base.document().table().expect("嵌入视图必须有表格");
        table
            .rows
            .iter()
            .map(|row| row.cells[0].display.clone())
            .collect()
    });
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(
        names,
        vec!["Alpha", "Beta", "Home"],
        "嵌入表格行 = 笔记集合（不含 .base 自身）"
    );

    // 点击嵌入块（源码第 2 行）→ 打开目标 `.base` 笔记。
    cx.update(|_window, app| {
        editor.update(app, |view, cx| view.select_object_at(2, None, cx));
    });
    cx.run_until_parked();
    assert!(
        cx.update(|_window, app| shell.read(app).active_base_view().is_some()),
        "点击嵌入块必须打开目标 .base"
    );
}

#[gpui::test]
fn inline_base_filter_writeback_updates_parent_note(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("inline-base-writeback");
    seed_note(&vault, "Alpha", "Alpha 正文");
    seed_note(&vault, "Beta", "Beta 正文");
    seed_note(
        &vault,
        "Home",
        "```base\nviews:\n  - type: table\n    order:\n      - file.name\n```\n",
    );
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Home");
    cx.run_until_parked();

    let editor = cx.update(|_window, app| {
        shell
            .read(app)
            .active_editor_view()
            .expect("普通笔记必须有 EditorView")
    });
    let key = cx
        .read(|app| editor.read(app).embedded_base_keys())
        .into_iter()
        .next()
        .expect("fenced base 视图必须注入");
    let base = cx
        .read(|app| editor.read(app).embedded_base(&key).cloned())
        .expect("嵌入视图实体存在");
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.add_filter("file.name == \"Alpha\"".to_owned(), cx)
        });
    });
    cx.run_until_parked();

    let text = editor_text(cx, &shell);
    assert!(text.contains("filters:"), "筛选必须写回父笔记围栏：{text}");
    let names: Vec<String> = cx.read(|app| {
        let base = base.read(app);
        let table = base.document().table().expect("嵌入视图必须有表格");
        table
            .rows
            .iter()
            .map(|row| row.cells[0].display.clone())
            .collect()
    });
    assert_eq!(names, vec!["Alpha"]);
}

#[gpui::test]
fn embedded_base_edit_source_button_reveals_markdown(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("base-edit-source");
    seed_note(&vault, "Books.base", TABLE_YAML);
    seed_note(&vault, "Home", "前言\n\n![[Books.base]]\n");
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Home");
    cx.run_until_parked();

    let editor = cx.update(|_window, app| {
        shell
            .read(app)
            .active_editor_view()
            .expect("普通笔记必须有 EditorView")
    });
    click_selector(cx, "base-action-edit-source");
    cx.run_until_parked();
    let line = cx.read(|app| editor.read(app).object_source_edit_line());
    assert_eq!(line, Some(2), "</> 必须把 `![[Books.base]]` 切到源码模式");
}

#[gpui::test]
fn embedded_base_filter_writeback_updates_target_file(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("base-filter-writeback");
    seed_note(&vault, "Alpha", "Alpha 正文");
    seed_note(&vault, "Beta", "Beta 正文");
    seed_note(&vault, "Books.base", TABLE_YAML);
    seed_note(&vault, "Home", "\n![[Books.base]]\n");
    let (host, cx) = open_shell(cx, vault.clone());
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Home");
    cx.run_until_parked();

    let editor = cx.update(|_window, app| {
        shell
            .read(app)
            .active_editor_view()
            .expect("普通笔记必须有 EditorView")
    });
    let base = cx
        .read(|app| editor.read(app).embedded_base("Books.base").cloned())
        .expect("嵌入视图必须注入");
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.add_filter("file.name == \"Alpha\"".to_owned(), cx)
        });
    });
    cx.run_until_parked();

    let body_doc_id = cx.update(|_window, app| {
        shell
            .read(app)
            .note_body_doc_id("Books.base")
            .expect("目标 .base 必须有正文文档")
    });
    let (doc, _) = load_body_doc(&vault, &body_doc_id, 1, None).expect("读取目标正文");
    let text = doc.text();
    assert!(text.contains("filters:"), "筛选必须写回目标 .base：{text}");
    let base = cx.read(|app| editor.read(app).embedded_base("Books.base").cloned());
    let names: Vec<String> = cx.read(|app| {
        let base = base.expect("嵌入视图仍在");
        let base = base.read(app);
        let table = base.document().table().expect("嵌入视图必须有表格");
        table
            .rows
            .iter()
            .map(|row| row.cells[0].display.clone())
            .collect()
    });
    assert_eq!(names, vec!["Alpha"], "嵌入视图必须立即重新筛选");
}

#[gpui::test]
fn inline_fenced_base_renders_snapshot(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("inline-base");
    seed_note(&vault, "Alpha", "Alpha 正文");
    seed_note(&vault, "Beta", "Beta 正文");
    seed_note(
        &vault,
        "Home",
        "```base\nviews:\n  - type: table\n    order:\n      - file.name\n```\n",
    );
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Home");
    cx.run_until_parked();

    let editor = cx.update(|_window, app| {
        shell
            .read(app)
            .active_editor_view()
            .expect("普通笔记必须有 EditorView")
    });
    let keys = cx.read(|app| editor.read(app).embedded_base_keys());
    let key = keys.first().expect("fenced ```base 视图必须注入");
    let base = cx
        .read(|app| editor.read(app).embedded_base(key).cloned())
        .expect("嵌入视图实体存在");
    let names: Vec<String> = cx.read(|app| {
        let base = base.read(app);
        let table = base.document().table().expect("嵌入视图必须有表格");
        table
            .rows
            .iter()
            .map(|row| row.cells[0].display.clone())
            .collect()
    });
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(names, vec!["Alpha", "Beta", "Home"]);
}

#[gpui::test]
fn embedded_base_follows_scroll_and_shrinks_to_content(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("base-embed-scroll");
    seed_note(&vault, "Alpha", "Alpha 正文");
    seed_note(&vault, "Beta", "Beta 正文");
    seed_note(&vault, "Books.base", TABLE_YAML);
    let mut home = String::from("前言\n\n![[Books.base]]\n\n");
    for index in 0..80 {
        home.push_str(&format!("第 {index} 行正文内容\n"));
    }
    seed_note(&vault, "Home", &home);
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Home");
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    let editor = cx.update(|_window, app| {
        shell
            .read(app)
            .active_editor_view()
            .expect("普通笔记必须有 EditorView")
    });
    let base = cx
        .read(|app| editor.read(app).embedded_base("Books.base").cloned())
        .expect("嵌入视图必须注入");
    let content_height = cx.read(|app| base.read(app).embedded_height());
    assert!(
        content_height < 360.0,
        "8 行数据以内的嵌入表格必须按内容收缩，不再固定 360：{content_height}"
    );

    let wrapper = cx
        .debug_bounds("embedded-base-Books.base")
        .expect("嵌入外框必须画出");
    let base_view = cx
        .debug_bounds("base-view")
        .expect("嵌入 BaseView 必须画出");
    let summary = cx
        .debug_bounds("base-summary-row")
        .expect("嵌入表格的汇总行必须画出");
    // 边框：嵌入块必须画一圈可见描边（否则与正文连成一片）。
    let scale = cx.update(|window, _| window.scale_factor());
    let quads = cx.update(|window, _| window.painted_quads());
    let has_border = quads.iter().any(|quad| {
        (quad.bounds.origin.x.as_f32() - wrapper.origin.x.as_f32() * scale).abs() < 2.0
            && (quad.bounds.origin.y.as_f32() - wrapper.origin.y.as_f32() * scale).abs() < 2.0
            && (quad.bounds.size.width.as_f32() - wrapper.size.width.as_f32() * scale).abs() < 2.0
            && (quad.bounds.size.height.as_f32() - wrapper.size.height.as_f32() * scale).abs() < 2.0
            && quad.border_widths.top.as_f32() > 0.0
            && quad.border_widths.left.as_f32() > 0.0
            && quad.border_widths.right.as_f32() > 0.0
            && quad.border_widths.bottom.as_f32() > 0.0
    });
    assert!(
        has_border,
        "嵌入块外框必须画 1px 描边，否则看不出表格在哪里结束：{wrapper:?}"
    );
    assert!(
        (wrapper.size.height.as_f32() - (content_height + 2.0)).abs() < 0.5,
        "外框高度 = 内容高度 + 上下 1px 边框：{wrapper:?} / {content_height}"
    );
    assert!(
        (base_view.size.height.as_f32() - content_height).abs() < 0.5,
        "子视图必须恰好填满边框内侧：{base_view:?} / {content_height}"
    );
    assert!(
        (summary.origin.y.as_f32() + summary.size.height.as_f32()
            - (wrapper.origin.y.as_f32() + wrapper.size.height.as_f32() - 1.0))
            .abs()
            < 1.0,
        "最后一行（汇总行）必须贴住外框底边，不能再留固定 360 的空白：{summary:?} / {wrapper:?}"
    );

    // 嵌入滚出视口 → 子视图不再渲染；再滚回顶部时当帧就要出现（旧实现只记录
    // 可见对象，滚回来会先空白一帧）。
    cx.update(|_window, app| {
        editor.update(app, |view, cx| view.scroll_by(1_000_000.0, cx));
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("embedded-base-Books.base").is_none(),
        "嵌入滚出视口后不应继续占子实体"
    );
    cx.update(|_window, app| {
        editor.update(app, |view, cx| view.scroll_by(-1_000_000.0, cx));
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let restored = cx
        .debug_bounds("embedded-base-Books.base")
        .expect("滚回顶部当帧嵌入必须立刻出现（不能空白一帧）");
    assert!((restored.origin.y.as_f32() - wrapper.origin.y.as_f32()).abs() < 0.5);

    // 滚动后外框当帧跟随（旧实现使用上一帧滚动矩形，会慢一拍）。
    let before_top = wrapper.origin.y.as_f32();
    cx.update(|_window, app| {
        editor.update(app, |view, cx| view.scroll_by(20.0, cx));
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let scroll = cx.update(|_window, app| editor.read(app).scroll_y());
    assert_eq!(scroll, 20.0, "测试前提：正文必须真的滚动了 20px");
    let after = cx
        .debug_bounds("embedded-base-Books.base")
        .expect("滚动后嵌入外框仍在视口内");
    assert!(
        (after.origin.y.as_f32() - (before_top - 20.0)).abs() < 0.5,
        "嵌入外框必须与正文同一帧滚动 20px（旧值 {before_top}，新值 {:?}）",
        after.origin.y
    );

    // 筛选后内容变少：嵌入高度必须跟着收缩，子视图观察者已接入。
    cx.update(|_window, app| {
        base.update(app, |view, cx| {
            view.add_filter("file.name == \"Alpha\"".to_owned(), cx)
        });
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let shrunk = cx
        .debug_bounds("embedded-base-Books.base")
        .expect("筛选后嵌入外框仍可见");
    assert!(
        shrunk.size.height.as_f32() < wrapper.size.height.as_f32() - 1.0,
        "筛选到 1 行后嵌入框必须变矮：{} -> {}",
        wrapper.size.height,
        shrunk.size.height
    );

    // 打开内联面板：嵌入框临时撑到上限（内容高度 360 + 边框 2），面板关闭后收回。
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.toggle_panel(BasePanel::Sort, cx));
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let expanded = cx
        .debug_bounds("embedded-base-Books.base")
        .expect("打开面板后嵌入外框仍可见");
    assert!(
        (expanded.size.height.as_f32() - 362.0).abs() < 0.5,
        "打开内联面板时嵌入框必须撑到上限：{expanded:?}"
    );
    cx.update(|_window, app| {
        base.update(app, |view, cx| view.toggle_panel(BasePanel::Sort, cx));
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let collapsed = cx
        .debug_bounds("embedded-base-Books.base")
        .expect("关闭面板后嵌入外框仍可见");
    assert!(
        (collapsed.size.height.as_f32() - shrunk.size.height.as_f32()).abs() < 0.5,
        "关闭面板后嵌入框必须回到内容高度：{collapsed:?} / {shrunk:?}"
    );
}

#[gpui::test]
fn embedded_base_grouped_height_matches_rendered_rows(cx: &mut TestAppContext) {
    let (_dir, vault) = temp_vault("base-embed-groups");
    seed_note(&vault, "Alpha", "---\nstatus: Todo\n---\nAlpha 正文");
    seed_note(&vault, "Beta", "---\nstatus: Done\n---\nBeta 正文");
    seed_note(
        &vault,
        "Books.base",
        "views:\n  - type: table\n    groupBy:\n      property: note.status\n    order:\n      - file.name\n",
    );
    seed_note(
        &vault,
        "Home",
        "---\nstatus: Todo\n---\n前言\n\n![[Books.base]]\n",
    );
    let (host, cx) = open_shell(cx, vault);
    let shell = shell_of(cx, &host);
    open_note(cx, &shell, "Home");
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    let wrapper = cx
        .debug_bounds("embedded-base-Books.base")
        .expect("分组嵌入必须有外框");
    let base_view = cx
        .debug_bounds("base-view")
        .expect("分组嵌入必须有 BaseView");
    assert!(
        (wrapper.size.height.as_f32() - (base_view.size.height.as_f32() + 2.0)).abs() < 0.5,
        "外框高度必须等于 BaseView + 上下 1px 边框：{wrapper:?} / {base_view:?}"
    );
    let mut content_bottom = 0.0_f32;
    for selector in [
        "base-group-Todo",
        "base-group-Done",
        "base-row-0",
        "base-row-1",
        "base-row-2",
    ] {
        let bounds = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("`{selector}` 必须渲染"));
        content_bottom = content_bottom.max(bounds.bottom().as_f32());
    }
    let expected_bottom = wrapper.bottom().as_f32() - 1.0;
    assert!(
        (content_bottom - expected_bottom).abs() < 1.0,
        "分组内容必须贴住外框底边（不能因高度算错而裁掉或留白）：{content_bottom} vs {expected_bottom}"
    );
}
