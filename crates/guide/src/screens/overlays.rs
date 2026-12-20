//! 覆盖层（菜单 / 搜索 / 图谱 / 设置 / 回收站 / 同步）的通用绘制组件。
//!
//! 这些面板都是"遮罩 + 圆角面板 + 行"的同一套结构，这里抽成小组件，各张图只填内容。
//! 尺寸取自真实界面：菜单 148×26/项、搜索面板 560 宽/上边距 96、设置面板 760×656/
//! 上边距 56、图谱顶栏 40 / 筛选行 32。

use crate::color::Color;
use crate::icons::{icon, Icon};
use crate::scene::{Align, Node, Scene};
use crate::screens::shell::{WINDOW_H, WINDOW_W};
use crate::text::{self, Weight};
use crate::tokens::Palette;

/// 面板阴影：三层不同透明度的圆角矩形，模拟柔和投影。
fn shadow(scene: &mut Scene, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    for (offset, alpha) in [(12.0, 8u8), (7.0, 14), (3.0, 22)] {
        scene.push(
            Node::rounded(x - 2.0, y + offset - 2.0, w + 4.0, h + 4.0, radius + 2.0)
                .fill(Color::rgb(0x00_00_00).with_alpha(alpha)),
        );
    }
}

/// 圆角面板：阴影 + 底色 + 1px 边框。
fn panel(scene: &mut Scene, x: f32, y: f32, w: f32, h: f32, radius: f32, palette: &Palette) {
    shadow(scene, x, y, w, h, radius);
    scene.push(
        Node::rounded(x, y, w, h, radius)
            .fill(palette.surface)
            .stroke(palette.sidebar_border, 1.0),
    );
}

/// 直角面板（侧栏右键菜单没有圆角）。
fn square_panel(scene: &mut Scene, x: f32, y: f32, w: f32, h: f32, palette: &Palette) {
    shadow(scene, x, y, w, h, 0.0);
    scene.push(
        Node::rect(x, y, w, h)
            .fill(palette.surface)
            .stroke(palette.sidebar_border, 1.0),
    );
}

/// 按钮：定宽圆角 + 居中文字。
#[allow(clippy::too_many_arguments)]
fn button(
    scene: &mut Scene,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    primary: bool,
    palette: &Palette,
) {
    let (bg, fg, border) = if primary {
        (palette.accent, palette.on_accent, palette.accent)
    } else {
        (palette.surface, palette.text, palette.input_border)
    };
    scene.push(Node::rounded(x, y, w, h, 4.0).fill(bg).stroke(border, 1.0));
    scene.push(
        Node::text(
            label.to_owned(),
            x + w / 2.0,
            y + (h - 12.0) / 2.0,
            12.0,
            fg,
        )
        .align(Align::Center),
    );
}

/// 输入框：底色 + 边框 + 左侧搜索图标 + 文字。
#[allow(clippy::too_many_arguments)]
fn input(
    scene: &mut Scene,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    value: &str,
    placeholder: bool,
    palette: &Palette,
) {
    scene.push(
        Node::rounded(x, y, w, h, 4.0)
            .fill(palette.input_bg)
            .stroke(palette.input_border, 1.0),
    );
    scene.push(icon(
        Icon::Search,
        x + 8.0,
        y + (h - 14.0) / 2.0,
        14.0,
        palette.status_bar_text,
    ));
    scene.push(Node::text(
        value.to_owned(),
        x + 28.0,
        y + (h - 15.0) / 2.0,
        15.0,
        if placeholder {
            palette.text_disabled
        } else {
            palette.text
        },
    ));
}

/// 分段控件（`浅色 | 深色 | 跟随系统`）。
fn segmented(
    scene: &mut Scene,
    x: f32,
    y: f32,
    options: &[&str],
    active: usize,
    palette: &Palette,
) {
    let cell_w = 72.0;
    let h = 26.0;
    let total = cell_w * options.len() as f32;
    scene.push(
        Node::rounded(x, y, total, h, 5.0)
            .fill(palette.surface_muted)
            .stroke(palette.border, 1.0),
    );
    for (index, option) in options.iter().enumerate() {
        let cell_x = x + index as f32 * cell_w;
        if index == active {
            scene.push(
                Node::rounded(cell_x + 1.0, y + 1.0, cell_w - 2.0, h - 2.0, 4.0)
                    .fill(palette.surface)
                    .stroke(palette.border, 1.0),
            );
        }
        scene.push(
            Node::text(
                (*option).to_owned(),
                cell_x + cell_w / 2.0,
                y + (h - 12.0) / 2.0,
                12.0,
                if index == active {
                    palette.text
                } else {
                    palette.text_muted
                },
            )
            .align(Align::Center),
        );
    }
}

