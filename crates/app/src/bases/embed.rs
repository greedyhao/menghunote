//! 普通笔记里嵌入 `.base` 的只读快照（Bases 嵌入）。
//!
//! 语法与画布嵌入一致：整行独占的 `![[目标.base]]`。本模块只负责把 `.base`
//! 配置 + 当前笔记集合构建成**只读表格快照**，供编辑器在正文里绘制；不写回、
//! 不打开笔记、不依赖 GPUI。
//!
//! 为什么先做快照而不是可交互视图：编辑器正文是源码投影（Object Block），
//! 在其中嵌入完整 `BaseView` 需要把 GPUI 实体挂进自绘对象；第一版先把
//! 「列 + 行」渲染出来并支持点击打开目标 `.base`，交互（排序/筛选）仍在
//! 打开后的 BaseView 里完成。

use std::collections::BTreeSet;

use menghunote_bases_core::context::{Clock, Rng};
use menghunote_bases_query::NotesView;

use super::model::BaseDocument;

/// 内嵌表格最多渲染的数据行（超出部分显示「还有 N 行」）。
pub const MAX_EMBED_ROWS: usize = 50;

/// 普通笔记里一个 `.base` 嵌入的只读快照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseEmbedData {
    /// 目标笔记标题（`书单.base`）。
    pub title: String,
    /// 列展示名。
    pub columns: Vec<String>,
    /// 行（每行与 `columns` 等长；已截断到 [`MAX_EMBED_ROWS`]）。
    pub rows: Vec<Vec<String>>,
    /// 截断前的总行数。
    pub total_rows: usize,
    /// 配置/构建错误（`Some` 时 `rows` 为空，编辑器画错误占位）。
    pub error: Option<String>,
}

impl BaseEmbedData {
    /// 是否还有被截断的行。
    #[must_use]
    pub fn has_more(&self) -> bool {
        self.total_rows > self.rows.len()
    }
}

/// 构建嵌入快照。
///
/// 使用视图 0（与打开 `.base` 的默认视图一致）；解析失败/无视图时返回错误
/// 快照而不是 panic。行集合排除 `.base` 自身（查询层已有口径）。
#[must_use]
pub fn build_base_embed(
    title: &str,
    source: &str,
    notes: &NotesView,
    clock: &dyn Clock,
    rng: &mut dyn Rng,
) -> BaseEmbedData {
    let document = BaseDocument::load(source.to_owned(), notes.clone(), None, 0, 0, clock, rng);
    if let Some(error) = document.error() {
        return BaseEmbedData {
            title: title.to_owned(),
            columns: Vec::new(),
            rows: Vec::new(),
            total_rows: 0,
            error: Some(error.to_string()),
        };
    }
    let Some(table) = document.table() else {
        return BaseEmbedData {
            title: title.to_owned(),
            columns: Vec::new(),
            rows: Vec::new(),
            total_rows: 0,
            error: Some("没有可显示的视图".to_owned()),
        };
    };
    let columns: Vec<String> = table
        .columns
        .iter()
        .map(|column| column.display_name.clone())
        .collect();
    let total_rows = table.rows.len();
    let rows: Vec<Vec<String>> = table
        .rows
        .iter()
        .take(MAX_EMBED_ROWS)
        .map(|row| row.cells.iter().map(|cell| cell.display.clone()).collect())
        .collect();
    BaseEmbedData {
        title: title.to_owned(),
        columns,
        rows,
        total_rows,
        error: None,
    }
}

/// 目标文本是否是 `.base` 嵌入（大小写不敏感）。
#[must_use]
pub fn is_base_embed_target(target: &str) -> bool {
    target.trim().to_ascii_lowercase().ends_with(".base")
}

/// 从嵌入目标（`书单.base` / `目录/书单.base`）解析出用于查找的标题集合。
///
/// 返回 `(完整目标, 文件名)`：宿主先按完整路径/标题找，再按文件名兜底。
#[must_use]
pub fn base_embed_lookup_keys(target: &str) -> BTreeSet<String> {
    let target = target.trim();
    let mut keys = BTreeSet::new();
    if target.is_empty() {
        return keys;
    }
    keys.insert(target.to_owned());
    if let Some(name) = target.rsplit('/').next() {
        if !name.is_empty() && name != target {
            keys.insert(name.to_owned());
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use menghunote_bases_core::context::{FixedClock, FixedRng};
    use menghunote_storage::{NoteRecordRaw, RawProperty};

    fn raw(id: &str, title: &str, path: &str, properties: &[(&str, &str)]) -> NoteRecordRaw {
        NoteRecordRaw {
            note_id: id.to_owned(),
            title: title.to_owned(),
            path: path.to_owned(),
            body_md: format!("{title} 正文"),
            properties: properties
                .iter()
                .map(|(key, raw_value)| RawProperty {
                    key: (*key).to_owned(),
                    raw_value: (*raw_value).to_owned(),
                    key_range: Default::default(),
                    value_range: Default::default(),
                    line_range: Default::default(),
                })
                .collect(),
            ..NoteRecordRaw::default()
        }
    }

    fn notes() -> NotesView {
        NotesView::from_raw(vec![
            raw("n1", "Alpha", "books/Alpha", &[("status", "\"Done\"")]),
            raw("n2", "Beta", "books/Beta", &[("status", "\"Todo\"")]),
            raw("base", "书单.base", "books/书单.base", &[]),
        ])
    }

    const SOURCE: &str =
        "views:\n  - type: table\n    order:\n      - file.name\n      - note.status\n";

    #[test]
    fn builds_columns_and_rows() {
        let clock = FixedClock::new("2026-11-25T08:00:00+08:00", "2026-11-25");
        let mut rng = FixedRng;
        let data = build_base_embed("书单.base", SOURCE, &notes(), &clock, &mut rng);
        assert_eq!(data.title, "书单.base");
        assert_eq!(data.columns, vec!["name", "status"]);
        assert_eq!(data.rows.len(), 2);
        assert_eq!(data.rows[0][0], "Alpha");
        assert_eq!(data.rows[0][1], "Done");
        assert_eq!(data.total_rows, 2);
        assert!(!data.has_more());
        assert!(data.error.is_none());
    }

    #[test]
    fn parse_error_becomes_error_snapshot() {
        let clock = FixedClock::new("2026-11-25T08:00:00+08:00", "2026-11-25");
        let mut rng = FixedRng;
        let data = build_base_embed("坏.base", "views: [", &notes(), &clock, &mut rng);
        assert!(data.error.is_some());
        assert!(data.rows.is_empty());
    }

    #[test]
    fn target_helpers() {
        assert!(is_base_embed_target("书单.base"));
        assert!(is_base_embed_target("书单.BASE"));
        assert!(!is_base_embed_target("书单.base.md"));
        let keys = base_embed_lookup_keys("目录/书单.base");
        assert!(keys.contains("目录/书单.base"));
        assert!(keys.contains("书单.base"));
    }
}
