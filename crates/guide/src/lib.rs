//! menghunote 用户手册生成器：用**声明式场景图**画出界面，导出 SVG 与 Markdown。
//!
//! ## 为什么不截真实窗口的图
//!
//! 本项目的 headless 测试平台（`gpui` 的 `TestPlatform`）**只算布局、不画像素**：
//! 文字走 `NoopTextSystem`（所有字形宽度为 0），窗口也没有可用的离屏渲染器
//! （`render_to_image` 只有 Windows DirectX / macOS Metal 实现）。也就是说，
//! "headless 截一张真实界面图"在当前 GPUI 版本上拿不到可用的图片。
//!
//! 于是这里换一条等价但可复现的路：**界面用代码画**。
//!
//! - 颜色：镜像 `crates/app/src/theme.rs` 的语义 token（浅色/深色两套）；
//! - 尺寸：镜像 `shell.rs` / `editor/theme.rs` 的版式常量（侧栏 220、行高 24、正文 15/22…）；
//! - 文案：直接调用 `menghunote_i18n::t(key)`，中文/英文跟着 catalog 走；
//! - 漂移：`crates/app/tests/guide_contract.rs` 用真实 headless 布局逐项比对，
//!   界面改了但手册没更新，测试直接红。
//!
//! 这样的产物是**纯矢量 SVG**（几十 KB、可搜索、可缩放、diff 友好），
//! 生成过程不依赖 GPU/字体/窗口系统，任何机器上都能跑。
//!
//! ## 一条命令重生成
//!
//! ```text
//! cargo run -p menghunote-guide            # 写入 docs/guides/
//! cargo run -p menghunote-guide -- --check # CI：校验文档是否最新
//! ```

pub mod annotate;
pub mod color;
pub mod icons;
pub mod labels;
pub mod manual;
pub mod scene;
pub mod screens;
pub mod svg;
pub mod text;
pub mod tokens;

pub use color::Color;
pub use scene::{Align, Node, Scene};
pub use tokens::{Metrics, Palette, ThemeKind, DARK, LIGHT, METRICS};