/// 开关。
fn toggle(scene: &mut Scene, x: f32, y: f32, on: bool, palette: &Palette) {
    let w = 34.0;
    let h = 18.0;
    scene.push(Node::rounded(x, y, w, h, h / 2.0).fill(if on {
        palette.accent
    } else {
        palette.border
    }));
    let knob_x = if on { x + w - h + 1.0 } else { x + 1.0 };
    scene.push(
        Node::circle(knob_x + (h - 2.0) / 2.0, y + h / 2.0, (h - 2.0) / 2.0)
            .fill(Color::rgb(0xff_ff_ff)),
    );
}

/// 设置页的一行：标题 + 说明 + 下分隔线。
fn setting_row(
    scene: &mut Scene,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    hint: &str,
    palette: &Palette,
) {
    scene.push(Node::text(title.to_owned(), x, y + 2.0, 13.0, palette.text));
    if !hint.is_empty() {
        scene.push(Node::text(
            hint.to_owned(),
            x,
            y + 22.0,
            11.0,
            palette.status_bar_text,
        ));
    }
    scene.hline(x, x + w, y + 46.0, palette.sidebar_border);
}

// ------------------------------------------------------------------ 右键菜单

/// 侧栏右键菜单（直角、无圆角、项高 26、表头 24）。
pub fn context_menu(
    scene: &mut Scene,
    palette: &Palette,
    x: f32,
    y: f32,
    title: &str,
    items: &[String],
    hover: Option<usize>,
) {
    let width = 148.0;
    let item_h = 26.0;
    let header_h = 24.0;
    let height = header_h + items.len() as f32 * item_h + 12.0;
    square_panel(scene, x, y, width, height, palette);
    scene.push(Node::text(
        text::truncate(title, width - 16.0, 11.0, Weight::Normal),
        x + 8.0,
        y + 4.0 + (header_h - 11.0) / 2.0,
        11.0,
        palette.status_bar_text,
    ));
    for (index, item) in items.iter().enumerate() {
        let item_y = y + 4.0 + header_h + index as f32 * item_h;
        if hover == Some(index) {
            scene.push(
                Node::rect(x + 1.0, item_y, width - 2.0, item_h).fill(palette.sidebar_selected_bg),
            );
        }
        let color = if index + 1 == items.len() {
            palette.danger
        } else {
            palette.text
        };
        scene.push(Node::text(
            item.clone(),
            x + 8.0,
            item_y + (item_h - 12.0) / 2.0,
            12.0,
            color,
        ));
    }
}

// ------------------------------------------------------------------ 搜索覆盖层

