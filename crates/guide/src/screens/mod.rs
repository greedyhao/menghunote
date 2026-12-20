//! 手册里的界面构建器。
//!
//! 每张图 = 1024×768 的窗口截图 + 四周 44px 页边（编号徽标画在页边里，不压界面）。
//! 编号与 [`crate::manual`] 的图注一一对应，数量由测试锁死。

pub mod document;
pub mod overlays;
pub mod shell;

use crate::annotate::{self, CalloutTarget, Side};
use crate::scene::Scene;
use crate::tokens::{Palette, ThemeKind};

/// 截图四周的页边宽度。
pub const MARGIN: f32 = 44.0;

/// 手册里的一张图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    /// 主界面全貌。
    Overview,
    /// 侧栏动作行与排序。
    SidebarActions,
    /// 侧栏右键菜单。
    NoteMenu,
    /// 编辑器里的 Markdown 排版。
    EditorTypography,
    /// 对象块：图片、表格、代码块。
    EditorObjects,
    /// wiki 双链与未解析链接。
    WikiLinks,
    /// 全局搜索。
    Search,
    /// 关系图谱。
    Graph,
    /// 设置页。
    Settings,
    /// 回收站。
    Trash,
    /// 同步设备面板。
    Sync,
}

impl Figure {
    /// 文件名（不含扩展名）。
    #[must_use]
    pub fn file(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::SidebarActions => "sidebar-actions",
            Self::NoteMenu => "note-menu",
            Self::EditorTypography => "editor-typography",
            Self::EditorObjects => "editor-objects",
            Self::WikiLinks => "wiki-links",
            Self::Search => "search",
            Self::Graph => "graph",
            Self::Settings => "settings",
            Self::Trash => "trash",
            Self::Sync => "sync",
        }
    }

    /// 图注里的标题（也是 SVG `<title>`）。
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "主界面一览",
            Self::SidebarActions => "侧栏动作行与排序",
            Self::NoteMenu => "侧栏右键菜单",
            Self::EditorTypography => "Markdown 排版",
            Self::EditorObjects => "图片、表格与代码块",
            Self::WikiLinks => "双链与反向链接",
            Self::Search => "全局搜索",
            Self::Graph => "关系图谱",
            Self::Settings => "设置页",
            Self::Trash => "回收站",
            Self::Sync => "同步与设备",
        }
    }

    /// 编号标注的落点（窗口坐标）。
    #[must_use]
    pub fn callouts(self) -> &'static [CalloutTarget] {
        match self {
            Self::Overview => OVERVIEW_CALLOUTS,
            Self::SidebarActions => SIDEBAR_ACTIONS_CALLOUTS,
            Self::NoteMenu => NOTE_MENU_CALLOUTS,
            Self::EditorTypography => EDITOR_TYPOGRAPHY_CALLOUTS,
            Self::EditorObjects => EDITOR_OBJECTS_CALLOUTS,
            Self::WikiLinks => WIKI_LINKS_CALLOUTS,
            Self::Search => SEARCH_CALLOUTS,
            Self::Graph => GRAPH_CALLOUTS,
            Self::Settings => SETTINGS_CALLOUTS,
            Self::Trash => TRASH_CALLOUTS,
            Self::Sync => SYNC_CALLOUTS,
        }
    }

    /// 渲染这张图：窗口截图 + 页边 + 编号标注。
    #[must_use]
    pub fn scene(self, theme: ThemeKind) -> Scene {
        let palette = theme.palette();
        let window = self.window_scene(palette);
        let mut scene = annotate::with_margin(window, MARGIN, palette, theme.page_bg());
        for target in self.callouts() {
            annotate::margin_callout(
                &mut scene,
                palette,
                target.number,
                (target.x, target.y),
                MARGIN,
                target.side,
                shell::WINDOW_W,
            );
        }
        scene
    }

    /// 只画窗口本身（不含页边与标注）。
    fn window_scene(self, palette: &Palette) -> Scene {
        let mut scene = match self {
            Self::Overview => overview(palette),
            Self::SidebarActions => sidebar_actions(palette),
            Self::NoteMenu => note_menu(palette),
            Self::EditorTypography => editor_typography(palette),
            Self::EditorObjects => editor_objects(palette),
            Self::WikiLinks => wiki_links(palette),
            Self::Search => search(palette),
            Self::Graph => graph(palette),
            Self::Settings => settings(palette),
            Self::Trash => trash(palette),
            Self::Sync => sync(palette),
        };
        scene.title = self.title().to_owned();
        scene
    }
}

