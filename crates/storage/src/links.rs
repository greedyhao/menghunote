//! 正文 wiki 链接的本地派生投影（L2）。
//!
//! `links` 表是**本地派生**：正文 durable 之后的 B 事务里按解析结果重建，
//! 不同步、不参与裁决。`to_note_id` 用当前结构树解析，解析不到写 `NULL`。

use std::collections::HashMap;

use menghunote_markdown::{parse as parse_markdown, ConstructKind, ParsedMarkdown, Span, WikiLink};

use crate::error::StorageError;
use crate::Vault;
use rusqlite::types::Value;

/// links 表里的两种 kind（v5 触发器只允许这两个值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum LinkKind {
    /// `[[目标]]`  wiki 链接。
    Wiki,
    /// `![[目标]]` 嵌入。
    Embed,
}

impl LinkKind {
    /// 写库用的稳定字符串。
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Wiki => "wiki",
            Self::Embed => "embed",
        }
    }
}

/// 一条已解析的链接或嵌入（wiki 与 embed 共用 links 表，靠 kind 区分）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedLink {
    /// 完整源码区间起点（含 `[[` / `![[`）。
    pub span_start: u64,
    /// 完整源码区间终点（不含）。
    pub span_end: u64,
    /// 目标原文（`#heading` / `|alias` 之前）。
    pub target: String,
    /// 解析到的笔记（未解析 = None）。
    pub to_note_id: Option<String>,
    /// 链接种类。
    pub kind: LinkKind,
}

/// 反向链接查询结果（展示用公开投影）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlink {
    /// 来源笔记 ID。
    pub from_note_id: String,
    /// 来源笔记标题（结构树当前标题）。
    pub from_title: String,
    /// 链接在来源正文里的起始字节。
    pub start_byte: u64,
    /// 目标原文。
    pub target: String,
}

#[derive(Debug, Clone)]
struct Node {
    parent: Option<String>,
    note_id: Option<String>,
    title: String,
}

/// 解析正文里的 wiki 链接 **和** embed（`![[目标]]`），按源码顺序返回。
///
/// markdown crate 明确不支持 `![[...]]`（当普通文本，只有整行 `.excalidraw` 例外），
/// 因此这里在 `ParsedMarkdown` 的原子块信息之上做一次保守的 embed 扫描；
/// 两者共用同一套路径解析，保证 wiki/embed 的目标解析口径一致。
pub(crate) fn resolve_links(
    vault: &Vault,
    current_note_id: &str,
    source: &str,
) -> Result<Vec<ResolvedLink>, StorageError> {
    let parsed = parse_markdown(source);
    let embeds = scan_embeds(source, &parsed);
    if parsed.wiki_links.is_empty() && embeds.is_empty() {
        return Ok(Vec::new());
    }

    let tree = load_tree(vault)?;
    let notes = note_paths(&tree);
    let mut out = Vec::with_capacity(parsed.wiki_links.len() + embeds.len());
    for link in &parsed.wiki_links {
        out.push(resolve_one(
            source,
            link,
            LinkKind::Wiki,
            current_note_id,
            &notes,
        ));
    }
    for embed in &embeds {
        out.push(resolve_one(
            source,
            embed,
            LinkKind::Embed,
            current_note_id,
            &notes,
        ));
    }
    out.sort_by_key(|link| (link.span_start, link.span_end, link.kind.as_str()));
    Ok(out)
}

/// 把一条 WikiLink 元数据（wiki 或 embed 共用）解析成写库记录。
fn resolve_one(
    source: &str,
    link: &WikiLink,
    kind: LinkKind,
    current_note_id: &str,
    notes: &[(String, String, String)],
) -> ResolvedLink {
    let target = source
        .get(link.target.start..link.target.end)
        .unwrap_or("")
        .trim()
        .to_owned();
    let normalized = normalize_target(&target);
    let to_note_id = if normalized.is_empty() {
        Some(current_note_id.to_owned())
    } else {
        resolve_target(notes, &normalized)
    };
    ResolvedLink {
        span_start: link.span.start as u64,
        span_end: link.span.end as u64,
        target,
        to_note_id,
        kind,
    }
}

