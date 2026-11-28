//! `[[` wiki 链接自动补全的**纯数据/匹配**层。
//!
//! 宿主（`AppShell`）把侧栏树投影成扁平的笔记索引（标题 + 目录路径），编辑器只读
//! 这份索引做前缀/包含匹配；不直接查 storage，也不在补全路径里创建/修改任何笔记。
//!
//! 匹配规则刻意保守：
//! - 空 query 返回全部（按标题/路径排序），方便刚输入 `[[` 时直接点选；
//! - 大小写不敏感；标题前缀 > 标题包含 > 标题模糊子序列 > 路径包含 > 路径模糊；
//! - 模糊 = query 的字符按顺序出现在候选里（不要求连续，Obsidian 同款手感）；
//! - 只返回笔记（目录不参与链接）；
//! - 最多 [`MAX_SUGGESTIONS`] 条，避免浮层过大。
//!
//! 插入时只写标题 `[[标题]]`，不写路径（同名笔记由用户继续输入路径消歧）。

use std::sync::{Arc, RwLock};

use menghunote_storage::TreeEntry;

/// 一条可补全的笔记。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiNote {
    /// 笔记标题（结构里的最新值）。
    pub title: String,
    /// 父目录路径（带结尾 `/`；根级为空串），例如 `00_Inbox/`。
    pub folder: String,
    /// 完整路径（`父目录/标题`，用于匹配与消歧展示）。
    pub path: String,
}

/// 宿主共享给编辑器的只读索引。
pub type SharedWikiIndex = Arc<RwLock<Vec<WikiNote>>>;

/// 最多展示的补全条数。
pub const MAX_SUGGESTIONS: usize = 8;

/// 把侧栏树投影成笔记索引（目录不进入结果）。
#[must_use]
pub fn build_wiki_index(tree: &[TreeEntry]) -> Vec<WikiNote> {
    let paths = crate::templates::node_paths(tree);
    let mut notes = Vec::new();
    for entry in tree {
        if !entry.is_note() || entry.title.is_empty() {
            continue;
        }
        let path = paths
            .get(&entry.node_id)
            .cloned()
            .unwrap_or_else(|| entry.title.clone());
        let folder = match path.rsplit_once('/') {
            Some((parent, _)) if !parent.is_empty() => format!("{parent}/"),
            _ => String::new(),
        };
        notes.push(WikiNote {
            title: entry.title.clone(),
            folder,
            path,
        });
    }
    notes.sort_by(|left, right| {
        left.title
            .to_lowercase()
            .cmp(&right.title.to_lowercase())
            .then_with(|| left.path.cmp(&right.path))
    });
    notes
}

/// 按输入前缀/包含/模糊子序列匹配笔记，返回稳定排序后的最近结果。
#[must_use]
pub fn match_notes(notes: &[WikiNote], query: &str) -> Vec<WikiNote> {
    let query = query.trim().to_lowercase();
    let query_chars: Vec<char> = query.chars().collect();
    let mut scored: Vec<(u8, &WikiNote)> = notes
        .iter()
        .filter_map(|note| {
            if query.is_empty() {
                return Some((5, note));
            }
            let title = note.title.to_lowercase();
            let path = note.path.to_lowercase();
            let score = if title.starts_with(&query) {
                0
            } else if title.contains(&query) {
                1
            } else if fuzzy_contains(&title, &query_chars) {
                2
            } else if path.contains(&query) {
                3
            } else if fuzzy_contains(&path, &query_chars) {
                4
            } else {
                return None;
            };
            Some((score, note))
        })
        .collect();
    scored.sort_by(|(left_score, left), (right_score, right)| {
        left_score.cmp(right_score).then_with(|| {
            left.title
                .to_lowercase()
                .cmp(&right.title.to_lowercase())
                .then_with(|| left.path.cmp(&right.path))
        })
    });
    scored
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|(_, note)| note.clone())
        .collect()
}

/// query 的字符是否按顺序出现在 `haystack` 里（不要求连续）。
fn fuzzy_contains(haystack: &str, query: &[char]) -> bool {
    if query.is_empty() {
        return true;
    }
    let mut index = 0usize;
    for ch in haystack.chars() {
        if ch == query[index] {
            index += 1;
            if index == query.len() {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{match_notes, WikiNote, MAX_SUGGESTIONS};

    fn note(title: &str, folder: &str) -> WikiNote {
        WikiNote {
            title: title.to_owned(),
            folder: folder.to_owned(),
            path: format!("{folder}{title}"),
        }
    }

    #[test]
    fn prefix_wins_over_contains_and_path() {
        let notes = vec![
            note("menghunote 部署", "00_Inbox/"),
            note("GNU 链接组", "10_References/"),
            note("nuttx 的适配", "00_Inbox/"),
        ];
        let matched = match_notes(&notes, "nu");
        assert_eq!(matched[0].title, "nuttx 的适配", "标题前缀优先");
        assert!(matched.iter().any(|item| item.title == "GNU 链接组"));
        assert!(matched.iter().any(|item| item.title == "menghunote 部署"));
        assert_eq!(
            match_notes(&notes, "nu").len(),
            3,
            "`nu` 应按子序列匹配全部三条"
        );
    }

    #[test]
    fn empty_query_returns_sorted_notes_and_caps_results() {
        let notes: Vec<_> = (0..MAX_SUGGESTIONS + 3)
            .map(|index| note(&format!("笔记{index:02}"), ""))
            .collect();
        let matched = match_notes(&notes, "");
        assert_eq!(matched.len(), MAX_SUGGESTIONS);
        assert_eq!(matched[0].title, "笔记00");
    }

    #[test]
    fn path_matches_when_title_does_not() {
        let notes = vec![note("部署", "30_Projects/Zephyr/")];
        assert_eq!(match_notes(&notes, "zephyr").len(), 1);
        assert_eq!(match_notes(&notes, "nuttx").len(), 0);
    }
}
