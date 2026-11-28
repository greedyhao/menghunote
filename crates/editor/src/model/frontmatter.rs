//! 笔记开头的 YAML frontmatter（Obsidian 风格属性面板的纯模型）。
//!
//! **兼容导出层（ADR 0027 M1）**：实现已逐字下沉到纯 crate
//! `menghunote_markdown::frontmatter`，供 storage 数据层与 editor 共用同一份
//! 「原文 + UTF-8 半开字节 span」口径。这里保留 `pub use`，使 editor 与 app 中
//! 既有的 16 处 `model::frontmatter::{parse, Frontmatter, ...}` 调用点零修改。
//!
//! 本模块不再持有任何实现；新增解析行为请改 `menghunote-markdown` crate。

pub use menghunote_markdown::frontmatter::*;
