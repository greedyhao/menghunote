//! 用户手册的正文结构与 Markdown 组装。
//!
//! 步骤是**编译期常量**（不是外部 TOML）：这样：
//!
//! - 图号、文件名、图片引用三者由同一份数据生成，不会错位；
//! - 少一个 `Figure` 分支编译不过，不会出现"文档引用了一张不存在的图"；
//! - 正文里的界面名称必须与 [`crate::labels`] 的 i18n 文案对上，漏改会被测试抓出来。

use crate::screens::Figure;
use crate::tokens::ThemeKind;

/// 手册的一步。
#[derive(Clone, Copy, Debug)]
pub struct Step {
    /// 标题。
    pub title: &'static str,
    /// 正文（Markdown，可多段）。
    pub body: &'static str,
    /// 配图。
    pub figure: Figure,
    /// 图注（按顺序对应图上的编号徽标）。
    pub callouts: &'static [&'static str],
}

/// 手册的一章。
#[derive(Clone, Copy, Debug)]
pub struct Chapter {
    /// 标题。
    pub title: &'static str,
    /// 章首导语。
    pub intro: &'static str,
    /// 步骤。
    pub steps: &'static [Step],
}

/// 手册全部章节。
pub const CHAPTERS: &[Chapter] = &[
    Chapter {
        title: "认识界面",
        intro: "主窗口分成四块：最左侧的图标栏、笔记侧栏、右侧的编辑区和底部状态栏。所有常用入口都在这一屏里。",
        steps: &[
            Step {
                title: "主界面一览",
                body: "启动后进入主界面。左侧图标栏放全局入口（今日日记、模板、画布、图谱、回收站、搜索），\
                       紧挨着的侧栏是笔记树，右侧是当前笔记的标题与正文。",
                figure: Figure::Overview,
                callouts: &[
                    "图标栏：今日日记、模板、画布、图谱、回收站、搜索",
                    "笔记侧栏：笔记/文件夹树，支持拖放与多选",
                    "笔记头：前进/后退、当前路径、标题（28px，点击即可改名）",
                    "正文：Typora 式原位编辑，标记在光标进入时才显示",
                    "状态栏：左侧是库名，右侧是反向链接数与同步状态",
                ],
            },
            Step {
                title: "新建与排序",
                body: "侧栏顶部一行是常用动作：「＋ 笔记」「＋ 文件夹」「＋ 数据库」「导出」。\
                       右侧「排序」可以按创建时间、修改时间或文件名切换顺序；\
                       窗口左下角的仓库切换器用来在多个笔记库之间切换，旁边的「⚙ 设置」是全局设置入口。",
                figure: Figure::SidebarActions,
                callouts: &[
                    "新建笔记 / 文件夹 / 数据库（.base）与全库导出",
                    "排序入口：创建时间、修改时间、文件名，升降序各一项",
                ],
            },
        ],
    },
    Chapter {
        title: "组织笔记",
        intro: "侧栏是唯一的笔记结构入口：右键出菜单，拖放改层级，删除进回收站。",
        steps: &[
            Step {
                title: "右键菜单",
                body: "在任意一行上点右键打开菜单。文件夹可以「新建笔记」「新建文件夹」「重命名」「删除」；\
                       笔记可以「重命名」「历史记录」「删除」。删除是软删除，笔记会进入回收站，\
                       之后可以从回收站恢复。",
                figure: Figure::NoteMenu,
                callouts: &[
                    "菜单标题：当前行（文件夹名或笔记名）",
                    "「删除」是软删除，之后可在回收站恢复",
                ],
            },
            Step {
                title: "回收站",
                body: "图标栏的回收站里列出已删除的笔记，可以逐条「恢复」或「彻底删除」。\
                       保留天数在「设置 → 回收站」里调整；彻底删除后正文与历史版本都会清掉，无法撤销。",
                figure: Figure::Trash,
                callouts: &[
                    "每行显示标题与删除时间",
                    "「恢复」放回原来的位置；「彻底删除」不可撤销",
                ],
            },
        ],
    },
    Chapter {
        title: "写作与排版",
        intro: "编辑器是 Typora 式原位编辑：正文里保存的就是 Markdown 源码，默认把标记画成排版效果，光标进入该行时才露出源码。",
        steps: &[
            Step {
                title: "Markdown 排版",
                body: "标题、列表、引用、任务列表、表格、代码块都按块渲染。\
                       `**粗体**`、`*斜体*`、`` `行内代码` ``、`~~删除线~~` 这些行内标记在非编辑状态直接显示效果；\
                       任务列表的复选框可以直接点，切换只改这一处字节并进入撤销栈。",
                figure: Figure::EditorTypography,
                callouts: &[
                    "标题：H1 26px，逐级递减到 16px",
                    "任务列表：点击方框即可勾选/取消",
                    "行内样式：粗体、斜体、行内代码、删除线",
                    "表格：单击单元格就地编辑，右下角浮层可加行/加列",
                ],
            },
            Step {
                title: "图片、表格与代码块",
                body: "粘贴或拖入图片会按内容寻址存进笔记库，正文里写入 `asset://` 链接并投影成图片对象；\
                       悬停或选中图片时右上角出现「放大」「编辑源码」两个按钮。\
                       表格是整块对象，支持单元格编辑、加减行列与拖拽重排；代码块等宽显示、带语法高亮，光标离开后右上角浮出「复制」按钮。",
                figure: Figure::EditorObjects,
                callouts: &[
                    "图片对象：悬停出现「放大」「编辑源码」",
                    "选中的单元格有 2px 强调框",
                    "代码块：等宽显示，右上角浮出「复制」",
                ],
            },
            Step {
                title: "双链与反向链接",
                body: "`[[笔记名]]` 建立 wiki 链接，支持 `[[笔记|别名]]`、`[[笔记#标题]]` 与 `[[#本文标题]]`。\
                       指向不存在的笔记时显示灰色波浪线，**不会**自动建笔记；\
                       底栏右侧的「反向链接 N」打开引用当前笔记的来源列表。",
                figure: Figure::WikiLinks,
                callouts: &[
                    "已解析的双链显示为链接色，单击打开",
                    "未解析链接：灰色波浪线，不会自动建笔记",
                    "反向链接计数在底栏右侧",
                ],
            },
        ],
    },
    Chapter {
        title: "查找与漫游",
        intro: "找内容用全局搜索，找关系用图谱。两者都只读笔记库，不会改动正文。",
        steps: &[
            Step {
                title: "全局搜索",
                body: "按 Ctrl+K 打开搜索，输入关键词即时出结果，命中片段黄色高亮。\
                       结果按笔记分组，可以展开/收起；第一次搜索会先建索引，底部显示索引进度。",
                figure: Figure::Search,
                callouts: &[
                    "输入框：支持整词匹配开关",
                    "结果按笔记分组，当前分组有浅色底",
                    "命中片段高亮，↑↓ 选择、Enter 打开",
                ],
            },
            Step {
                title: "关系图谱",
                body: "点左侧图标栏的图谱按钮打开全库图。节点是笔记与文件夹，边是已解析的 wiki 链接；\
                       可以切到「局部」只看当前笔记 1–3 层邻居，按文件夹/标签过滤，滚轮缩放、拖动平移。",
                figure: Figure::Graph,
                callouts: &[
                    "顶栏：全库/局部、节点搜索、方向箭头与复位",
                    "筛选行：文件夹、标签、未解析占位",
                    "当前笔记节点用强调色实心显示",
                ],
            },
        ],
    },
    Chapter {
        title: "个性化",
        intro: "主题、语言、快捷键都是本机设置：只影响当前机器，不同步、不写进笔记。",
        steps: &[
            Step {
                title: "设置",
                body: "左下角「⚙ 设置」打开设置页。左侧是分类：外观、语言、快捷键、同步、回收站、关于。\
                       「外观」可以在浅色/深色/跟随系统之间切换，编辑器立刻换色；\
                       「语言」切换中文/英文；「快捷键」里可以录制新的按键组合。",
                figure: Figure::Settings,
                callouts: &[
                    "左侧分类导航",
                    "「主题」三段切换：浅色 / 深色 / 跟随系统",
                    "底部显示当前版本",
                ],
            },
        ],
    },
    Chapter {
        title: "同步与数据",
        intro: "同步是可选的：不开启也能完整使用本机笔记。开启后正文端到端加密，relay 只负责搬运密文。",
        steps: &[
            Step {
                title: "同步与设备",
                body: "「设置 → 同步」里可以查看 relay 地址、已授权设备与安全指纹。\
                       点「邀请设备…」生成一次性邀请链接，另一台设备打开后经批准加入；\
                       移除设备不会自动轮换密钥。\
                       「同步日志…」里是按设备归集的传输轨迹，出问题时先看它。",
                figure: Figure::Sync,
                callouts: &[
                    "relay 地址：创建后一般不需要改",
                    "设备列表：本机标记，其它设备可「移除」",
                    "安全指纹：两台设备核对一致才继续",
                ],
            },
        ],
    },
];