/// 全局搜索覆盖层（面板 560 宽、上边距 96、结果区 320 高）。
pub fn search_overlay(scene: &mut Scene, palette: &Palette) {
    scene.push(Node::rect(0.0, 0.0, WINDOW_W, WINDOW_H).fill(palette.overlay_scrim));
    let width = 560.0;
    let x = (WINDOW_W - width) / 2.0;
    let y = 96.0;
    let pad = 12.0;
    let result_h = 320.0;
    let height = pad * 2.0 + 28.0 + 8.0 + result_h;
    panel(scene, x, y, width, height, 6.0, palette);

    // 输入框（高 28）
    input(
        scene,
        x + pad,
        y + pad,
        width - pad * 2.0,
        28.0,
        "同步",
        false,
        palette,
    );

    // 结果区
    let mut row_y = y + pad + 28.0 + 8.0;
    let groups = [
        (
            crate::screens::DEMO_TITLE,
            vec![
                "自动同步：编辑后 2 秒防抖，45 秒周期",
                "同步状态显示在底栏右侧",
            ],
        ),
        (
            crate::screens::DEMO_SECOND_TITLE,
            vec!["手动同步优先于自动轮"],
        ),
    ];
    for (index, (title, hits)) in groups.iter().enumerate() {
        if index == 0 {
            scene.push(
                Node::rounded(x + pad, row_y, width - pad * 2.0, 26.0, 4.0)
                    .fill(palette.search_group_selected),
            );
        }
        scene.push(Node::text(
            title.to_string(),
            x + pad + 4.0,
            row_y + 4.0,
            14.0,
            palette.text,
        ));
        scene.push(
            Node::text(
                hits.len().to_string(),
                x + width - pad - 4.0,
                row_y + 5.0,
                11.0,
                palette.status_bar_text,
            )
            .align(Align::Right),
        );
        row_y += 30.0;
        for hit in hits {
            let (before, after) = match hit.split_once("同步") {
                Some((before, after)) => (before, after),
                None => ("", *hit),
            };
            let mut cursor = x + pad + 12.0;
            let text_top = row_y + 4.0;
            if !before.is_empty() {
                scene.push(Node::text(
                    before.to_owned(),
                    cursor,
                    text_top,
                    12.0,
                    palette.text,
                ));
                cursor += text::measure(before, 12.0, Weight::Normal);
            }
            let (nodes, width_used) =
                crate::screens::document::highlight_span("同步", cursor, text_top, 12.0, palette);
            scene.extend(nodes);
            cursor += width_used;
            scene.push(Node::text(
                after.to_owned(),
                cursor,
                text_top,
                12.0,
                palette.text,
            ));
            row_y += 28.0;
        }
        row_y += 6.0;
    }

    // 底部状态行
    let footer_y = y + height - 24.0;
    scene.hline(
        x + pad,
        x + width - pad,
        footer_y - 8.0,
        palette.sidebar_border,
    );
    scene.push(Node::text(
        "↑↓ 选择 · Enter 打开 · Esc 关闭".to_owned(),
        x + pad,
        footer_y,
        11.0,
        palette.status_bar_text,
    ));
    scene.push(
        Node::text(
            crate::labels::search_hits(3),
            x + width - pad,
            footer_y,
            11.0,
            palette.status_bar_text,
        )
        .align(Align::Right),
    );
}

// ------------------------------------------------------------------ 图谱

