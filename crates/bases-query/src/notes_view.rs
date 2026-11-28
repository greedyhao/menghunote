//! 全量笔记 typed 视图（ADR 0027 §3.8：上下文 = 全量 NoteRecord 随机访问视图）。
//!
//! 批量读 M1 `NoteRecordRaw` → `NoteView`，建 `note_id → view` 与
//! `path/title → note_id` 索引；实现 core::[`NoteLookup`] 供 rollup / asFile 使用。
//! `resolve_link` 复用 M1 `resolve_link_target` 归一化口径（小写/去 .md/尾段匹配/同名歧义 None）。

use std::collections::HashMap;

use menghunote_bases_core::context::{NoteLookup, NoteView};
use menghunote_bases_core::value::LinkRef;
use menghunote_storage::{NoteRecordRaw, StorageError};

use crate::raw_to_typed::properties_to_object;

/// 把 M1 raw 记录转成 core typed 视图。
#[must_use]
pub fn raw_note_to_view(raw: &NoteRecordRaw) -> NoteView {
    let mut view = NoteView::new(raw.note_id.clone(), raw.title.clone(), raw.path.clone());
    view.properties = properties_to_object(&raw.properties);
    view.tags = raw.tags.iter().map(|tag| tag.name.clone()).collect();
    view.links = raw
        .links
        .iter()
        .map(|link| LinkRef::new(link.target.clone(), None))
        .collect();
    view.embeds = raw
        .embeds
        .iter()
        .map(|link| LinkRef::new(link.target.clone(), None))
        .collect();
    view.backlinks = raw
        .backlinks
        .iter()
        .map(|link| LinkRef::new(link.target.clone(), None))
        .collect();
    view.size_bytes = raw.body_md.len() as u64;
    // M1 未物化文档时间：ctime/mtime 留 None（已知差异，file.ctime/mtime → Null）。
    view
}

/// 全量 typed 笔记视图（内存索引，查询时一次装配）。
#[derive(Debug, Clone, Default)]
pub struct NotesView {
    /// note_id → typed 视图。
    by_id: HashMap<String, NoteView>,
    /// 归一化 path/title → note_id（歧义则删除，返回 None）。
    by_path: HashMap<String, String>,
}

impl NotesView {
    /// 从一批 raw 记录构造视图。
    #[must_use]
    pub fn from_raw(records: Vec<NoteRecordRaw>) -> Self {
        let mut by_id = HashMap::new();
        let mut by_path: HashMap<String, String> = HashMap::new();
        let mut ambiguous: Vec<String> = Vec::new();
        for raw in records {
            let view = raw_note_to_view(&raw);
            let id = view.note_id.clone();
            for key in [
                normalize_path_key(&view.path),
                normalize_path_key(&view.title),
            ] {
                if key.is_empty() {
                    continue;
                }
                match by_path.entry(key) {
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert(id.clone());
                    }
                    std::collections::hash_map::Entry::Occupied(entry) => {
                        if entry.get() != &id {
                            ambiguous.push(entry.key().clone());
                        }
                    }
                }
            }
            by_id.insert(id, view);
        }
        for key in ambiguous {
            by_path.remove(&key);
        }
        Self { by_id, by_path }
    }

    /// 从 M1 读接口批量装配：`reader` 由调用方用具体连接构造，例如
    /// `|id| note_by_id(&snapshot, id)`。这样 query 不引用 storage 的 sealed `BasesQuery`。
    ///
    /// # Errors
    /// 任一 note_id 读取失败返回 `StorageError`。
    pub fn load<F>(reader: F, note_ids: &[String]) -> Result<Self, StorageError>
    where
        F: Fn(&str) -> Result<Option<NoteRecordRaw>, StorageError>,
    {
        let mut records = Vec::with_capacity(note_ids.len());
        for id in note_ids {
            if let Some(raw) = reader(id)? {
                records.push(raw);
            }
        }
        Ok(Self::from_raw(records))
    }

    /// 按路径从 M1 读一条并加入视图（增量装配）；`reader` 语义同上。
    ///
    /// # Errors
    /// M1 读失败返回 `StorageError`。
    pub fn add_by_path<F>(&mut self, reader: F, path: &str) -> Result<bool, StorageError>
    where
        F: Fn(&str) -> Result<Option<NoteRecordRaw>, StorageError>,
    {
        let Some(raw) = reader(path)? else {
            return Ok(false);
        };
        let view = raw_note_to_view(&raw);
        let id = view.note_id.clone();
        self.by_id.insert(id.clone(), view);
        self.by_path.insert(normalize_path_key(path), id);
        Ok(true)
    }

    /// 视图内笔记数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// 视图是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// 按 `note_id` 稳定顺序遍历全部笔记视图（table 行源用）。
    ///
    /// 内部是 `HashMap`，直接迭代顺序不确定；table 的「行顺序 / 分组下标 / 稳定排序」
    /// 都要求同一份视图两次构建结果一致，因此这里统一按 `note_id` 升序输出。
    pub fn iter(&self) -> impl Iterator<Item = &NoteView> {
        let mut views: Vec<&NoteView> = self.by_id.values().collect();
        views.sort_by(|left, right| left.note_id.cmp(&right.note_id));
        views.into_iter()
    }

    /// 复用 M1 的链接目标解析（在连接可用时更精确）；`resolver` 由调用方用
    /// `|target| resolve_link_target(&snapshot, target)` 构造。
    ///
    /// # Errors
    /// M1 读失败返回 `StorageError`。
    pub fn resolve_via_storage<F>(resolver: F, target: &str) -> Result<Option<String>, StorageError>
    where
        F: Fn(&str) -> Result<Option<String>, StorageError>,
    {
        resolver(target)
    }
}