/// 快速上手（不配图，三分钟走一遍主流程）。
const QUICK_START: &str = "## 快速上手\n\n1. **打开应用**：启动后就是主界面（见 [1.1](#11-主界面一览)）。左侧是笔记树，右侧是编辑区。
2. **新建一篇**：点侧栏顶部「＋ 笔记」，输入标题，然后在正文里直接写 Markdown。
   标题用 `# `，列表用 `- `，任务用 `- [ ] `，代码块用三个反引号；   这些标记默认会画成排版效果，光标移进该行才显出源码。
3. **找到它**：按 `Ctrl+K` 打开全局搜索，输入关键词后 `↑` `↓` 选择、`Enter` 打开。
4. **换主题/语言**：点左下角「⚙ 设置」，在「外观」「语言」里切换，立即生效。
5. **多设备**：需要同步时在「设置 → 同步」里创建或加入实例；不开启也能完整使用本机笔记。

";

/// 每章的起始图号（1 起）。
fn chapter_number(index: usize) -> usize {
    index + 1
}

/// 生成手册 Markdown。
#[must_use]
pub fn markdown() -> String {
    let mut out = String::new();
    out.push_str("# menghunote 用户手册\n\n");
    out.push_str(
        "> 本手册由 `cargo run -p menghunote-guide` 生成：界面图是**矢量 SVG**（可缩放、可搜索、diff 友好），\
         颜色与尺寸取自应用真实的主题和排版常量，文案取自同一份 i18n catalog。\n>\n\
         > 界面改版后重新生成即可；CI 用 `cargo run -p menghunote-guide -- --check` 校验文档是否过期。\n\n",
    );
    out.push_str(&format!(
        "适用版本：`{}` · 生成器：`menghunote-guide {}` · 主题：浅色\n\n",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_VERSION"),
    ));

    out.push_str(QUICK_START);
    out.push_str("## 目录\n\n");
    for (chapter_index, chapter) in CHAPTERS.iter().enumerate() {
        out.push_str(&format!(
            "{}. {}\n",
            chapter_number(chapter_index),
            chapter.title
        ));
        for (step_index, step) in chapter.steps.iter().enumerate() {
            out.push_str(&format!(
                "   - {}.{} {}\n",
                chapter_number(chapter_index),
                step_index + 1,
                step.title
            ));
        }
    }
    out.push('\n');

    for (chapter_index, chapter) in CHAPTERS.iter().enumerate() {
        let number = chapter_number(chapter_index);
        out.push_str(&format!("## {number}. {}\n\n", chapter.title));
        out.push_str(&format!("{}\n\n", chapter.intro));
        for (step_index, step) in chapter.steps.iter().enumerate() {
            let figure_number = format!("{number}-{}", step_index + 1);
            out.push_str(&format!(
                "### {number}.{} {}\n\n",
                step_index + 1,
                step.title
            ));
            out.push_str(&format!("{}\n\n", step.body));
            out.push_str(&format!(
                "![图 {figure_number} {}](images/{}.svg)\n\n",
                step.title,
                step.figure.file()
            ));
            out.push_str(&format!("*图 {figure_number} {}*\n\n", step.title));
            if !step.callouts.is_empty() {
                out.push_str("| 标注 | 说明 |\n| --- | --- |\n");
                for (callout_index, callout) in step.callouts.iter().enumerate() {
                    out.push_str(&format!(
                        "| {} | {} |\n",
                        circled(callout_index + 1),
                        callout
                    ));
                }
                out.push('\n');
            }
        }
    }

    out.push_str("---\n\n");
    out.push_str(
        "本手册的图由 `crates/guide` 生成，不依赖截图工具与 GPU：任何能跑 `cargo` 的机器上\
         都能得到逐字节相同的结果。新增一张图只需在 `Figure` 里加一个分支、在章节里加一步，\
         然后重新生成。\n",
    );
    out
}