/// 关系图谱覆盖层。
pub fn graph_overlay(scene: &mut Scene, palette: &Palette) {
    scene.push(Node::rect(0.0, 0.0, WINDOW_W, WINDOW_H).fill(palette.graph_backdrop));
    // 顶栏
    scene.push(Node::rect(0.0, 0.0, WINDOW_W, 40.0).fill(palette.graph_toolbar_bg));
    scene.hline(0.0, WINDOW_W, 40.0, palette.sidebar_border);
    scene.push(Node::text(
        crate::labels::graph_title(),
        16.0,
        12.0,
        13.0,
        palette.text,
    ));
    segmented(
        scene,
        74.0,
        8.0,
        &[
            &crate::labels::graph_scope_full(),
            &crate::labels::graph_scope_local(),
        ],
        0,
        palette,
    );
    input(scene, 236.0, 8.0, 168.0, 24.0, "搜索节点…", true, palette);
    button(
        scene,
        WINDOW_W - 132.0,
        8.0,
        52.0,
        24.0,
        &crate::labels::graph_reset(),
        false,
        palette,
    );
    button(
        scene,
        WINDOW_W - 72.0,
        8.0,
        56.0,
        24.0,
        &crate::labels::graph_close(),
        false,
        palette,
    );

    // 筛选行
    scene.push(Node::rect(0.0, 41.0, WINDOW_W, 32.0).fill(palette.surface_muted));
    scene.hline(0.0, WINDOW_W, 72.0, palette.sidebar_border);
    let chips = [
        crate::labels::graph_filter_all(),
        "文件夹".to_owned(),
        "标签".to_owned(),
        crate::labels::graph_filter_unresolved(),
        crate::labels::graph_filter_arrows(),
    ];
    let mut chip_x = 16.0;
    for (index, chip) in chips.iter().enumerate() {
        let chip_w = text::measure(chip, 12.0, Weight::Normal) + 20.0;
        scene.push(
            Node::rounded(chip_x, 47.0, chip_w, 20.0, 10.0)
                .fill(if index == 0 {
                    palette.accent
                } else {
                    palette.surface
                })
                .stroke(palette.sidebar_border, 1.0),
        );
        scene.push(
            Node::text(
                chip.clone(),
                chip_x + chip_w / 2.0,
                51.0,
                12.0,
                if index == 0 {
                    palette.on_accent
                } else {
                    palette.text
                },
            )
            .align(Align::Center),
        );
        chip_x += chip_w + 8.0;
    }

    // 图：节点 + 边
    let nodes = [
        (crate::screens::DEMO_TITLE, 512.0, 320.0, true),
        (crate::screens::DEMO_FOLDER_TITLE, 300.0, 440.0, false),
        (crate::screens::DEMO_SECOND_TITLE, 700.0, 440.0, false),
        ("读书笔记", 760.0, 250.0, false),
        ("项目计划", 300.0, 250.0, false),
    ];
    let edges = [(0usize, 1usize), (0, 2), (0, 3), (0, 4), (1, 2)];
    for (from, to) in edges {
        let (_, x1, y1, _) = nodes[from];
        let (_, x2, y2, _) = nodes[to];
        scene.push(Node::line(x1, y1, x2, y2).stroke(
            if from == 0 || to == 0 {
                palette.graph_edge_active
            } else {
                palette.graph_edge
            },
            1.5,
        ));
    }
    for (title, x, y, active) in nodes {
        let w = 116.0;
        let h = 28.0;
        scene.push(
            Node::rounded(x - w / 2.0, y - h / 2.0, w, h, 6.0)
                .fill(if active {
                    palette.graph_node_active_bg
                } else {
                    palette.graph_node_bg
                })
                .stroke(
                    if active {
                        palette.graph_node_border
                    } else {
                        palette.graph_node_dim_border
                    },
                    1.5,
                ),
        );
        scene.push(
            Node::text(
                text::truncate(title, w - 12.0, 11.0, Weight::Normal),
                x,
                y - 6.0,
                11.0,
                if active {
                    palette.graph_node_active_text
                } else {
                    palette.graph_label_text
                },
            )
            .align(Align::Center),
        );
    }
    scene.push(Node::text(
        "滚轮缩放 · 拖动平移 · 单击打开笔记".to_owned(),
        16.0,
        WINDOW_H - 30.0,
        11.0,
        palette.status_bar_text,
    ));
}

// ------------------------------------------------------------------ 设置页

/// 设置页左侧分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    /// 外观。
    Appearance,
    /// 同步。
    Sync,
}

/// 设置页外壳：遮罩 + 760×656 面板 + 标题 + 分类导航，返回内容区起点。
fn settings_shell(
    scene: &mut Scene,
    palette: &Palette,
    section: SettingsSection,
) -> (f32, f32, f32, f32) {
    scene.push(Node::rect(0.0, 0.0, WINDOW_W, WINDOW_H).fill(palette.overlay_scrim));
    let width = 760.0;
    let height = (WINDOW_H - 112.0).clamp(240.0, 900.0);
    let x = (WINDOW_W - width) / 2.0;
    let y = 56.0;
    panel(scene, x, y, width, height, 6.0, palette);

    scene.push(Node::text(
        crate::labels::settings_title(),
        x + 14.0,
        y + 12.0,
        20.0,
        palette.text,
    ));
    scene.push(icon(
        Icon::Close,
        x + width - 32.0,
        y + 18.0,
        14.0,
        palette.status_bar_text,
    ));
    scene.hline(x, x + width, y + 48.0, palette.sidebar_border);

    let nav_w = 152.0;
    scene.push(Node::rect(x, y + 49.0, nav_w, height - 49.0).fill(palette.surface));
    scene.vline(x + nav_w, y + 49.0, y + height, palette.sidebar_border);
    let sections = [
        (
            crate::labels::settings_appearance(),
            SettingsSection::Appearance,
        ),
        (
            crate::labels::settings_language(),
            SettingsSection::Appearance,
        ),
        (
            crate::labels::settings_shortcuts(),
            SettingsSection::Appearance,
        ),
        (crate::labels::settings_sync(), SettingsSection::Sync),
        (crate::labels::settings_trash(), SettingsSection::Appearance),
        (crate::labels::settings_about(), SettingsSection::Appearance),
    ];
    let active_index = match section {
        SettingsSection::Appearance => 0,
        SettingsSection::Sync => 3,
    };
    let mut nav_y = y + 57.0;
    for (index, (label, _)) in sections.iter().enumerate() {
        if index == active_index {
            scene.push(
                Node::rounded(x + 8.0, nav_y, nav_w - 16.0, 26.0, 4.0)
                    .fill(palette.sidebar_selected_bg),
            );
        }
        scene.push(Node::text(
            label.clone(),
            x + 16.0,
            nav_y + 7.0,
            12.0,
            if index == active_index {
                palette.link
            } else {
                palette.text
            },
        ));
        nav_y += 30.0;
    }

    let content_x = x + nav_w + 12.0;
    let content_w = width - nav_w - 24.0;
    (content_x, y + 62.0, content_w, y + height)
}