const OVERVIEW_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 26.0, 168.0, Side::Left),
    CalloutTarget::new(2, 62.0, 71.0, Side::Left),
    CalloutTarget::new(3, 1006.0, 30.0, Side::Right),
    CalloutTarget::new(4, 1006.0, 330.0, Side::Right),
    CalloutTarget::new(5, 1006.0, 756.0, Side::Right),
];
const SIDEBAR_ACTIONS_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 58.0, 44.0, Side::Left),
    CalloutTarget::new(2, 236.0, 14.0, Side::Top),
];
const NOTE_MENU_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 180.0, 126.0, Side::Left),
    CalloutTarget::new(2, 180.0, 216.0, Side::Left),
];
const EDITOR_TYPOGRAPHY_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 1006.0, 128.0, Side::Right),
    CalloutTarget::new(2, 1006.0, 200.0, Side::Right),
    CalloutTarget::new(3, 1006.0, 292.0, Side::Right),
    CalloutTarget::new(4, 1006.0, 432.0, Side::Right),
];
const EDITOR_OBJECTS_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 1006.0, 180.0, Side::Right),
    CalloutTarget::new(2, 1006.0, 350.0, Side::Right),
    CalloutTarget::new(3, 1006.0, 480.0, Side::Right),
];
const WIKI_LINKS_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 1006.0, 130.0, Side::Right),
    CalloutTarget::new(2, 1006.0, 258.0, Side::Right),
    CalloutTarget::new(3, 1006.0, 752.0, Side::Right),
];
const SEARCH_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 360.0, 110.0, Side::Top),
    CalloutTarget::new(2, 780.0, 210.0, Side::Right),
    CalloutTarget::new(3, 780.0, 300.0, Side::Right),
];
const GRAPH_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 300.0, 20.0, Side::Top),
    CalloutTarget::new(2, 200.0, 56.0, Side::Top),
    CalloutTarget::new(3, 700.0, 320.0, Side::Right),
];
const SETTINGS_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 140.0, 200.0, Side::Left),
    CalloutTarget::new(2, 460.0, 168.0, Side::Top),
    CalloutTarget::new(3, 860.0, 684.0, Side::Right),
];
const TRASH_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 250.0, 290.0, Side::Left),
    CalloutTarget::new(2, 740.0, 290.0, Side::Right),
];
const SYNC_CALLOUTS: &[CalloutTarget] = &[
    CalloutTarget::new(1, 140.0, 100.0, Side::Left),
    CalloutTarget::new(2, 860.0, 230.0, Side::Right),
    CalloutTarget::new(3, 860.0, 400.0, Side::Right),
];

/// 演示笔记标题（与 `dev_vault::DEMO_TITLE` 一致，契约测试会比对）。
pub const DEMO_TITLE: &str = "menghunote · dev 演示笔记";
/// 演示目录标题。
pub const DEMO_FOLDER_TITLE: &str = "示例目录";
/// 演示第二篇标题。
pub const DEMO_SECOND_TITLE: &str = "目录里的第二篇";

/// 默认侧栏行（对应 dev vault 的播种树）。
#[must_use]
pub fn demo_rows() -> Vec<shell::SidebarRow> {
    vec![
        shell::SidebarRow::note(DEMO_TITLE, 0).state(shell::RowState::Selected),
        shell::SidebarRow::folder(DEMO_FOLDER_TITLE, 0, true),
        shell::SidebarRow::note(DEMO_SECOND_TITLE, 1),
    ]
}