/// 保守扫描 `![[目标#标题|别名]]`；span 含前导 `!`。
///
/// 排除规则与 markdown 的 wiki 扫描一致：单行、非代码块/表格/HTML、非行内代码、
/// 非转义、不嵌套。这里返回 [`WikiLink`] 只是复用其「target/heading/alias span」
/// 形状，不代表 markdown crate 认它是 wiki 链接。
fn scan_embeds(source: &str, parsed: &ParsedMarkdown) -> Vec<WikiLink> {
    let bytes = source.as_bytes();
    let mut excluded: Vec<Span> = parsed.opaque_spans().collect();
    excluded.extend(
        parsed
            .constructs
            .iter()
            .filter(|construct| construct.kind == ConstructKind::InlineCode)
            .map(|construct| construct.span),
    );

    let mut out = Vec::new();
    let mut index = 0usize;
    while index + 3 <= bytes.len() {
        if &bytes[index..index + 3] != b"![[" {
            index += 1;
            continue;
        }
        let mut slashes = 0usize;
        let mut cursor = index;
        while cursor > 0 && bytes[cursor - 1] == b'\\' {
            slashes += 1;
            cursor -= 1;
        }
        if slashes % 2 == 1 {
            index += 1;
            continue;
        }

        let mut close = None;
        let mut inner = index + 3;
        while inner + 1 < bytes.len() {
            if bytes[inner] == b']' && bytes[inner + 1] == b']' {
                close = Some(inner);
                break;
            }
            if bytes[inner] == b'\n'
                || (bytes[inner] == b'[' && bytes.get(inner + 1) == Some(&b'['))
            {
                break;
            }
            inner += 1;
        }
        let Some(close) = close else {
            index += 1;
            continue;
        };
        let span = Span::new(index, close + 2);
        if excluded
            .iter()
            .any(|atomic| atomic.start <= span.start && span.end <= atomic.end)
            || !source.is_char_boundary(index)
            || !source.is_char_boundary(span.end)
        {
            index = close + 2;
            continue;
        }

        let inner_end = close;
        let alias_at = (index + 3..inner_end).find(|&at| bytes[at] == b'|');
        let target_end = alias_at.unwrap_or(inner_end);
        let heading_at = (index + 3..target_end).find(|&at| bytes[at] == b'#');
        let target_raw_end = heading_at.unwrap_or(target_end);
        let target = trim_source_span(source, Span::new(index + 3, target_raw_end));
        if target.is_empty() {
            index = close + 2;
            continue;
        }

        out.push(WikiLink {
            span,
            target,
            heading: heading_at.map(|at| trim_source_span(source, Span::new(at + 1, target_end))),
            alias: alias_at.map(|at| trim_source_span(source, Span::new(at + 1, inner_end))),
            display: target,
        });
        index = close + 2;
    }
    out
}

/// 去掉源码区间两端的 ASCII 空白（只动字节，不产生新文本）。
fn trim_source_span(source: &str, span: Span) -> Span {
    let bytes = source.as_bytes();
    let mut start = span.start.min(bytes.len());
    let mut end = span.end.min(bytes.len()).max(start);
    while start < end && matches!(bytes[start], b' ' | b'\t') {
        start += 1;
    }
    while end > start && matches!(bytes[end - 1], b' ' | b'\t') {
        end -= 1;
    }
    Span::new(start, end)
}

/// 查某篇笔记的反向链接（来源标题取结构树当前值）。
pub fn list_backlinks(vault: &Vault, to_note_id: &str) -> Result<Vec<Backlink>, StorageError> {
    let rows = vault.query(
        "SELECT l.from_note_id, t.title, l.start_byte, l.target \
         FROM links l JOIN tree t ON t.note_id = l.from_note_id AND t.deleted = 0 \
         WHERE l.to_note_id = ?1 AND l.kind = 'wiki' \
         ORDER BY t.title, l.start_byte, l.target",
        &[Value::Text(to_note_id.to_owned())],
    )?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(Backlink {
            from_note_id: text_of(&row, 0, "links.from_note_id")?,
            from_title: text_of(&row, 1, "tree.title")?,
            start_byte: u64_of(&row, 2, "links.start_byte")?,
            target: text_of(&row, 3, "links.target")?,
        });
    }
    Ok(out)
}

