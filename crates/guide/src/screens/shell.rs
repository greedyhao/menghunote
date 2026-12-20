//! 主界面（窗口壳）构建器：ribbon + 侧栏 + 笔记头 + 正文 + 底栏。
//!
//! 所有尺寸都来自真实界面（见 [`crate::tokens::METRICS`] 的注释），布局顺序与
//! `crates/app/src/shell.rs` / `onboarding/app_root.rs` 一致：
//!
//! ```text
//! ┌────┬──────────┬──────────────────────────────┐
//! │    │ 笔记 3 排序│ ← → 目录/笔记                │ 28
//! │ 图 ├──────────┤                              │
//! │ 标 │＋笔记 ＋文件夹＋数据库 导出│  标题（28px）      │ 31
//! │ 栏 ├──────────┤ ──────────────────────────── │ 48+16
//! │ 44 │ 树行 24px │ 正文（15/22）                 │
//! │    │          │                              │
//! │    │ 库切换 ⚙  │                              │
//! ├────┴──────────┴──────────────────────────────┤
//! │ 底栏 24                                        │
//! └───────────────────────────────────────────────┘
//! ```

use crate::annotate;
use crate::icons::{icon, Icon};
use crate::scene::{Align, Node, Scene};
use crate::screens::document::{self, Line};
use crate::text::{self, Weight};
use crate::tokens::{Palette, METRICS};

/// 窗口逻辑宽（`main.rs` 的 `initial_window_bounds` 首选宽）。
pub const WINDOW_W: f32 = 1024.0;
/// 窗口逻辑高。
pub const WINDOW_H: f32 = 768.0;
/// 底栏高。
pub const STATUS_H: f32 = 24.0;
/// 最左图标栏宽。
pub const RIBBON_W: f32 = 44.0;
/// 侧栏左边界。
pub const SIDEBAR_X: f32 = RIBBON_W;
/// 侧栏宽。
pub const SIDEBAR_W: f32 = 220.0;
/// 编辑区左边界。
pub const EDITOR_X: f32 = SIDEBAR_X + SIDEBAR_W;
/// 编辑区宽。
pub const EDITOR_W: f32 = WINDOW_W - EDITOR_X;
/// 侧栏标题行高。
pub const SIDEBAR_HEADER_H: f32 = 28.0;
/// 侧栏动作行高（22 内容 + 上下 4 + 1 边框）。
pub const SIDEBAR_ACTIONS_H: f32 = 31.0;
/// 树行高。
pub const ROW_H: f32 = 24.0;
/// 笔记头：上内边距。
pub const NOTE_HEADER_PAD: f32 = 8.0;
/// 笔记头：导航行高。
pub const NOTE_NAV_H: f32 = 28.0;
/// 笔记头：标题行高。
pub const NOTE_TITLE_H: f32 = 48.0;
/// 笔记头总高（8 + 28 + 48 + 8 + 1）。
pub const NOTE_HEADER_H: f32 = NOTE_HEADER_PAD * 2.0 + NOTE_NAV_H + NOTE_TITLE_H + 1.0;
/// 底部动作行距窗口底边。
pub const BOTTOM_ACTIONS_BOTTOM: f32 = 30.0;
/// 底部动作行高（`py 5 + 文本行盒 19.4 + 边框 2`）。
pub const BOTTOM_ACTIONS_H: f32 = 31.0;
/// 底部动作行宽（`VAULT_SIDEBAR_ACTION_WIDTH`）。
pub const BOTTOM_ACTIONS_W: f32 = 196.0;
/// 「设置」按钮宽（`SETTINGS_ENTRY_WIDTH`）。
pub const SETTINGS_BUTTON_W: f32 = 64.0;
/// 底部动作行间距（`BOTTOM_ACTIONS_GAP`）。
pub const BOTTOM_ACTIONS_GAP: f32 = 6.0;

/// 侧栏行的视觉状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowState {
    /// 普通。
    #[default]
    Normal,
    /// 鼠标悬停。
    Hover,
    /// 当前打开的笔记（蓝底）。
    Selected,
    /// 多选里的其它行（浅底）。
    Multi,
}

/// 侧栏一行。
#[derive(Clone, Debug)]
pub struct SidebarRow {
    /// 标题。
    pub title: String,
    /// 缩进层级。
    pub depth: usize,
    /// 是否文件夹。
    pub folder: bool,
    /// 文件夹是否展开。
    pub open: bool,
    /// 视觉状态。
    pub state: RowState,
}

impl SidebarRow {
    /// 笔记行。
    #[must_use]
    pub fn note(title: impl Into<String>, depth: usize) -> Self {
        Self {
            title: title.into(),
            depth,
            folder: false,
            open: true,
            state: RowState::Normal,
        }
    }

