//! Bases v1 的 **raw 值表示**（ADR 0027 §6.1-A 用户裁定）。
//!
//! M1 只保留「原始文本 + UTF-8 半开字节 span」，typed 解析与 `Value` 枚举
//! 推迟 M2（本文件**不复制** `bases-core` 的 `Value`，也不做任何类型推断）。
//! 所有 span 相对 `notes.body_md`，与 `links.start_byte` / markdown `Span` 同口径；
//! 含中文/emoji 时按字节，不做 char 换算。
//!
//! U-02（`file.basename`）与 U-03（Html/Image/Icon 比较语义）在 M0 已冻结，
//! 这里只提供**错误态标识**，不把这些项伪装成可用字段/值。

/// UTF-8 半开字节区间 `[start, end)`，相对 `notes.body_md`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct ByteRange {
    /// 起始字节（含）。
    pub start: u64,
    /// 结束字节（不含）。
    pub end: u64,
}

impl ByteRange {
    /// 构造区间；调用方负责保证 `start <= end` 且落在 char 边界。
    #[must_use]
    pub const fn new(start: u64, end: u64) -> Self {
        Self { start, end }
    }

    /// 字节长度。
    #[must_use]
    pub const fn len(self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    /// 是否为空。
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.end <= self.start
    }

    /// 安全切片：越界或落在多字节字符中间时返回 `None`（不 panic、不猜边界）。
    #[must_use]
    pub fn slice(self, source: &str) -> Option<&str> {
        let start = usize::try_from(self.start).ok()?;
        let end = usize::try_from(self.end).ok()?;
        source.get(start..end)
    }
}

/// 一条 raw frontmatter 属性（原文 + 区间，无类型推断）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawProperty {
    /// 原始 key（未做类型/重命名）。
    pub key: String,
    /// 原始 value 文本（保留引号/数组写法）。
    pub raw_value: String,
    /// key 的字节区间。
    pub key_range: ByteRange,
    /// value 的字节区间。
    pub value_range: ByteRange,
    /// 整行的字节区间（含行尾换行）。
    pub line_range: ByteRange,
}

/// 链接/嵌入的 raw 视图（不做 Link→File 类型提升，M2 的 `asFile()` 才做）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRefView {
    /// 链接目标原文（去 `#heading` / `|alias` 后）。
    pub target: String,
    /// 当前结构树解析到的笔记（未解析为 `None`）。
    pub to_note_id: Option<String>,
    /// 整条链接的字节区间（embed 含前导 `!`）。
    pub span: ByteRange,
    /// 链接种类。
    pub kind: LinkKindView,
}

/// `links.kind` 的公开镜像（不复用 crate 私有枚举）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkKindView {
    /// `[[目标]]`。
    Wiki,
    /// `![[目标]]`。
    Embed,
}

/// 标签引用视图。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagRef {
    /// 归一化后的标签名（嵌套保留 `/`，如 `a/b`）。
    pub name: String,
    /// 原文区间；CRDT 标签没有正文 span，用空区间。
    pub span: ByteRange,
    /// 来源。
    pub source: TagSourceView,
}

/// 标签来源：两表合并后仍可追溯。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TagSourceView {
    /// 正文 inline `#tag`。
    Inline,
    /// frontmatter `tags` 属性。
    Frontmatter,
    /// `note_tags`（CRDT 权威表）。
    Crdt,
}

/// 文件引用视图（`file.file` / `file()` 的 M1 表示）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRefView {
    /// 笔记 ID。
    pub note_id: String,
    /// 当前标题。
    pub title: String,
    /// 相对库根的树路径（`父/子/标题`）。
    pub path: String,
}

/// 依赖边的只读视图（M1 只读 link/embed，M2 预留 kinds 见 schema v5 CHECK）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyEdgeView {
    /// 来源笔记。
    pub from_note_id: String,
    /// 目标笔记（未解析为 `None`）。
    pub to_note_id: Option<String>,
    /// 边类型（`link` / `embed` / M2 预留值）。
    pub edge_kind: String,
    /// 目标原文。
    pub target: String,
    /// 边在来源正文里的字节区间。
    pub span: ByteRange,
}

