//! 设计 token：调色板与版式度量。
//!
//! ## 为什么在这里抄一份
//!
//! `crates/guide` **不能依赖 `menghunote-app`**：app 的契约测试要反过来依赖本 crate
//! 来锁数值，两者互相依赖会成环。所以这里保留一份**镜像**，并由
//! `crates/app/tests/guide_contract.rs` 在真实主题/真实布局上逐项比对：
//!
//! - 颜色：`Palette::token(name)` 与 `theme::light_theme()/dark_theme().token(name)` 逐色相等；
//! - 版式：`Metrics` 的每个字段与真实界面 `debug_bounds` 量到的尺寸一致；
//! - 文案：界面文字一律走 `menghunote_i18n::t(key)`，不抄字符串。
//!
//! 任何一项漂移都会让那个测试变红，提示"界面改了，重新生成手册"。

use crate::color::Color;
use std::fmt;

/// 定义一个调色板结构体 + 按名字查颜色的反射表。
macro_rules! palette {
    ($( $field:ident ),* $(,)?) => {
        /// 一套完整配色（浅色或深色）。
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Palette {
            $(
                #[doc = concat!("`", stringify!($field), "` token。")]
                pub $field: Color,
            )*
        }

        impl Palette {
            /// 全部 token 名（与 app 的 `Theme::TOKEN_NAMES` 同一套命名）。
            pub const TOKEN_NAMES: &'static [&'static str] = &[ $( stringify!($field) ),* ];

            /// 按名字取颜色；未收录的 token 返回 `None`。
            #[must_use]
            pub fn token(&self, name: &str) -> Option<Color> {
                match name {
                    $( stringify!($field) => Some(self.$field), )*
                    _ => None,
                }
            }
        }
    };
}

palette! {
    window_bg,
    surface,
    surface_muted,
    text,
    text_muted,
    text_disabled,
    border,
    accent,
    on_accent,
    selection_bg,
    caret,
    hover_bg,
    focus_ring,
    danger,
    warning,
    success,
    info,
    editor_bg,
    editor_text,
    code_bg,
    link,
    quote_border,
    quote_text,
    status_bar_bg,
    status_bar_text,
    sidebar_bg,
    sidebar_border,
    sidebar_selected_bg,
    input_bg,
    input_border,
    search_highlight_bg,
    search_highlight_text,
    search_progress_track,
    search_progress_fill,
    search_group_selected,
    task_box_bg,
    task_box_border,
    task_box_checked_bg,
    task_box_checked_border,
    task_box_check,
    object_placeholder_bg,
    object_placeholder_border,
    object_label_color,
    object_selected_border,
    object_toolbar_bg,
    object_toolbar_border,
    object_toolbar_text,
    table_border,
    table_bg,
    table_header_bg,
    table_cell_selected_bg,
    table_cell_selected_border,
    table_actions_bg,
    table_actions_border,
    table_actions_text,
    graph_backdrop,
    graph_toolbar_bg,
    graph_node_bg,
    graph_node_border,
    graph_node_active_bg,
    graph_node_active_text,
    graph_node_dim_bg,
    graph_node_dim_border,
    graph_label_text,
    graph_edge,
    graph_edge_active,
    graph_edge_dim,
    mermaid_placeholder_bg,
    mermaid_placeholder_text,
    mermaid_error,
    overlay_scrim,
    overlay_scrim_soft,
    syntax_keyword,
    syntax_string,
    syntax_comment,
    syntax_number,
    syntax_type,
    syntax_function,
    syntax_operator,
    syntax_punctuation,
    syntax_attribute,
    syntax_variable,
}

/// 简写：`0xRRGGBB` → 不透明颜色（只在下面的常量表里用）。
const fn c(hex: u32) -> Color {
    Color::rgb(hex)
}

/// 简写：`0xRRGGBBAA` → 带透明度的颜色。
const fn a(hex: u32) -> Color {
    Color::rgba(hex)
}