/// 主界面：默认演示内容。
#[must_use]
pub fn base_shell() -> shell::Shell {
    shell::Shell {
        rows: demo_rows(),
        doc: demo_doc(),
        title: DEMO_TITLE.to_owned(),
        path: DEMO_TITLE.to_owned(),
        status_left: "我的笔记库".to_owned(),
        status_right: vec![
            crate::labels::status_sync("已同步 14:32"),
            crate::labels::status_backlinks(2),
        ],
        ribbon_active: None,
        vault_name: "我的笔记库".to_owned(),
        note_count: 2,
        sort_hover: false,
        show_toggle: true,
        scene_title: String::new(),
        scene_desc: String::new(),
    }
}

/// 演示正文。
#[must_use]
pub fn demo_doc() -> Vec<document::Line> {
    use document::{Line, Span};
    vec![
        Line::p("桌面端优先的 Markdown 笔记：正文就是源码，光标移入时标记才显现。"),
        Line::h2("今天要做的事"),
        Line::task(0, true, "验证 headless 布局断言"),
        Line::task(0, false, "把用户手册的界面图换成 SVG"),
        Line::task(0, false, "整理「文件 → 导出」的文档"),
        Line::h2("排版示例"),
        Line::Rich(vec![
            Span::plain("支持"),
            Span::bold("粗体"),
            Span::plain("、"),
            Span::italic("斜体"),
            Span::plain("、"),
            Span::code("行内代码"),
            Span::plain("与 "),
            Span::link("[[wiki 双链]]"),
            Span::plain("，以及 "),
            Span::strike("删除线"),
            Span::plain("。"),
        ]),
        Line::quote(
            0,
            "引用块左侧有一条竖线；行内标记默认隐藏，进入该行才显示。",
        ),
        Line::bullet(0, "有序与无序列表"),
        Line::numbered(0, 0, "列表每层缩进 24px"),
        Line::numbered(0, 1, "续行自动悬挂对齐"),
        Line::bullet(1, "嵌套一层"),
        Line::h2("表格"),
        Line::Table {
            header: vec!["功能".to_owned(), "入口".to_owned(), "状态".to_owned()],
            rows: vec![
                vec![
                    "全局搜索".to_owned(),
                    "Ctrl+K".to_owned(),
                    "已完成".to_owned(),
                ],
                vec![
                    "关系图谱".to_owned(),
                    "左侧图标栏".to_owned(),
                    "已完成".to_owned(),
                ],
            ],
            selected: None,
        },
        Line::h2("代码块"),
        Line::Code {
            lang: "rust".to_owned(),
            lines: vec![
                "// 一行源码 = 一个行盒，标题只是字号更大".to_owned(),
                "let line_height = (font_size * 1.5).round();".to_owned(),
            ],
        },
    ]
}

// ---------------------------------------------------------------- 各张图

fn overview(palette: &Palette) -> Scene {
    base_shell()
        .with_desc("menghunote 主界面：左侧图标栏、笔记侧栏、右上笔记头与正文、底部状态栏。")
        .build(palette)
}

fn sidebar_actions(palette: &Palette) -> Scene {
    let mut scene = base_shell().build(palette);
    scene.push(annotate::highlight(
        shell::SIDEBAR_X + 4.0,
        29.0,
        shell::SIDEBAR_W - 8.0,
        29.0,
        4.0,
        palette,
    ));
    scene
}

fn note_menu(palette: &Palette) -> Scene {
    let mut scene = base_shell().build(palette);
    overlays::context_menu(
        &mut scene,
        palette,
        152.0,
        112.0,
        DEMO_FOLDER_TITLE,
        &[
            crate::labels::menu_rename(),
            crate::labels::menu_new_note(),
            crate::labels::menu_new_folder(),
            crate::labels::menu_delete(),
        ],
        Some(3),
    );
    scene
}