impl NoteLookup for NotesView {
    fn note_by_id(&self, note_id: &str) -> Option<NoteView> {
        self.by_id.get(note_id).cloned()
    }

    fn note_by_path(&self, path: &str) -> Option<NoteView> {
        let id = self.by_path.get(&normalize_path_key(path))?;
        self.by_id.get(id).cloned()
    }

    fn resolve_link(&self, target: &str) -> Option<String> {
        let key = normalize_path_key(target);
        self.by_path.get(&key).cloned()
    }
}

/// 路径归一化：去 `.md` / 首尾空白与 `/` / 小写（对齐 M1 `normalize_link_target`）。
fn normalize_path_key(path: &str) -> String {
    path.trim()
        .trim_matches('/')
        .trim_end_matches(".md")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{normalize_path_key, raw_note_to_view, NotesView};
    use menghunote_bases_core::context::NoteLookup;
    use menghunote_bases_core::value::Value;
    use menghunote_storage::{NoteRecordRaw, RawProperty};

    fn sample_raw(id: &str, title: &str, path: &str) -> NoteRecordRaw {
        NoteRecordRaw {
            note_id: id.to_owned(),
            title: title.to_owned(),
            path: path.to_owned(),
            body_md: "中文😀正文".to_owned(),
            properties: vec![RawProperty {
                key: "status".to_owned(),
                raw_value: "\"Done\"".to_owned(),
                key_range: Default::default(),
                value_range: Default::default(),
                line_range: Default::default(),
            }],
            ..NoteRecordRaw::default()
        }
    }

    #[test]
    fn converts_raw_to_typed_view() {
        let view = raw_note_to_view(&sample_raw("n1", "标题", "标题"));
        assert_eq!(view.note_id, "n1");
        assert_eq!(
            view.properties.get("status"),
            Some(&Value::Str("Done".to_owned()))
        );
        assert_eq!(view.size_bytes, "中文😀正文".len() as u64);
        assert!(view.ctime.is_none());
    }

    #[test]
    fn note_lookup_by_id_path_and_link() {
        let view = NotesView::from_raw(vec![
            sample_raw("n1", "Alpha", "Alpha"),
            sample_raw("n2", "Beta", "folder/Beta"),
        ]);
        assert_eq!(view.len(), 2);
        assert!(view.note_by_id("n1").is_some());
        assert!(view.note_by_path("alpha.md").is_some());
        assert_eq!(view.resolve_link("folder/beta").as_deref(), Some("n2"));
        assert_eq!(view.resolve_link("Beta").as_deref(), Some("n2"), "尾段匹配");
        assert!(view.note_by_path("missing").is_none());
    }

    #[test]
    fn ambiguous_paths_are_dropped() {
        // 两篇笔记同名 → path key 歧义 → 解析返回 None（不猜）。
        let view = NotesView::from_raw(vec![
            sample_raw("n1", "Same", "a/Same"),
            sample_raw("n2", "Same", "b/Same"),
        ]);
        assert!(view.resolve_link("Same").is_none());
    }

    #[test]
    fn normalization_strips_md_and_case() {
        assert_eq!(normalize_path_key("  /Folder/Note.md/ "), "folder/note");
    }
}