/// 数字 → 圈码（①…⑳，超过 20 回退成 `(n)`）。
#[must_use]
pub fn circled(number: usize) -> String {
    const CIRCLED: [char; 20] = [
        '①', '②', '③', '④', '⑤', '⑥', '⑦', '⑧', '⑨', '⑩', '⑪', '⑫', '⑬', '⑭', '⑮', '⑯', '⑰', '⑱',
        '⑲', '⑳',
    ];
    match CIRCLED.get(number.saturating_sub(1)) {
        Some(c) => (*c).to_string(),
        None => format!("({number})"),
    }
}

/// 一个待写出的文件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedFile {
    /// 相对输出目录的路径（`/` 分隔）。
    pub path: String,
    /// 文件内容。
    pub content: String,
}

/// 生成全部产物：手册 Markdown + 每张图的 SVG。
#[must_use]
pub fn generate(theme: ThemeKind) -> Vec<GeneratedFile> {
    // 主题写进目录名：浅色是默认（`images/`），深色落到 `images/dark/`。
    let image_dir = match theme {
        ThemeKind::Light => "images".to_owned(),
        ThemeKind::Dark => "images/dark".to_owned(),
    };
    let mut files = Vec::new();
    for chapter in CHAPTERS {
        for step in chapter.steps {
            let scene = step.figure.scene(theme);
            files.push(GeneratedFile {
                path: format!("{image_dir}/{}.svg", step.figure.file()),
                content: crate::svg::render(&scene),
            });
        }
    }
    if theme == ThemeKind::Light {
        files.push(GeneratedFile {
            path: "user-manual.md".to_owned(),
            content: markdown(),
        });
    }
    files
}