/// 内置浅色主题（与 `crates/app/src/theme.rs` 的 `light_theme()` 逐色相等）。
pub const LIGHT: Palette = Palette {
    window_bg: c(0xff_ff_ff),
    surface: c(0xff_ff_ff),
    surface_muted: c(0xf6_f8_fa),
    text: c(0x1f_23_28),
    text_muted: c(0x59_63_6e),
    text_disabled: c(0x8c_95_9f),
    border: c(0xd0_d7_de),
    accent: c(0x09_69_da),
    on_accent: c(0xff_ff_ff),
    selection_bg: c(0xcf_e4_fd),
    caret: c(0x09_69_da),
    hover_bg: c(0xea_ee_f6),
    focus_ring: c(0x09_69_da),
    danger: c(0xcf_22_2e),
    warning: c(0xb3_59_00),
    success: c(0x1a_7f_37),
    info: c(0x09_69_da),
    editor_bg: c(0xff_ff_ff),
    editor_text: c(0x1f_23_28),
    code_bg: c(0xef_f1_f3),
    link: c(0x09_69_da),
    quote_border: c(0xc4_c9_d0),
    quote_text: c(0x57_60_6a),
    status_bar_bg: c(0xf6_f8_fa),
    status_bar_text: c(0x59_63_6e),
    sidebar_bg: c(0xf6_f8_fa),
    sidebar_border: c(0xd0_d7_de),
    sidebar_selected_bg: c(0xea_ee_f6),
    input_bg: c(0xff_ff_ff),
    input_border: c(0x57_60_6a),
    search_highlight_bg: c(0xff_f1_b8),
    search_highlight_text: c(0x24_29_2f),
    search_progress_track: c(0xe6_e9_ed),
    search_progress_fill: c(0x7a_a7_e8),
    search_group_selected: c(0xe8_f0_fb),
    task_box_bg: c(0xff_ff_ff),
    task_box_border: c(0x8c_95_9f),
    task_box_checked_bg: c(0x09_69_da),
    task_box_checked_border: c(0x09_69_da),
    task_box_check: c(0xff_ff_ff),
    object_placeholder_bg: c(0xf3_f4_f6),
    object_placeholder_border: c(0xd0_d7_de),
    object_label_color: c(0x59_63_6e),
    object_selected_border: c(0x09_69_da),
    object_toolbar_bg: c(0xff_ff_ff),
    object_toolbar_border: c(0xd0_d7_de),
    object_toolbar_text: c(0x1f_23_28),
    table_border: c(0xd0_d7_de),
    table_bg: c(0xff_ff_ff),
    table_header_bg: c(0xf6_f8_fa),
    table_cell_selected_bg: c(0xdb_ea_fe),
    table_cell_selected_border: c(0x09_69_da),
    table_actions_bg: c(0xff_ff_ff),
    table_actions_border: c(0xd0_d7_de),
    table_actions_text: c(0x1f_23_28),
    graph_backdrop: a(0xf6_f8_fa_f7),
    graph_toolbar_bg: c(0xff_ff_ff),
    graph_node_bg: c(0xdb_ea_fe),
    graph_node_border: c(0x09_69_da),
    graph_node_active_bg: c(0x09_69_da),
    graph_node_active_text: c(0xff_ff_ff),
    graph_node_dim_bg: c(0xf0_f3_f6),
    graph_node_dim_border: c(0xd0_d7_de),
    graph_label_text: c(0x1f_23_28),
    graph_edge: c(0xc3_cc_d6),
    graph_edge_active: c(0x09_69_da),
    graph_edge_dim: c(0xe4_e8_ec),
    mermaid_placeholder_bg: c(0xf3_f4_f6),
    mermaid_placeholder_text: c(0x59_63_6e),
    mermaid_error: c(0xcf_22_2e),
    overlay_scrim: a(0x00_00_00_26),
    overlay_scrim_soft: a(0x00_00_00_1a),
    syntax_keyword: c(0xcf_22_2e),
    syntax_string: c(0x0a_30_69),
    syntax_comment: c(0x6e_77_81),
    syntax_number: c(0x05_50_ae),
    syntax_type: c(0x95_38_00),
    syntax_function: c(0x82_50_df),
    syntax_operator: c(0x24_29_2f),
    syntax_punctuation: c(0x57_60_6a),
    syntax_attribute: c(0x11_63_29),
    syntax_variable: c(0x24_29_2f),
};