    /// 文件夹行。
    #[must_use]
    pub fn folder(title: impl Into<String>, depth: usize, open: bool) -> Self {
        Self {
            title: title.into(),
            depth,
            folder: true,
            open,
            state: RowState::Normal,
        }
    }

    /// 设置视觉状态。
    #[must_use]
    pub fn state(mut self, state: RowState) -> Self {
        self.state = state;
        self
    }
}

/// 图标栏按钮。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ribbon {
    /// 侧栏开关。
    Toggle,
    /// 今日日记。
    Daily,
    /// 从模板新建。
    Template,
    /// 画布。
    Canvas,
    /// 图谱。
    Graph,
    /// 回收站。
    Trash,
    /// 搜索。
    Search,
}

/// 主界面描述。
#[derive(Clone, Debug)]
pub struct Shell {
    /// 侧栏行（先序）。
    pub rows: Vec<SidebarRow>,
    /// 正文。
    pub doc: Vec<Line>,
    /// 笔记标题。
    pub title: String,
    /// 笔记路径（导航行右侧）。
    pub path: String,
    /// 底栏左侧文案。
    pub status_left: String,
    /// 底栏右侧分段文案（从右往左排）。
    pub status_right: Vec<String>,
    /// 当前高亮的图标栏按钮。
    pub ribbon_active: Option<Ribbon>,
    /// 仓库名（底部切换器）。
    pub vault_name: String,
    /// 笔记数量（侧栏标题右侧）。
    pub note_count: usize,
    /// 是否悬停「排序」。
    pub sort_hover: bool,
    /// 是否显示侧栏开关（宽屏首项）。
    pub show_toggle: bool,
    /// 图的标题（写进 SVG `<title>`）。
    pub scene_title: String,
    /// 图的描述（写进 SVG `<desc>`）。
    pub scene_desc: String,
}

impl Default for Shell {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            doc: Vec::new(),
            title: String::new(),
            path: String::new(),
            status_left: String::new(),
            status_right: Vec::new(),
            ribbon_active: None,
            vault_name: "我的笔记库".to_owned(),
            note_count: 0,
            sort_hover: false,
            show_toggle: true,
            scene_title: String::new(),
            scene_desc: String::new(),
        }
    }
}