fn editor_typography(palette: &Palette) -> Scene {
    base_shell().build(palette)
}

fn editor_objects(palette: &Palette) -> Scene {
    use document::Line;
    let mut shell = base_shell();
    shell.title = "对象块：图片、表格、代码".to_owned();
    shell.path = shell.title.clone();
    if let Some(row) = shell.rows.first_mut() {
        row.title = shell.title.clone();
    }
    shell.doc = vec![
        Line::h2("图片"),
        Line::Image {
            alt: "粘贴的截图.png".to_owned(),
            height: 120.0,
            selected: true,
        },
        Line::Blank,
        Line::h2("表格"),
        Line::Table {
            header: vec!["列".to_owned(), "说明".to_owned()],
            rows: vec![
                vec!["单元格".to_owned(), "单击进入原地编辑".to_owned()],
                vec!["表头".to_owned(), "加粗显示".to_owned()],
            ],
            selected: Some((1, 1)),
        },
        Line::Blank,
        Line::h2("代码块"),
        Line::Code {
            lang: "rust".to_owned(),
            lines: vec![
                "fn main() {".to_owned(),
                "    println!(\"hello\");".to_owned(),
                "}".to_owned(),
            ],
        },
    ];
    shell.build(palette)
}

fn wiki_links(palette: &Palette) -> Scene {
    use document::Line;
    let mut shell = base_shell();
    shell.title = "双链与反向链接".to_owned();
    shell.path = "双链与反向链接".to_owned();
    if let Some(row) = shell.rows.first_mut() {
        row.title = shell.title.clone();
    }
    shell.doc = vec![
        Line::h2("Wiki 双链"),
        Line::Rich(vec![
            document::Span::plain("引用另一篇笔记："),
            document::Span::link("目录里的第二篇"),
            document::Span::plain("（源码是 "),
            document::Span::code("[[目录里的第二篇]]"),
            document::Span::plain("，非编辑态隐藏括号）。"),
        ]),
        Line::Rich(vec![
            document::Span::plain("带别名显示为 "),
            document::Span::link("第二篇"),
            document::Span::plain("（"),
            document::Span::code("[[目录里的第二篇|第二篇]]"),
            document::Span::plain("）；链接到标题用 "),
            document::Span::code("[[笔记#标题]]"),
            document::Span::plain("。"),
        ]),
        Line::h2("未解析链接"),
        Line::p("指向不存在的笔记时显示灰色波浪线，不会自动建笔记。"),
        Line::Rich(vec![
            document::Span::plain("例如 "),
            document::Span::unresolved("还没写的笔记"),
            document::Span::plain(" 只是一个提示，可以稍后再补。"),
        ]),
        Line::h2("反向链接"),
        Line::p("底栏右侧的「反向链接 N」是引用当前笔记的来源数；点开是来源列表。"),
        Line::p("重命名笔记时，已解析到它的双链会一起改写。"),
    ];
    shell.status_right = vec![
        crate::labels::status_sync("已同步 14:32"),
        crate::labels::status_backlinks(3),
    ];
    shell.build(palette)
}

fn search(palette: &Palette) -> Scene {
    let mut scene = base_shell().build(palette);
    overlays::search_overlay(&mut scene, palette);
    scene
}

fn graph(palette: &Palette) -> Scene {
    let mut scene = base_shell().build(palette);
    overlays::graph_overlay(&mut scene, palette);
    scene
}

fn settings(palette: &Palette) -> Scene {
    let mut scene = base_shell().build(palette);
    overlays::settings_overlay(&mut scene, palette);
    scene
}

fn trash(palette: &Palette) -> Scene {
    let mut scene = base_shell().build(palette);
    overlays::trash_overlay(&mut scene, palette);
    scene
}

fn sync(palette: &Palette) -> Scene {
    let mut scene = base_shell().build(palette);
    overlays::settings_sync_overlay(&mut scene, palette);
    scene
}