#[cfg(test)]
mod tests {
    use super::{circled, generate, CHAPTERS};
    use crate::tokens::ThemeKind;
    use std::collections::HashSet;

    #[test]
    fn every_figure_is_unique() {
        let mut seen = HashSet::new();
        for chapter in CHAPTERS {
            for step in chapter.steps {
                assert!(
                    seen.insert(step.figure.file()),
                    "重复的图文件名：{}",
                    step.figure.file()
                );
            }
        }
    }

    #[test]
    fn generated_svg_is_well_formed_and_non_trivial() {
        let files = generate(ThemeKind::Light);
        assert!(files.len() > CHAPTERS.len());
        for file in &files {
            if file.path.ends_with(".svg") {
                assert!(file.content.starts_with("<?xml"));
                assert!(file.content.trim_end().ends_with("</svg>"));
                assert!(!file.content.contains("NaN"), "{} 含 NaN 坐标", file.path);
                assert!(
                    file.content.len() > 2000,
                    "{} 太小，可能没画出内容",
                    file.path
                );
            }
        }
    }

    #[test]
    fn generated_markdown_references_existing_images() {
        let files = generate(ThemeKind::Light);
        let manual = files
            .iter()
            .find(|file| file.path == "user-manual.md")
            .expect("必须生成 user-manual.md");
        for chapter in CHAPTERS {
            for step in chapter.steps {
                let link = format!("images/{}.svg", step.figure.file());
                assert!(manual.content.contains(&link), "手册没有引用 {link}");
                assert!(
                    files.iter().any(|file| file.path == link),
                    "缺少图片 {}",
                    link
                );
            }
        }
    }

    #[test]
    fn circled_numbers_are_stable() {
        assert_eq!(circled(1), "①");
        assert_eq!(circled(10), "⑩");
        assert_eq!(circled(21), "(21)");
    }

    #[test]
    fn figures_do_not_leak_raw_i18n_keys() {
        let files = generate(ThemeKind::Light);
        for file in &files {
            if !file.path.ends_with(".svg") {
                continue;
            }
            for key in crate::labels::USED_KEYS {
                assert!(
                    !file.content.contains(key),
                    "{} 里出现了裸 i18n key `{key}`：说明某个文案没走 catalog",
                    file.path
                );
            }
        }
    }

    #[test]
    fn generated_content_only_uses_example_hosts() {
        // 手册与图会随仓库公开：演示数据里**只允许** RFC 2606 的 example.com，
        // 禁止写入真实 relay 地址、vault id、指纹等部署信息。
        let files = generate(ThemeKind::Light);
        for file in &files {
            for chunk in file.content.split("https://").skip(1) {
                let host = chunk
                    .split(['/', '"', ' ', '<', '\n'])
                    .next()
                    .unwrap_or_default();
                assert!(
                    host.ends_with("example.com"),
                    "{} 里出现了非示例域名 `{host}`：手册会公开，只能写 example.com",
                    file.path
                );
            }
        }
        let sync = files
            .iter()
            .find(|file| file.path.ends_with("sync.svg"))
            .expect("必须生成 sync.svg");
        assert!(sync.content.contains("relay.example.com"));
        assert!(
            sync.content.contains("••••"),
            "同步设置图里的安全指纹应打码"
        );
    }

    #[test]
    fn images_are_deterministic() {
        let a = generate(ThemeKind::Light);
        let b = generate(ThemeKind::Light);
        assert_eq!(a, b);
    }
}