fn load_tree(vault: &Vault) -> Result<HashMap<String, Node>, StorageError> {
    let rows = vault.query(
        "SELECT t.node_id, t.parent_id, t.note_id, t.title \
         FROM tree t WHERE t.deleted = 0",
        &[],
    )?;
    let mut nodes = HashMap::with_capacity(rows.len());
    for row in rows {
        let node_id = text_of(&row, 0, "tree.node_id")?;
        let parent = optional_text(&row, 1, "tree.parent_id")?;
        let note_id = optional_text(&row, 2, "tree.note_id")?;
        let title = text_of(&row, 3, "tree.title")?;
        nodes.insert(
            node_id,
            Node {
                parent,
                note_id,
                title,
            },
        );
    }
    Ok(nodes)
}

fn note_paths(nodes: &HashMap<String, Node>) -> Vec<(String, String, String)> {
    let mut notes = Vec::new();
    for node in nodes.values() {
        let Some(note_id) = &node.note_id else {
            continue;
        };
        let mut path = vec![node.title.clone()];
        let mut current = node.parent.as_deref();
        let mut guard = 0usize;
        while let Some(parent_id) = current {
            guard += 1;
            if guard > 64 {
                break;
            }
            let Some(parent) = nodes.get(parent_id) else {
                break;
            };
            path.push(parent.title.clone());
            current = parent.parent.as_deref();
        }
        path.reverse();
        notes.push((
            note_id.clone(),
            path.join("/").to_lowercase(),
            node.title.to_lowercase(),
        ));
    }
    notes
}

fn resolve_target(notes: &[(String, String, String)], normalized: &str) -> Option<String> {
    let mut best: Option<(u8, usize, &str)> = None;
    let mut ambiguous = false;
    for (note_id, path, title) in notes {
        let score = if path == normalized {
            0
        } else if !normalized.contains('/') && title == normalized {
            1
        } else if path.ends_with(&format!("/{normalized}")) {
            2
        } else {
            continue;
        };
        let length = path.chars().count();
        match best {
            None => {
                best = Some((score, length, note_id));
                ambiguous = false;
            }
            Some((best_score, best_len, best_id)) => {
                if (score, length) < (best_score, best_len) {
                    best = Some((score, length, note_id));
                    ambiguous = false;
                } else if (score, length) == (best_score, best_len) && note_id != best_id {
                    ambiguous = true;
                }
            }
        }
    }
    if ambiguous {
        return None;
    }
    best.map(|(_, _, note_id)| note_id.to_owned())
}

fn normalize_target(target: &str) -> String {
    target
        .trim()
        .trim_end_matches(".md")
        .trim_matches('/')
        .to_lowercase()
}

fn text_of(row: &[Value], index: usize, field: &str) -> Result<String, StorageError> {
    match row.get(index) {
        Some(Value::Text(text)) => Ok(text.clone()),
        other => Err(StorageError::Corrupt {
            context: format!("{field} 读回异常：{other:?}"),
        }),
    }
}

fn optional_text(row: &[Value], index: usize, field: &str) -> Result<Option<String>, StorageError> {
    match row.get(index) {
        Some(Value::Text(text)) => Ok(Some(text.clone())),
        Some(Value::Null) | None => Ok(None),
        other => Err(StorageError::Corrupt {
            context: format!("{field} 读回异常：{other:?}"),
        }),
    }
}

fn u64_of(row: &[Value], index: usize, field: &str) -> Result<u64, StorageError> {
    match row.get(index) {
        Some(Value::Integer(value)) => u64::try_from(*value).map_err(|_| StorageError::Corrupt {
            context: format!("{field} 必须是非负整数：{value}"),
        }),
        other => Err(StorageError::Corrupt {
            context: format!("{field} 读回异常：{other:?}"),
        }),
    }
}
