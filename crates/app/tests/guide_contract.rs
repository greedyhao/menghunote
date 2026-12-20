//! 手册 ↔ 真实界面的漂移契约。
//!
//! `crates/guide` 里的调色板与版式常量是**镜像**（guide 不能依赖 app，否则与这个
//! 测试成环）。镜像就会漂移，所以这里用**真实主题**和**真实 headless 布局**逐项对账：
//!
//! - 颜色：`guide::tokens` 的每个 token 必须与 `theme::light_theme()/dark_theme()` 逐色相等；
//! - 尺寸：侧栏宽、ribbon 宽、笔记头高、底栏高、动作行按钮高必须与 `debug_bounds` 一致；
//! - 文案：手册里出现的界面文字必须来自 i18n catalog（由 guide 自己的测试保证），
//!   演示数据标题必须与 `dev_vault` 的播种常量一致。
//!
//! 任何一项失败都说明"界面改了、手册没重新生成"。修复方式：
//! 更新 `crates/guide/src/tokens.rs`（或该改的界面常量）后跑
//! `cargo run -p menghunote-guide`，不要放宽这里的断言。

use std::path::Path;

use gpui::{
    div, AppContext as _, Entity, InteractiveElement as _, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext,
};
use menghunote_app::dev_vault::{self, DEMO_FOLDER_TITLE, DEMO_SECOND_TITLE, DEMO_TITLE};
use menghunote_app::shell::AppShell;
use menghunote_app::theme;
use menghunote_guide::tokens::{DARK, LIGHT, METRICS};
use tempfile::{Builder as TempDirBuilder, TempDir};

/// 窗口根视图：只给 `AppShell` 一个稳定 selector，方便查 `debug_bounds`。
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

/// 在 `CARGO_TARGET_TMPDIR` 下开一个临时 dev vault（与 `headless_ui.rs` 同一做法）。
fn open_temp_dev_vault() -> (TempDir, dev_vault::DevVault) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("guide-contract-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("创建 target/tmp 下的测试根目录失败");
    let dir = TempDirBuilder::new()
        .prefix("vault-")
        .tempdir_in(&root)
        .expect("在 target/tmp 下创建临时目录失败");
    let dev = dev_vault::open_vault_at(&dir.path().join("vault.sqlite3"))
        .expect("打开临时 dev vault 失败");
    (dir, dev)
}

fn rgba_bytes(color: gpui::Rgba) -> (u8, u8, u8, u8) {
    let to_byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    (
        to_byte(color.r),
        to_byte(color.g),
        to_byte(color.b),
        to_byte(color.a),
    )
}

#[test]
fn guide_palette_matches_real_theme_tokens() {
    for (label, guide, real) in [
        ("light", &LIGHT, theme::light_theme()),
        ("dark", &DARK, theme::dark_theme()),
    ] {
        for name in menghunote_guide::tokens::Palette::TOKEN_NAMES {
            let expected = guide.token(name).expect("guide 调色板缺少 token");
            let actual = real.token(name).unwrap_or_else(|| {
                panic!("{label}: theme.rs 里没有 token `{name}`（guide 多抄了一个）")
            });
            assert_eq!(
                rgba_bytes(actual),
                (expected.r, expected.g, expected.b, expected.a),
                "{label}: token `{name}` 与 theme.rs 不一致（界面改色后要同步 tokens.rs 并重生成手册）"
            );
        }
    }
}

#[gpui::test]
async fn guide_metrics_match_real_layout(cx: &mut TestAppContext) {
    let (_dir, dev) = open_temp_dev_vault();
    assert!(dev.seeded, "空临时库必须播种演示树");
    let vault = dev.vault.clone();

    let (_host, cx) = cx.add_window_view(move |_, cx| {
        let shell = cx.new(|cx| AppShell::new(vault, "guide-contract".to_owned(), cx));
        ShellHost { shell }
    });
    cx.run_until_parked();

    // `add_window_view` 把 `cx` 换成了 `VisualTestContext`：`debug_bounds` 在它上面。
    let cx: &mut VisualTestContext = cx;
    let bounds = |selector: &'static str, cx: &mut VisualTestContext| {
        cx.debug_bounds(selector)
            .unwrap_or_else(|| panic!("selector `{selector}` 没命中（界面结构变了？）"))
    };

    let ribbon = bounds("ribbon", cx);
    assert_eq!(
        ribbon.size.width.as_f32(),
        METRICS.ribbon_w,
        "ribbon 宽度变了：同步 crates/guide/src/tokens.rs 的 ribbon_w"
    );

    let sidebar = bounds("sidebar", cx);
    assert_eq!(
        sidebar.size.width.as_f32(),
        METRICS.sidebar_w,
        "侧栏宽度变了：同步 sidebar_w"
    );

    let status_bar = bounds("status-bar", cx);
    assert_eq!(
        status_bar.size.height.as_f32(),
        METRICS.status_bar_h,
        "底栏高度变了：同步 status_bar_h"
    );

    let note_header = bounds("note-header", cx);
    assert_eq!(
        note_header.size.height.as_f32(),
        METRICS.note_header_h,
        "笔记头高度变了：同步 note_header_h"
    );

    let new_note = bounds("sidebar-new-note", cx);
    assert_eq!(
        new_note.size.height.as_f32(),
        METRICS.sidebar_action_h,
        "侧栏动作行按钮高度变了：同步 sidebar_action_h"
    );

    // 侧栏第一行的高度 = 行高常量。
    let row = bounds("tree-row-0", cx);
    assert_eq!(
        row.size.height.as_f32(),
        METRICS.row_h,
        "侧栏行高变了：同步 row_h"
    );
}

#[test]
fn guide_demo_titles_match_dev_vault() {
    assert_eq!(menghunote_guide::screens::DEMO_TITLE, DEMO_TITLE);
    assert_eq!(
        menghunote_guide::screens::DEMO_FOLDER_TITLE,
        DEMO_FOLDER_TITLE
    );
    assert_eq!(
        menghunote_guide::screens::DEMO_SECOND_TITLE,
        DEMO_SECOND_TITLE
    );
}

#[test]
fn guide_figures_declare_callouts_for_every_step() {
    for chapter in menghunote_guide::manual::CHAPTERS {
        for step in chapter.steps {
            assert_eq!(
                step.callouts.len(),
                step.figure.callouts().len(),
                "图 `{}` 的编号标注数量与手册图注不一致：图上有 {} 个，正文写了 {} 条",
                step.figure.file(),
                step.figure.callouts().len(),
                step.callouts.len()
            );
        }
    }
}
