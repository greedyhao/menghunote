//! rollup：跨笔记随机访问与 by_link 归一化（ADR 0027 §3.6 / F2 / §3.8）。
//!
//! `by_link` 复用 M1 `resolve_link_target` 的归一化口径（小写/去 .md/尾段匹配/
//! 同名歧义 None）：给定链接目标文本，从 typed 视图中解析出目标笔记。
//! `as_file` 只有命中**有效本地笔记**时才返回 File 值，否则错误态（与 core eval 一致）。

use menghunote_bases_core::context::{NoteLookup, NoteView};
use menghunote_bases_core::value::{FileRef, Value};

/// 归一化链接目标（与 M1 `normalize_link_target` 同口径）。
#[must_use]
pub fn normalize_link_target(target: &str) -> String {
    target
        .trim()
        .trim_matches('/')
        .trim_end_matches(".md")
        .to_lowercase()
}

/// 在 typed 视图中按链接目标解析笔记（by_link 主入口）。
///
/// 先精确匹配 path/title 归一化键，再尾段匹配；多命中歧义返回 `None`。
/// `NoteLookup` 返回 owned `NoteView`（core trait 契约），这里原样返回。
#[must_use]
pub fn by_link(lookup: &dyn NoteLookup, target: &str) -> Option<NoteView> {
    let normalized = normalize_link_target(target);
    if normalized.is_empty() {
        return None;
    }
    // NoteLookup 的 note_by_path 已实现「精确 + 尾段 + 歧义 None」口径。
    lookup.note_by_path(&normalized)
}

/// 链接目标 → File 值（命中有效本地笔记才返回，否则 `None`）。
#[must_use]
pub fn as_file(lookup: &dyn NoteLookup, target: &str) -> Option<Value> {
    by_link(lookup, target).map(|note| {
        Value::File(FileRef::new(
            note.note_id.clone(),
            note.title.clone(),
            note.path.clone(),
        ))
    })
}

/// 按 note_id 取 typed 笔记（跨笔记属性读取的 rollup 入口）。
#[must_use]
pub fn note_by_id(lookup: &dyn NoteLookup, note_id: &str) -> Option<NoteView> {
    lookup.note_by_id(note_id)
}

#[cfg(test)]
mod tests {
    use super::{as_file, by_link, normalize_link_target, note_by_id};
    use menghunote_bases_core::context::{NoNotes, NoteLookup, NoteView};
    use menghunote_bases_core::value::Value;
    use std::collections::HashMap;

    struct MapNotes(HashMap<String, NoteView>);
    impl NoteLookup for MapNotes {
        fn note_by_id(&self, id: &str) -> Option<NoteView> {
            self.0.get(id).cloned()
        }
        fn note_by_path(&self, path: &str) -> Option<NoteView> {
            let key = normalize_link_target(path);
            let mut matches: Vec<&NoteView> = self
                .0
                .values()
                .filter(|n| {
                    normalize_link_target(&n.path) == key
                        || normalize_link_target(&n.title) == key
                        || n.path.to_lowercase().ends_with(&format!("/{key}"))
                })
                .collect();
            matches.sort_by_key(|n| n.note_id.clone());
            if matches.len() == 1 {
                self.0.get(&matches[0].note_id).cloned()
            } else {
                None // 歧义不猜
            }
        }
        fn resolve_link(&self, target: &str) -> Option<String> {
            self.note_by_path(target).map(|n| n.note_id)
        }
    }

    fn fixture() -> MapNotes {
        let mut map = HashMap::new();
        map.insert(
            "n1".to_owned(),
            NoteView::new("n1", "Alpha", "folder/Alpha"),
        );
        MapNotes(map)
    }

    #[test]
    fn normalization_matches_m1() {
        assert_eq!(normalize_link_target("  /Folder/Note.md/ "), "folder/note");
        assert_eq!(normalize_link_target(""), "");
    }

    #[test]
    fn by_link_resolves_exact_and_tail() {
        let notes = fixture();
        assert!(by_link(&notes, "folder/Alpha.md").is_some());
        assert!(by_link(&notes, "Alpha").is_some(), "尾段匹配");
        assert!(by_link(&notes, "missing").is_none());
    }

    #[test]
    fn as_file_only_for_valid_local_note() {
        let notes = fixture();
        let Value::File(file) = as_file(&notes, "folder/Alpha.md").expect("应命中") else {
            panic!("应为 File");
        };
        assert_eq!(file.note_id, "n1");
        assert!(as_file(&notes, "missing").is_none());
    }

    #[test]
    fn no_notes_context_yields_none() {
        assert!(by_link(&NoNotes, "anything").is_none());
        assert!(note_by_id(&NoNotes, "anything").is_none());
    }
}
