//! 线性图标（24×24 网格，描边风格，与 GPUI Kit 的图标观感一致）。
//!
//! 图标全部是手写 path，不依赖任何图标资源包：手册生成器要保持零运行时依赖，
//! 也不希望图标资产（字体/SVG 文件）成为构建输入。每个图标按目标尺寸整体缩放。

use crate::color::Color;
use crate::scene::Node;

/// 手册里用到的图标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// 加号。
    Plus,
    /// 文件夹。
    Folder,
    /// 文档。
    FileText,
    /// 搜索。
    Search,
    /// 关系图谱（三节点）。
    Graph,
    /// 日历（今日日记）。
    Calendar,
    /// 模板/布局。
    Template,
    /// 画笔（画布）。
    Pen,
    /// 垃圾桶（回收站）。
    Trash,
    /// 设置。
    Settings,
    /// 排序。
    Sort,
    /// 链接（wiki 双链）。
    Link,
    /// 向下箭头。
    ChevronDown,
    /// 向右箭头。
    ChevronRight,
    /// 对勾。
    Check,
    /// 关闭。
    Close,
    /// 图片。
    Image,
    /// 表格。
    Table,
    /// 代码。
    Code,
    /// 下载/导出。
    Download,
    /// 侧栏开关。
    PanelLeft,
    /// 笔记本（笔记）。
    Book,
    /// 同步/刷新。
    Refresh,
    /// 更多（横向三点）。
    More,
    /// 复制。
    Copy,
}

impl Icon {
    /// 24×24 网格下的 path 数据（多条子路径用多个 `M` 连接）。
    #[must_use]
    pub fn path(self) -> &'static str {
        match self {
            Self::Plus => "M12 5v14M5 12h14",
            Self::Folder => {
                "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"
            }
            Self::FileText => "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7ZM14 2v4a2 2 0 0 0 2 2h4M10 9H8M16 13H8M16 17H8",
            Self::Search => "M11 3a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM21 21l-4.3-4.3",
            Self::Graph => "M5 6a3 3 0 1 0 0 .01M19 6a3 3 0 1 0 0 .01M12 18a3 3 0 1 0 0 .01M7.5 8.5 10.5 15.5M16.5 8.5 13.5 15.5M8 6h8",
            Self::Calendar => "M8 2v4M16 2v4M3 4h18v18H3ZM3 10h18",
            Self::Template => "M3 3h7v9H3ZM14 3h7v5h-7ZM14 12h7v9h-7ZM3 16h7v5H3Z",
            Self::Pen => "M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z",
            Self::Trash => "M3 6h18M8 6V4h8v2M19 6l-1 14H6L5 6M10 11v6M14 11v6",
            Self::Settings => "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.6 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.6 1.65 1.65 0 0 0 10 3.09V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9c.14.6.62 1.06 1.22 1.18",
            Self::Sort => "m3 16 4 4 4-4M7 20V4M21 8l-4-4-4 4M17 4v16",
            Self::Link => "M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7",
            Self::ChevronDown => "m6 9 6 6 6-6",
            Self::ChevronRight => "m9 18 6-6-6-6",
            Self::Check => "M20 6 9 17l-5-5",
            Self::Close => "M18 6 6 18M6 6l12 12",
            Self::Image => "M3 3h18v18H3ZM9 9a2 2 0 1 1-4 0 2 2 0 0 1 4 0ZM21 15l-5-5L5 21",
            Self::Table => "M3 3h18v18H3ZM3 9h18M3 15h18M9 3v18M15 3v18",
            Self::Code => "m16 18 6-6-6-6M8 6l-6 6 6 6",
            Self::Download => "M12 3v12M7 10l5 5 5-5M5 21h14",
            Self::PanelLeft => "M3 3h18v18H3ZM9 3v18",
            Self::Book => "M4 19.5A2.5 2.5 0 0 1 6.5 17H20V3H6.5A2.5 2.5 0 0 0 4 5.5ZM4 19.5A2.5 2.5 0 0 0 6.5 22H20v-5",
            Self::Refresh => "M21 12a9 9 0 1 1-3-6.7M21 3v6h-6",
            Self::More => "M5 12h.01M12 12h.01M19 12h.01",
            Self::Copy => "M9 9h11v11H9ZM5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1",
        }
    }

    /// 是否用圆头线帽（全部图标都用，保持观感统一）。
    #[must_use]
    pub fn stroke_width(self) -> f32 {
        match self {
            // 三个点用粗线画出来更像圆点。
            Self::More => 3.0,
            _ => 2.0,
        }
    }
}

/// 生成一个图标节点：`size` 是图标外接方框边长，`(x, y)` 是左上角。
#[must_use]
pub fn icon(name: Icon, x: f32, y: f32, size: f32, color: Color) -> Node {
    let scale = size / 24.0;
    let path = Node::path(name.path()).stroke(color, name.stroke_width());
    Node::group(vec![path]).transform(format!(
        "translate({} {}) scale({})",
        crate::svg::num(x),
        crate::svg::num(y),
        crate::svg::num(scale)
    ))
}