/// 设置页（外观分类）。
pub fn settings_overlay(scene: &mut Scene, palette: &Palette) {
    let (content_x, content_y, content_w, panel_bottom) =
        settings_shell(scene, palette, SettingsSection::Appearance);
    scene.push(Node::text(
        crate::labels::settings_appearance(),
        content_x,
        content_y,
        13.0,
        palette.text,
    ));
    setting_row(
        scene,
        content_x,
        content_y + 34.0,
        content_w,
        "主题",
        "跟随系统时按操作系统的浅色/深色自动切换",
        palette,
    );
    segmented(
        scene,
        content_x,
        content_y + 52.0,
        &["浅色", "深色", "跟随系统"],
        2,
        palette,
    );
    setting_row(
        scene,
        content_x,
        content_y + 118.0,
        content_w,
        "编辑器字体",
        "Microsoft YaHei UI · 15px / 行高 22px",
        palette,
    );
    setting_row(
        scene,
        content_x,
        content_y + 188.0,
        content_w,
        "显示侧栏",
        "关闭后只保留最左侧图标栏",
        palette,
    );
    toggle(
        scene,
        content_x + content_w - 36.0,
        content_y + 192.0,
        true,
        palette,
    );
    scene.push(Node::text(
        format!("版本 {}", env!("CARGO_PKG_VERSION")),
        content_x,
        panel_bottom - 28.0,
        11.0,
        palette.status_bar_text,
    ));
}