/// 内置深色主题（与 `crates/app/src/theme.rs` 的 `dark_theme()` 逐色相等）。
pub const DARK: Palette = Palette {
    window_bg: c(0x0d_11_17),
    surface: c(0x16_1b_22),
    surface_muted: c(0x0d_11_17),
    text: c(0xe6_ed_f3),
    text_muted: c(0x8b_94_9e),
    text_disabled: c(0x6e_76_81),
    border: c(0x6e_76_81),
    accent: c(0x58_a6_ff),
    on_accent: c(0x0d_11_17),
    selection_bg: c(0x26_4f_78),
    caret: c(0x58_a6_ff),
    hover_bg: c(0x21_26_2d),
    focus_ring: c(0x58_a6_ff),
    danger: c(0xff_7b_72),
    warning: c(0xd2_99_22),
    success: c(0x3f_b9_50),
    info: c(0x58_a6_ff),
    editor_bg: c(0x0d_11_17),
    editor_text: c(0xe6_ed_f3),
    code_bg: c(0x16_1b_22),
    link: c(0x58_a6_ff),
    quote_border: c(0x6e_76_81),
    quote_text: c(0x8b_94_9e),
    status_bar_bg: c(0x0d_11_17),
    status_bar_text: c(0x8b_94_9e),
    sidebar_bg: c(0x0d_11_17),
    sidebar_border: c(0x6e_76_81),
    sidebar_selected_bg: c(0x21_26_2d),
    input_bg: c(0x16_1b_22),
    input_border: c(0x8b_94_9e),
    search_highlight_bg: c(0x5c_4b_00),
    search_highlight_text: c(0xff_f8_c5),
    search_progress_track: c(0x21_26_2d),
    search_progress_fill: c(0x1f_6f_eb),
    search_group_selected: c(0x1c_2b_3a),
    task_box_bg: c(0x16_1b_22),
    task_box_border: c(0x6e_76_81),
    task_box_checked_bg: c(0x58_a6_ff),
    task_box_checked_border: c(0x58_a6_ff),
    task_box_check: c(0x0d_11_17),
    object_placeholder_bg: c(0x1c_21_28),
    object_placeholder_border: c(0x6e_76_81),
    object_label_color: c(0x8b_94_9e),
    object_selected_border: c(0x58_a6_ff),
    object_toolbar_bg: c(0x16_1b_22),
    object_toolbar_border: c(0x6e_76_81),
    object_toolbar_text: c(0xe6_ed_f3),
    table_border: c(0x6e_76_81),
    table_bg: c(0x16_1b_22),
    table_header_bg: c(0x1c_21_28),
    table_cell_selected_bg: c(0x1f_3a_5f),
    table_cell_selected_border: c(0x58_a6_ff),
    table_actions_bg: c(0x16_1b_22),
    table_actions_border: c(0x6e_76_81),
    table_actions_text: c(0xe6_ed_f3),
    graph_backdrop: a(0x0d_11_17_f7),
    graph_toolbar_bg: c(0x16_1b_22),
    graph_node_bg: c(0x1f_3a_5f),
    graph_node_border: c(0x58_a6_ff),
    graph_node_active_bg: c(0x58_a6_ff),
    graph_node_active_text: c(0x0d_11_17),
    graph_node_dim_bg: c(0x16_1b_22),
    graph_node_dim_border: c(0x30_36_3d),
    graph_label_text: c(0xe6_ed_f3),
    graph_edge: c(0x6e_76_81),
    graph_edge_active: c(0x58_a6_ff),
    graph_edge_dim: c(0x30_36_3d),
    mermaid_placeholder_bg: c(0x1c_21_28),
    mermaid_placeholder_text: c(0x8b_94_9e),
    mermaid_error: c(0xff_7b_72),
    overlay_scrim: a(0x00_00_00_66),
    overlay_scrim_soft: a(0x00_00_00_44),
    syntax_keyword: c(0xff_7b_72),
    syntax_string: c(0xa5_d6_ff),
    syntax_comment: c(0x8b_94_9e),
    syntax_number: c(0x79_c0_ff),
    syntax_type: c(0xff_a6_57),
    syntax_function: c(0xd2_a8_ff),
    syntax_operator: c(0xff_7b_72),
    syntax_punctuation: c(0x8b_94_9e),
    syntax_attribute: c(0x7e_e7_87),
    syntax_variable: c(0xc9_d1_d9),
};

