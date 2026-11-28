//! 文档类型契约（ADR 0027 §3.2）。
//!
//! 唯一判定入口是纯函数 [`doc_kind`]：`title.ends_with(".base")` 且**大小写敏感**；
//! `.base.md` 是普通笔记，不做隐式转换。数据层与 UI 都调它，UI 不得自行猜。
//!
//! 本模块是纯函数、零 IO、零依赖，放在 `markdown` crate 供 storage / editor / app
//! 共用，避免各处散落 `ends_with(".base")` 造成口径漂移。

/// 文档种类（ADR 0027 §3.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DocKind {
    /// 普通 Markdown 笔记（默认）。
    #[default]
    Note,
    /// Base 配置文档（标题以 `.base` 结尾）。
    Base,
}

impl DocKind {
    /// 是否为 `.base` 配置文档。
    #[must_use]
    pub const fn is_base(self) -> bool {
        matches!(self, Self::Base)
    }

    /// 是否为普通笔记。
    #[must_use]
    pub const fn is_note(self) -> bool {
        matches!(self, Self::Note)
    }
}

/// 判定文档类型：仅当标题以 `.base` 结尾（大小写敏感）时为 [`DocKind::Base`]。
///
/// - `Books.base` → `Base`；
/// - `Books.BASE` / `Books.base.md` / `Books` / 空串 → `Note`。
#[must_use]
pub fn doc_kind(title: &str) -> DocKind {
    if title.ends_with(".base") {
        DocKind::Base
    } else {
        DocKind::Note
    }
}

#[cfg(test)]
mod tests {
    use super::{doc_kind, DocKind};

    #[test]
    fn base_suffix_is_case_sensitive() {
        assert_eq!(doc_kind("Books.base"), DocKind::Base);
        assert_eq!(doc_kind(".base"), DocKind::Base);
        assert_eq!(doc_kind("Books.BASE"), DocKind::Note);
        assert_eq!(doc_kind("Books.Base"), DocKind::Note);
    }

    #[test]
    fn base_dot_md_and_plain_titles_are_notes() {
        assert_eq!(doc_kind("Books.base.md"), DocKind::Note);
        assert_eq!(doc_kind("Books"), DocKind::Note);
        assert_eq!(doc_kind(""), DocKind::Note);
        assert_eq!(doc_kind("Books.base "), DocKind::Note);
    }

    #[test]
    fn unicode_title_with_base_suffix() {
        assert_eq!(doc_kind("项目😀.base"), DocKind::Base);
        assert_eq!(doc_kind("项目😀.base.md"), DocKind::Note);
    }

    #[test]
    fn kind_helpers_agree() {
        assert!(doc_kind("a.base").is_base());
        assert!(!doc_kind("a.base").is_note());
        assert!(doc_kind("a.md").is_note());
        assert!(!doc_kind("a.md").is_base());
    }
}