/// 设置页（同步分类）：relay、设备列表、安全指纹。
pub fn settings_sync_overlay(scene: &mut Scene, palette: &Palette) {
    let (content_x, content_y, content_w, panel_bottom) =
        settings_shell(scene, palette, SettingsSection::Sync);
    scene.push(Node::text(
        crate::labels::settings_sync(),
        content_x,
        content_y,
        13.0,
        palette.text,
    ));

    // Relay 地址
    scene.push(Node::text(
        "Relay 地址".to_owned(),
        content_x,
        content_y + 26.0,
        11.0,
        palette.status_bar_text,
    ));
    scene.push(
        Node::rounded(content_x, content_y + 42.0, content_w, 28.0, 4.0)
            .fill(palette.input_bg)
            .stroke(palette.input_border, 1.0),
    );
    // 演示数据一律用 RFC 2606 的 `example.com`：手册会随仓库公开，
    // **禁止**把真实部署地址、vault id、指纹写进图里。
    scene.push(
        Node::text(
            "https://relay.example.com".to_owned(),
            content_x + 8.0,
            content_y + 48.0,
            12.0,
            palette.text,
        )
        .mono(),
    );

    // 设备
    scene.push(Node::text(
        "已授权设备".to_owned(),
        content_x,
        content_y + 86.0,
        12.0,
        palette.text,
    ));
    let devices = [
        ("我的 Windows 台式机", "本机 · 刚刚同步", true),
        ("笔记本", "3 分钟前", false),
    ];
    let mut row_y = content_y + 106.0;
    for (name, meta, local) in devices {
        scene.push(
            Node::rounded(content_x, row_y, content_w, 46.0, 6.0)
                .fill(palette.surface_muted)
                .stroke(palette.sidebar_border, 1.0),
        );
        scene.push(icon(
            Icon::PanelLeft,
            content_x + 12.0,
            row_y + 15.0,
            16.0,
            palette.status_bar_text,
        ));
        scene.push(Node::text(
            name.to_owned(),
            content_x + 36.0,
            row_y + 7.0,
            12.0,
            palette.text,
        ));
        scene.push(Node::text(
            meta.to_owned(),
            content_x + 36.0,
            row_y + 25.0,
            11.0,
            palette.status_bar_text,
        ));
        if local {
            scene.push(
                Node::rounded(content_x + content_w - 56.0, row_y + 14.0, 44.0, 20.0, 10.0)
                    .fill(palette.selection_bg),
            );
            scene.push(
                Node::text(
                    "本机".to_owned(),
                    content_x + content_w - 34.0,
                    row_y + 18.0,
                    11.0,
                    palette.accent,
                )
                .align(Align::Center),
            );
        } else {
            button(
                scene,
                content_x + content_w - 84.0,
                row_y + 11.0,
                72.0,
                24.0,
                "移除设备…",
                false,
                palette,
            );
        }
        row_y += 54.0;
    }

    button(
        scene,
        content_x,
        row_y + 10.0,
        96.0,
        26.0,
        "邀请设备…",
        true,
        palette,
    );
    button(
        scene,
        content_x + 108.0,
        row_y + 10.0,
        96.0,
        26.0,
        "同步日志…",
        false,
        palette,
    );

    // 安全指纹
    scene.push(Node::text(
        "安全指纹".to_owned(),
        content_x,
        row_y + 54.0,
        11.0,
        palette.status_bar_text,
    ));
    scene.push(
        Node::text(
            "•••• •••• •••• 8A04".to_owned(),
            content_x,
            row_y + 72.0,
            13.0,
            palette.text,
        )
        .mono(),
    );
    scene.push(Node::text(
        format!(
            "版本 {} · 端到端加密 · relay 只见密文",
            env!("CARGO_PKG_VERSION")
        ),
        content_x,
        panel_bottom - 28.0,
        11.0,
        palette.status_bar_text,
    ));
}

// ------------------------------------------------------------------ 回收站

/// 回收站面板。
pub fn trash_overlay(scene: &mut Scene, palette: &Palette) {
    scene.push(Node::rect(0.0, 0.0, WINDOW_W, WINDOW_H).fill(palette.overlay_scrim));
    let width = 560.0;
    let height = 340.0;
    let x = (WINDOW_W - width) / 2.0;
    let y = (WINDOW_H - height) / 2.0;
    panel(scene, x, y, width, height, 6.0, palette);
    scene.push(Node::text(
        crate::labels::trash_title(),
        x + 16.0,
        y + 14.0,
        14.0,
        palette.text,
    ));
    scene.push(icon(
        Icon::Close,
        x + width - 30.0,
        y + 16.0,
        14.0,
        palette.status_bar_text,
    ));
    scene.hline(x, x + width, y + 40.0, palette.sidebar_border);

    let rows = [("草稿 · 未命名笔记", "3 天前"), ("旧版说明", "5 天前")];
    let mut row_y = y + 56.0;
    for (title, age) in rows {
        scene.push(
            Node::rounded(x + 8.0, row_y - 4.0, width - 16.0, 44.0, 4.0)
                .fill(palette.surface_muted),
        );
        scene.push(Node::text(
            title.to_owned(),
            x + 20.0,
            row_y + 3.0,
            13.0,
            palette.text,
        ));
        scene.push(Node::text(
            format!("删除于 {age}"),
            x + 20.0,
            row_y + 21.0,
            11.0,
            palette.status_bar_text,
        ));
        button(
            scene,
            x + width - 148.0,
            row_y + 8.0,
            52.0,
            24.0,
            &crate::labels::trash_restore(),
            false,
            palette,
        );
        button(
            scene,
            x + width - 88.0,
            row_y + 8.0,
            72.0,
            24.0,
            &crate::labels::trash_purge(),
            false,
            palette,
        );
        row_y += 52.0;
    }
}