/// 主题选择。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeKind {
    /// 浅色。
    #[default]
    Light,
    /// 深色。
    Dark,
}

impl ThemeKind {
    /// 稳定字符串（命令行/文件名用）。
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// 解析 `light` / `dark`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    /// 页边底色（手册插图四周的留白，比窗口底色略深一档）。
    #[must_use]
    pub fn page_bg(self) -> Color {
        match self {
            Self::Light => Color::rgb(0xf2_f4_f7),
            Self::Dark => Color::rgb(0x06_08_0b),
        }
    }

    /// 取调色板。
    #[must_use]
    pub fn palette(self) -> &'static Palette {
        match self {
            Self::Light => &LIGHT,
            Self::Dark => &DARK,
        }
    }
}

impl fmt::Display for ThemeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 版式度量。
///
/// 数值来自真实界面代码（`crates/app/src/shell.rs` 的布局常量、
/// `crates/app/src/editor/theme.rs` 的排版常量、`crates/app/src/main.rs` 的默认窗口），
/// 由 `guide_contract` 测试用真实 headless 布局复核。
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    /// 默认窗口逻辑宽（`initial_window_bounds` 的 preferred 宽）。
    pub window_w: f32,
    /// 默认窗口逻辑高。
    pub window_h: f32,
    /// 最左侧图标栏宽（`RIBBON_WIDTH`）。
    pub ribbon_w: f32,
    /// 图标栏按钮边长（`RIBBON_BUTTON_SIZE`）。
    pub ribbon_button: f32,
    /// 图标栏图标边长（`RIBBON_ICON_SIZE`）。
    pub ribbon_icon: f32,
    /// 侧栏宽（`SIDEBAR_WIDTH`）。
    pub sidebar_w: f32,
    /// 侧栏标题行高（`render_sidebar` 的 28px）。
    pub sidebar_header_h: f32,
    /// 侧栏行高（`ROW_HEIGHT`）。
    pub row_h: f32,
    /// 侧栏动作行按钮高（`render_sidebar` 的 22px）。
    pub sidebar_action_h: f32,
    /// 笔记头总高（8 + 28 + 48 + 8 + 1）。
    pub note_header_h: f32,
    /// 笔记头导航行高。
    pub note_nav_h: f32,
    /// 笔记头标题行高。
    pub note_title_h: f32,
    /// 左下动作行高（`5 + 5 + 19.4 + 2`）。
    pub bottom_actions_h: f32,
    /// 侧栏每层缩进（`INDENT_PER_DEPTH`）。
    pub indent: f32,
    /// 底栏高（`STATUS_BAR_HEIGHT`）。
    pub status_bar_h: f32,
    /// 右键菜单宽（`MENU_WIDTH`）。
    pub menu_w: f32,
    /// 菜单项高（`MENU_ITEM_HEIGHT`）。
    pub menu_item_h: f32,
    /// 菜单分组标题高（`MENU_HEADER_HEIGHT`）。
    pub menu_header_h: f32,
    /// 紧凑模式顶栏高（`COMPACT_TOP_BAR_HEIGHT`）。
    pub compact_top_bar_h: f32,
    /// 正文/UI 字号（`editor::theme::FONT_SIZE`）。
    pub font_size: f32,
    /// 正文行高（`editor::theme::DEFAULT_LINE_HEIGHT`）。
    pub line_height: f32,
    /// 正文左右内边距（`editor::theme::PAD_X`）。
    pub pad_x: f32,
    /// 正文顶部内边距（`editor::theme::PAD_Y`）。
    pub pad_y: f32,
    /// 列表每层缩进（`LIST_INDENT_PER_LEVEL`）。
    pub list_indent: f32,
    /// 引用每层缩进（`QUOTE_INDENT_PER_LEVEL`）。
    pub quote_indent: f32,
    /// 引用左侧竖条宽（`QUOTE_BAR_WIDTH`）。
    pub quote_bar_w: f32,
    /// 竖条与文字间距（`QUOTE_BAR_GAP`）。
    pub quote_bar_gap: f32,
    /// 任务复选框最大边长（`TASK_BOX_MAX_SIZE`）。
    pub task_box: f32,
    /// 任务复选框圆角（`TASK_BOX_RADIUS`）。
    pub task_box_radius: f32,
    /// 代码块圆角（`CODE_BLOCK_CORNER_RADIUS`）。
    pub code_radius: f32,
    /// 表格表头行高（`TABLE_HEADER_HEIGHT`）。
    pub table_header_h: f32,
    /// 表格数据行高（`TABLE_ROW_HEIGHT`）。
    pub table_row_h: f32,
    /// 表格单元格字号（`TABLE_FONT_SIZE`）。
    pub table_font_size: f32,
    /// 表格单元格左右内边距（`TABLE_CELL_PAD_X`）。
    pub table_cell_pad_x: f32,
    /// 表格边框宽（`TABLE_BORDER_WIDTH`）。
    pub table_border_w: f32,
    /// 图片/占位框上下内边距（`OBJECT_PADDING`）。
    pub object_padding: f32,
    /// 对象占位框高度（`OBJECT_PLACEHOLDER_HEIGHT`）。
    pub object_placeholder_h: f32,
    /// 占位文案字号（`OBJECT_LABEL_FONT_SIZE`）。
    pub object_label_size: f32,
    /// 对象圆角（`OBJECT_CORNER_RADIUS`）。
    pub object_radius: f32,
    /// 悬浮工具条高（`OBJECT_TOOLBAR_HEIGHT`）。
    pub object_toolbar_h: f32,
    /// 悬浮工具条按钮宽（`OBJECT_TOOLBAR_BUTTON_WIDTH`）。
    pub object_toolbar_button_w: f32,
    /// 图谱顶栏高（`GRAPH_HEADER_HEIGHT`）。
    pub graph_header_h: f32,
    /// 图谱筛选行高（`GRAPH_FILTER_HEIGHT`）。
    pub graph_filter_h: f32,
    /// 图谱节点框宽（`GRAPH_NODE_BOX_WIDTH`）。
    pub graph_node_w: f32,
    /// 图谱搜索框宽（`GRAPH_SEARCH_WIDTH`）。
    pub graph_search_w: f32,
}