/// 一篇笔记的 raw 记录：M2 求值上下文可随机访问的最小单元。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NoteRecordRaw {
    /// 笔记 ID。
    pub note_id: String,
    /// 当前标题。
    pub title: String,
    /// 相对库根的树路径（无树节点时回退标题）。
    pub path: String,
    /// 已物化正文原文。
    pub body_md: String,
    /// frontmatter 原文（无 frontmatter 时为空串）。
    pub frontmatter_raw: String,
    /// frontmatter 在 body_md 里的区间（无 frontmatter 时为空区间）。
    pub frontmatter_span: ByteRange,
    /// 正文起点（frontmatter 之后；无 frontmatter 时为 0）。
    pub body_start: u64,
    /// 全量 raw 属性（file.properties）。
    pub properties: Vec<RawProperty>,
    /// 合并后的标签（file.tags）。
    pub tags: Vec<TagRef>,
    /// 出链（file.links）。
    pub links: Vec<LinkRefView>,
    /// 嵌入（file.embeds）。
    pub embeds: Vec<LinkRefView>,
    /// 反向链接（file.backlinks）。
    pub backlinks: Vec<LinkRefView>,
    /// 派生表水位（读接口用它判断数据是否追平正文）。
    pub bases_seq: u64,
}

impl NoteRecordRaw {
    /// 取这篇笔记的文件引用视图（file.file）。
    #[must_use]
    pub fn file_ref(&self) -> FileRefView {
        FileRefView {
            note_id: self.note_id.clone(),
            title: self.title.clone(),
            path: self.path.clone(),
        }
    }
}

/// U-02：`file.basename` 官方 Functions 页列出、syntax 页 File properties 表缺失，
/// 冻结为 UNVERIFIED 错误态；M1 不提供该字段。
pub const UNVERIFIED_U02_FILE_BASENAME: &str = "U-02";

/// U-03：Html / Image / Icon 的相等/比较/排序语义未载明，冻结为 UNVERIFIED 错误态。
pub const UNVERIFIED_U03_RENDER_COMPARISON: &str = "U-03";

/// 未核实项的错误态标识：M2 求值器据此返回 `Error(UnverifiedTag)`，而不是猜一个值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnverifiedTag {
    /// 冻结清单编号（U-01..U-12）。
    pub code: &'static str,
    /// 具体上下文（字段名 / 类型名 / 表达式片段）。
    pub detail: String,
}

impl UnverifiedTag {
    /// `file.basename` 的错误态（U-02）。
    #[must_use]
    pub fn file_basename() -> Self {
        Self {
            code: UNVERIFIED_U02_FILE_BASENAME,
            detail: "file.basename".to_owned(),
        }
    }

    /// 渲染值参与比较/排序的错误态（U-03）。
    #[must_use]
    pub fn render_comparison(type_name: &str) -> Self {
        Self {
            code: UNVERIFIED_U03_RENDER_COMPARISON,
            detail: type_name.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ByteRange, UnverifiedTag, UNVERIFIED_U02_FILE_BASENAME};

    #[test]
    fn byte_range_slices_multibyte_source_by_bytes() {
        let source = "前😀后";
        let emoji = ByteRange::new(3, 7);
        assert_eq!(emoji.slice(source), Some("😀"));
        assert_eq!(emoji.len(), 4);
        assert_eq!(
            ByteRange::new(4, 5).slice(source),
            None,
            "半截 emoji 不得切片"
        );
        assert_eq!(ByteRange::new(0, 99).slice(source), None, "越界不得切片");
    }

    #[test]
    fn unverified_tags_keep_frozen_codes() {
        assert_eq!(
            UnverifiedTag::file_basename().code,
            UNVERIFIED_U02_FILE_BASENAME
        );
        assert_eq!(UnverifiedTag::render_comparison("Html").code, "U-03");
    }
}