impl Shell {
    /// 设置图的标题。
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.scene_title = title.into();
        self
    }

    /// 设置图的描述。
    #[must_use]
    pub fn with_desc(mut self, desc: impl Into<String>) -> Self {
        self.scene_desc = desc.into();
        self
    }

    /// 画布尺寸。
    #[must_use]
    pub fn size() -> (f32, f32) {
        (WINDOW_W, WINDOW_H)
    }

    /// 渲染成场景图。
    #[must_use]
    pub fn build(&self, palette: &Palette) -> Scene {
        let mut scene = Scene::new(WINDOW_W, WINDOW_H, palette.window_bg)
            .with_title(self.scene_title.clone())
            .with_desc(self.scene_desc.clone());
        scene.push(Node::clip(
            0.0,
            0.0,
            WINDOW_W,
            WINDOW_H,
            8.0,
            vec![self.background_layers(palette)],
        ));
        scene.push(annotate::frame(WINDOW_W, WINDOW_H, palette));
        scene
    }

    fn background_layers(&self, palette: &Palette) -> Node {
        Node::group(vec![
            self.ribbon(palette),
            self.sidebar(palette),
            self.editor(palette),
            self.status_bar(palette),
            self.bottom_actions(palette),
        ])
    }

    // ---------------------------------------------------------------- ribbon

    fn ribbon(&self, palette: &Palette) -> Node {
        let mut children = vec![
            Node::rect(0.0, 0.0, RIBBON_W, WINDOW_H - STATUS_H).fill(palette.sidebar_bg),
            Node::line(RIBBON_W, 0.0, RIBBON_W, WINDOW_H - STATUS_H)
                .stroke(palette.sidebar_border, 1.0),
        ];
        let mut items = Vec::new();
        if self.show_toggle {
            items.push(Ribbon::Toggle);
        }
        items.extend([
            Ribbon::Daily,
            Ribbon::Template,
            Ribbon::Canvas,
            Ribbon::Graph,
            Ribbon::Trash,
            Ribbon::Search,
        ]);
        let mut y = 8.0;
        for item in items {
            let active = self.ribbon_active == Some(item);
            let color = if active {
                palette.accent
            } else {
                palette.status_bar_text
            };
            // 「☰」开关是 36×36 的文本按钮，其余是 30×30 的图标按钮。
            let (button_w, button_h) = if item == Ribbon::Toggle {
                (36.0, 36.0)
            } else {
                (METRICS.ribbon_button, METRICS.ribbon_button)
            };
            let x = (RIBBON_W - button_w) / 2.0;
            if active {
                children.push(Node::rounded(x, y, button_w, button_h, 6.0).fill(palette.hover_bg));
            }
            let icon_size = METRICS.ribbon_icon;
            if item == Ribbon::Toggle {
                children.push(
                    Node::text(
                        "☰".to_owned(),
                        x + button_w / 2.0,
                        y + 9.0,
                        18.0,
                        palette.text,
                    )
                    .align(Align::Center),
                );
            } else {
                children.push(icon(
                    ribbon_icon(item),
                    x + (button_w - icon_size) / 2.0,
                    y + (button_h - icon_size) / 2.0,
                    icon_size,
                    color,
                ));
            }
            y += button_h + 4.0;
        }
        Node::group(children)
    }

    // --------------------------------------------------------------- sidebar

    fn sidebar(&self, palette: &Palette) -> Node {
        let mut children = vec![
            Node::rect(SIDEBAR_X, 0.0, SIDEBAR_W, WINDOW_H - STATUS_H).fill(palette.sidebar_bg),
            Node::line(
                SIDEBAR_X + SIDEBAR_W,
                0.0,
                SIDEBAR_X + SIDEBAR_W,
                WINDOW_H - STATUS_H,
            )
            .stroke(palette.sidebar_border, 1.0),
        ];
        // 标题行
        children.push(Node::text(
            crate::labels::sidebar_notes(),
            SIDEBAR_X + 8.0,
            8.0,
            12.0,
            palette.status_bar_text,
        ));
        let right_edge = SIDEBAR_X + SIDEBAR_W - 8.0;
        let sort_label = crate::labels::sidebar_sort_title();
        let sort_w = text::measure(&sort_label, 12.0, Weight::Normal) + 16.0;
        if self.sort_hover {
            children.push(
                Node::rounded(right_edge - sort_w, 4.0, sort_w, 20.0, 4.0)
                    .fill(palette.sidebar_selected_bg),
            );
        }
        children.push(
            Node::text(
                sort_label,
                right_edge,
                8.0,
                12.0,
                if self.sort_hover {
                    palette.text
                } else {
                    palette.status_bar_text
                },
            )
            .align(Align::Right),
        );
        children.push(icon(
            Icon::Sort,
            right_edge - sort_w + 4.0,
            10.0,
            12.0,
            palette.status_bar_text,
        ));
        let count_label = self.note_count.to_string();
        children.push(
            Node::text(
                count_label,
                right_edge - sort_w - 8.0,
                8.0,
                12.0,
                palette.status_bar_text,
            )
            .align(Align::Right),
        );

        // 动作行
        let actions = [
            crate::labels::sidebar_new_note(),
            crate::labels::sidebar_new_folder(),
            crate::labels::sidebar_new_base(),
            crate::labels::sidebar_export(),
        ];
        let inner_x = SIDEBAR_X + 8.0;
        let inner_w = SIDEBAR_W - 16.0;
        let gap = 8.0;
        let cell_w = (inner_w - gap * (actions.len() as f32 - 1.0)) / actions.len() as f32;
        for (index, action) in actions.iter().enumerate() {
            let x = inner_x + index as f32 * (cell_w + gap);
            let color = if index == 0 {
                palette.text
            } else {
                palette.status_bar_text
            };
            children.push(
                Node::text(action.clone(), x + cell_w / 2.0, 33.0, 11.0, color)
                    .align(Align::Center),
            );
        }
        children.push(
            Node::line(
                SIDEBAR_X,
                SIDEBAR_HEADER_H + SIDEBAR_ACTIONS_H - 1.0,
                SIDEBAR_X + SIDEBAR_W,
                SIDEBAR_HEADER_H + SIDEBAR_ACTIONS_H - 1.0,
            )
            .stroke(palette.sidebar_border, 1.0),
        );

        // 树行
        let mut y = SIDEBAR_HEADER_H + SIDEBAR_ACTIONS_H;
        for row in &self.rows {
            let bg = match row.state {
                RowState::Normal => None,
                RowState::Hover | RowState::Multi => Some(palette.sidebar_selected_bg),
                RowState::Selected => Some(palette.selection_bg),
            };
            if let Some(bg) = bg {
                children.push(Node::rect(SIDEBAR_X, y, SIDEBAR_W, ROW_H).fill(bg));
            }
            let label = if row.folder {
                format!("{} {}", if row.open { "▾" } else { "▸" }, row.title)
            } else {
                row.title.clone()
            };
            let color = if row.folder {
                palette.status_bar_text
            } else {
                palette.text
            };
            let indent = 10.0 + row.depth as f32 * METRICS.indent;
            children.push(Node::text(label, SIDEBAR_X + indent, y + 5.0, 13.0, color));
            y += ROW_H;
        }
        Node::group(children)
    }

    // ---------------------------------------------------------------- editor

    fn editor(&self, palette: &Palette) -> Node {
        let mut children =
            vec![Node::rect(EDITOR_X, 0.0, EDITOR_W, WINDOW_H - STATUS_H).fill(palette.editor_bg)];

        // 导航行：← → 路径
        let nav_y = NOTE_HEADER_PAD;
        for (index, glyph) in ["←", "→"].iter().enumerate() {
            let x = EDITOR_X + 12.0 + index as f32 * 28.0;
            children.push(
                Node::text(*glyph, x + 12.0, nav_y + 6.0, 15.0, palette.text_disabled)
                    .align(Align::Center),
            );
        }
        children.push(Node::text(
            self.path.clone(),
            EDITOR_X + 12.0 + 56.0,
            nav_y + 8.0,
            12.0,
            palette.status_bar_text,
        ));
        // 标题
        children.push(
            Node::text(
                self.title.clone(),
                EDITOR_X + 12.0,
                NOTE_HEADER_PAD + NOTE_NAV_H + 10.0,
                28.0,
                palette.text,
            )
            .weight(Weight::Bold),
        );
        // 头部分隔线
        let header_bottom = NOTE_HEADER_H - 1.0;
        children.push(
            Node::line(EDITOR_X, header_bottom, WINDOW_W, header_bottom)
                .stroke(palette.sidebar_border, 1.0),
        );

        // 正文
        let body_x = EDITOR_X + METRICS.pad_x;
        let body_top = NOTE_HEADER_H + METRICS.pad_y;
        let body_w = EDITOR_W - METRICS.pad_x * 2.0;
        let mut body = Scene::new(body_w, WINDOW_H - body_top, palette.editor_bg);
        document::render(&mut body, &self.doc, body_x, body_top, body_w, palette);
        children.extend(body.nodes);

        Node::group(children)
    }

    // ------------------------------------------------------------ status bar

    fn status_bar(&self, palette: &Palette) -> Node {
        let y = WINDOW_H - STATUS_H;
        let mut children = vec![
            Node::rect(0.0, y, WINDOW_W, STATUS_H).fill(palette.status_bar_bg),
            Node::line(0.0, y, WINDOW_W, y).stroke(palette.sidebar_border, 1.0),
            Node::text(
                self.status_left.clone(),
                8.0,
                y + 6.0,
                11.0,
                palette.status_bar_text,
            ),
        ];
        let mut x = WINDOW_W - 8.0;
        for segment in &self.status_right {
            let width = text::measure(segment, 11.0, Weight::Normal);
            children.push(
                Node::text(segment.clone(), x, y + 6.0, 11.0, palette.status_bar_text)
                    .align(Align::Right),
            );
            x -= width + 16.0;
        }
        Node::group(children)
    }

    // -------------------------------------------------------- bottom actions

    fn bottom_actions(&self, palette: &Palette) -> Node {
        let y = WINDOW_H - BOTTOM_ACTIONS_BOTTOM - BOTTOM_ACTIONS_H;
        let x = 8.0 + RIBBON_W;
        let switcher_w = BOTTOM_ACTIONS_W - SETTINGS_BUTTON_W - BOTTOM_ACTIONS_GAP;
        let children = vec![
            Node::rounded(x, y, switcher_w, BOTTOM_ACTIONS_H, 4.0)
                .fill(palette.surface)
                .stroke(palette.input_border, 1.0),
            Node::text(
                self.vault_name.clone(),
                x + 10.0,
                y + 9.0,
                12.0,
                palette.text,
            ),
            Node::text(
                "▾".to_owned(),
                x + switcher_w - 10.0,
                y + 9.0,
                12.0,
                palette.text,
            )
            .align(Align::Right),
            Node::rounded(
                x + switcher_w + BOTTOM_ACTIONS_GAP,
                y,
                SETTINGS_BUTTON_W,
                BOTTOM_ACTIONS_H,
                4.0,
            )
            .fill(palette.surface)
            .stroke(palette.input_border, 1.0),
            Node::text(
                crate::labels::sidebar_settings(),
                x + switcher_w + BOTTOM_ACTIONS_GAP + SETTINGS_BUTTON_W / 2.0,
                y + 9.0,
                12.0,
                palette.text,
            )
            .align(Align::Center),
        ];
        Node::group(children)
    }
}

fn ribbon_icon(item: Ribbon) -> Icon {
    match item {
        Ribbon::Toggle => Icon::PanelLeft,
        Ribbon::Daily => Icon::Calendar,
        Ribbon::Template => Icon::Template,
        Ribbon::Canvas => Icon::Pen,
        Ribbon::Graph => Icon::Graph,
        Ribbon::Trash => Icon::Trash,
        Ribbon::Search => Icon::Search,
    }
}