/// 全局度量常量。
pub const METRICS: Metrics = Metrics {
    window_w: 1024.0,
    window_h: 768.0,
    ribbon_w: 44.0,
    ribbon_button: 30.0,
    ribbon_icon: 18.0,
    sidebar_w: 220.0,
    sidebar_header_h: 28.0,
    row_h: 24.0,
    sidebar_action_h: 22.0,
    note_header_h: 93.0,
    note_nav_h: 28.0,
    note_title_h: 48.0,
    bottom_actions_h: 31.0,
    indent: 16.0,
    status_bar_h: 24.0,
    menu_w: 148.0,
    menu_item_h: 26.0,
    menu_header_h: 24.0,
    compact_top_bar_h: 36.0,
    font_size: 15.0,
    line_height: 22.0,
    pad_x: 14.0,
    pad_y: 8.0,
    list_indent: 24.0,
    quote_indent: 16.0,
    quote_bar_w: 3.0,
    quote_bar_gap: 6.0,
    task_box: 15.0,
    task_box_radius: 3.0,
    code_radius: 4.0,
    table_header_h: 28.0,
    table_row_h: 26.0,
    table_font_size: 13.0,
    table_cell_pad_x: 8.0,
    table_border_w: 1.0,
    object_padding: 6.0,
    object_placeholder_h: 34.0,
    object_label_size: 12.0,
    object_radius: 4.0,
    object_toolbar_h: 28.0,
    object_toolbar_button_w: 28.0,
    graph_header_h: 40.0,
    graph_filter_h: 32.0,
    graph_node_w: 116.0,
    graph_search_w: 168.0,
};

#[cfg(test)]
mod tests {
    use super::{DARK, LIGHT};

    #[test]
    fn token_lookup_covers_every_declared_name() {
        for (palette, label) in [(&LIGHT, "light"), (&DARK, "dark")] {
            for name in super::Palette::TOKEN_NAMES {
                assert!(
                    palette.token(name).is_some(),
                    "{label} 调色板缺少 token {name}"
                );
            }
            assert!(palette.token("not_a_token").is_none());
        }
    }

    #[test]
    fn light_and_dark_are_not_accidentally_identical() {
        assert_ne!(LIGHT.window_bg, DARK.window_bg);
        assert_ne!(LIGHT.text, DARK.text);
    }
}
