//! `file.*` 只读查询层（ADR 0027 §6.1-B：五字段全进 v1）。
//!
//! 设计要点：
//! - 同一套函数走 [`crate::Vault`]（写 actor 的只读命令）与 [`crate::ReadSnapshot`]
//!   （独立只读连接，WAL 下不阻塞写）两条连接，靠私有的 [`BasesQuery`] 抽象；
//! - 所有返回都是 M1 的 **raw 表示**（原文 + span），不做 typed 推断；
//! - `file.tags` 合并 `note_tags`（CRDT 权威）∪ `note_tags_derived`（正文/属性抽取），
//!   按 `normalize_tag` 去重；`hasTag` 的嵌套边界只认 `/`，`ab` 不命中 `a`；
//! - `file.backlinks` 的预算数值/文案由 §6-12 拍板，M1 只留签名，不编造。

use std::collections::{HashMap, HashSet};

use rusqlite::types::Value;

use crate::actor::Row;
use crate::bases_value::{
    ByteRange, DependencyEdgeView, LinkKindView, LinkRefView, NoteRecordRaw, RawProperty, TagRef,
    TagSourceView,
};
use crate::error::StorageError;
use crate::read_snapshot::ReadSnapshot;
use crate::structure::normalize_tag;
use crate::Vault;

/// 仅用于把 [`BasesQuery`] 封成外部不可实现的内部trait（sealed pattern）。
mod sealed {
    /// 对外不可见的标记。
    pub trait Sealed {}
}

impl sealed::Sealed for Vault {}
impl sealed::Sealed for ReadSnapshot {}

/// 读接口的内部连接抽象：Vault 与只读快照双实现。
///
/// sealed 保证外部 crate 不能实现它，方法也不承诺稳定；公开 API 只暴露
/// 下面的 `note_*` / `file_*` 函数。
#[doc(hidden)]
pub trait BasesQuery: sealed::Sealed {
    /// 执行只读查询并返回按列排列的行。
    #[doc(hidden)]
    fn bq_query(&self, sql: &str, params: &[Value]) -> Result<Vec<Row>, StorageError>;
}

impl BasesQuery for Vault {
    fn bq_query(&self, sql: &str, params: &[Value]) -> Result<Vec<Row>, StorageError> {
        self.query(sql, params)
    }
}

impl BasesQuery for ReadSnapshot {
    fn bq_query(&self, sql: &str, params: &[Value]) -> Result<Vec<Row>, StorageError> {
        self.query(sql, params)
    }
}

/// 反向链接预算的状态标记（数值与文案都待 §6-12 拍板）。
pub const BACKLINKS_BUDGET_PENDING: &str = "PENDING_§6-12";

/// `file.backlinks` 的资源预算（ADR §3.8 / §6 未决 12）。
///
/// `max_rows = 0` 表示**尚未拍板**，不是"无限制"：M1 的 [`file_backlinks`]
/// 不应用任何截断，只在签名上留位；后续 §6-12 定数值后再接入。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BacklinksBudget {
    /// 最大返回行数；`0` = PENDING_§6-12。
    pub max_rows: usize,
    /// 超预算时的提示文案；空串 = PENDING_§6-12（不编造用户可见文案）。
    pub notice: String,
}

/// 按 note_id 读一篇完整的 raw 记录（求值上下文的随机访问入口）。
pub fn note_by_id<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
) -> Result<Option<NoteRecordRaw>, StorageError> {
    let rows = q.bq_query(
        "SELECT n.note_id, COALESCE(t.title, n.title), COALESCE(n.body_md, ''), n.bases_seq \
         FROM notes n LEFT JOIN tree t ON t.note_id = n.note_id AND t.deleted = 0 \
         WHERE n.note_id = ?1",
        &[Value::Text(note_id.to_owned())],
    )?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let title = text_at(row, 1, "title")?;
    let path = tree_paths(q)?
        .get(note_id)
        .map_or_else(|| title.clone(), |(path, _)| path.clone());
    let body_md = text_at(row, 2, "notes.body_md")?;
    let bases_seq = u64_at(row, 3, "notes.bases_seq")?;

    let fm_rows = q.bq_query(
        "SELECT raw, span_start, span_end, body_start FROM note_frontmatter WHERE note_id = ?1",
        &[Value::Text(note_id.to_owned())],
    )?;
    let (frontmatter_raw, frontmatter_span, body_start) = match fm_rows.first() {
        Some(row) => (
            text_at(row, 0, "note_frontmatter.raw")?,
            ByteRange::new(u64_at(row, 1, "span_start")?, u64_at(row, 2, "span_end")?),
            u64_at(row, 3, "body_start")?,
        ),
        None => (String::new(), ByteRange::default(), 0),
    };

    Ok(Some(NoteRecordRaw {
        note_id: text_at(row, 0, "notes.note_id")?,
        title,
        path,
        body_md,
        frontmatter_raw,
        frontmatter_span,
        body_start,
        properties: file_properties(q, note_id)?,
        tags: file_tags(q, note_id)?,
        links: file_links(q, note_id)?,
        embeds: file_embeds(q, note_id)?,
        backlinks: file_backlinks(q, note_id, &BacklinksBudget::default())?,
        bases_seq,
    }))
}

/// 按树路径（或标题）读一篇 raw 记录；找不到返回 `None`。
pub fn note_by_path<Q: BasesQuery + ?Sized>(
    q: &Q,
    path: &str,
) -> Result<Option<NoteRecordRaw>, StorageError> {
    let found = tree_paths(q)?
        .into_iter()
        .find(|(_, (note_path, title))| {
            note_path == path || title == path || note_path.eq_ignore_ascii_case(path)
        })
        .map(|(note_id, _)| note_id);
    // 结构树尚未投影（或已删除节点）时回退到 notes.title：新建笔记在 B 物化阶段
    // 就可能被调用方按标题查询，不能因为没有 tree 行就返回 None。
    let found = match found {
        Some(note_id) => Some(note_id),
        None => {
            let rows = q.bq_query(
                "SELECT note_id FROM notes WHERE title = ?1 AND deleted = 0",
                &[Value::Text(path.to_owned())],
            )?;
            rows.first().and_then(|row| match row.first() {
                Some(Value::Text(note_id)) => Some(note_id.clone()),
                _ => None,
            })
        }
    };
    match found {
        Some(note_id) => note_by_id(q, &note_id),
        None => Ok(None),
    }
}

/// 把 wiki/embed 目标解析到 note_id：路径全匹配、标题匹配或路径尾段匹配。
///
/// 与 links 物化用的路径解析同口径（小写比较、去 `.md`、可省略父路径）；
/// 空目标返回 `None`（"指向当前笔记"由调用方按上下文处理）。
pub fn resolve_link_target<Q: BasesQuery + ?Sized>(
    q: &Q,
    target: &str,
) -> Result<Option<String>, StorageError> {
    let normalized = normalize_link_target(target);
    if normalized.is_empty() {
        return Ok(None);
    }
    let mut best: Option<(u8, usize, String)> = None;
    for (note_id, (path, title)) in tree_paths(q)? {
        let path = path.to_lowercase();
        let title = title.to_lowercase();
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
        match &best {
            None => best = Some((score, length, note_id)),
            Some((best_score, best_len, best_id)) => {
                if (score, length) < (*best_score, *best_len) {
                    best = Some((score, length, note_id));
                } else if (score, length) == (*best_score, *best_len) && *best_id != note_id {
                    // 同名歧义与物化侧一致：不猜，返回未解析。
                    return Ok(None);
                }
            }
        }
    }
    Ok(best.map(|(_, _, note_id)| note_id))
}

/// 全量 raw frontmatter 属性（file.properties）。
pub fn file_properties<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
) -> Result<Vec<RawProperty>, StorageError> {
    let rows = q.bq_query(
        "SELECT prop_key, raw_value, key_start, key_end, value_start, value_end, line_start, line_end \
         FROM note_frontmatter_prop WHERE note_id = ?1 ORDER BY ordinal",
        &[Value::Text(note_id.to_owned())],
    )?;
    rows.iter()
        .map(|row| {
            Ok(RawProperty {
                key: text_at(row, 0, "prop_key")?,
                raw_value: text_at(row, 1, "raw_value")?,
                key_range: ByteRange::new(u64_at(row, 2, "key_start")?, u64_at(row, 3, "key_end")?),
                value_range: ByteRange::new(
                    u64_at(row, 4, "value_start")?,
                    u64_at(row, 5, "value_end")?,
                ),
                line_range: ByteRange::new(
                    u64_at(row, 6, "line_start")?,
                    u64_at(row, 7, "line_end")?,
                ),
            })
        })
        .collect()
}

/// 合并后的标签（file.tags）：CRDT 权威表 ∪ 派生表，按归一化名去重。
pub fn file_tags<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
) -> Result<Vec<TagRef>, StorageError> {
    let rows = q.bq_query(
        "SELECT d.tag, d.source, d.start_byte, d.end_byte FROM note_tags_derived d \
         WHERE d.note_id = ?1 \
         UNION ALL \
         SELECT t.normalized_name, 'crdt', 0, 0 FROM note_tags nt \
         JOIN tags t ON t.tag_id = nt.tag_id WHERE nt.note_id = ?1",
        &[Value::Text(note_id.to_owned())],
    )?;
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let name = normalize_tag(&text_at(&row, 0, "tag")?);
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        let source = match text_at(&row, 1, "source")?.as_str() {
            "inline" => TagSourceView::Inline,
            "frontmatter" => TagSourceView::Frontmatter,
            "crdt" => TagSourceView::Crdt,
            other => {
                return Err(StorageError::Corrupt {
                    context: format!("未知的标签来源：{other}"),
                });
            }
        };
        out.push(TagRef {
            name,
            span: ByteRange::new(u64_at(&row, 2, "start_byte")?, u64_at(&row, 3, "end_byte")?),
            source,
        });
    }
    Ok(out)
}

/// `file.hasTag("a")`：同时命中 `#a` 与 `#a/b`，但 **`ab` 不命中 `a`**（边界只认 `/`）。
pub fn file_has_tag<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
    tag: &str,
) -> Result<bool, StorageError> {
    let wanted = normalize_tag(tag);
    if wanted.is_empty() {
        return Ok(false);
    }
    let nested_prefix = format!("{wanted}/");
    for tag_ref in file_tags(q, note_id)? {
        if tag_ref.name == wanted || tag_ref.name.starts_with(&nested_prefix) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 出链（file.links，kind=wiki）。
pub fn file_links<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
) -> Result<Vec<LinkRefView>, StorageError> {
    links_of_kind(q, note_id, LinkKindView::Wiki)
}

/// 嵌入（file.embeds，kind=embed）。
pub fn file_embeds<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
) -> Result<Vec<LinkRefView>, StorageError> {
    links_of_kind(q, note_id, LinkKindView::Embed)
}

fn links_of_kind<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
    kind: LinkKindView,
) -> Result<Vec<LinkRefView>, StorageError> {
    let kind_sql = match kind {
        LinkKindView::Wiki => "wiki",
        LinkKindView::Embed => "embed",
    };
    let rows = q.bq_query(
        "SELECT target, to_note_id, start_byte, end_byte FROM links \
         WHERE from_note_id = ?1 AND kind = ?2 ORDER BY start_byte",
        &[
            Value::Text(note_id.to_owned()),
            Value::Text(kind_sql.to_owned()),
        ],
    )?;
    rows.iter()
        .map(|row| {
            Ok(LinkRefView {
                target: text_at(row, 0, "links.target")?,
                to_note_id: opt_text_at(row, 1, "links.to_note_id")?,
                span: ByteRange::new(u64_at(row, 2, "start_byte")?, u64_at(row, 3, "end_byte")?),
                kind,
            })
        })
        .collect()
}

/// 反向链接（file.backlinks）。
///
/// `budget` 的数值与文案仍是 `PENDING_§6-12`，M1 不做截断；参数只用于占住 API 形状。
pub fn file_backlinks<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
    _budget: &BacklinksBudget,
) -> Result<Vec<LinkRefView>, StorageError> {
    let rows = q.bq_query(
        "SELECT l.target, l.from_note_id, l.start_byte, l.end_byte, l.kind \
         FROM links l JOIN tree t ON t.note_id = l.from_note_id AND t.deleted = 0 \
         WHERE l.to_note_id = ?1 ORDER BY t.title, l.start_byte",
        &[Value::Text(note_id.to_owned())],
    )?;
    rows.iter()
        .map(|row| {
            let kind = match text_at(row, 4, "links.kind")?.as_str() {
                "wiki" => LinkKindView::Wiki,
                "embed" => LinkKindView::Embed,
                other => {
                    return Err(StorageError::Corrupt {
                        context: format!("未知的 links.kind：{other}"),
                    });
                }
            };
            Ok(LinkRefView {
                target: text_at(row, 0, "links.target")?,
                to_note_id: Some(text_at(row, 1, "links.from_note_id")?),
                span: ByteRange::new(u64_at(row, 2, "start_byte")?, u64_at(row, 3, "end_byte")?),
                kind,
            })
        })
        .collect()
}

/// 从某篇笔记出发的依赖边（M2 即时失效图的输入）。
pub fn edges_from<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
) -> Result<Vec<DependencyEdgeView>, StorageError> {
    query_edges(
        q,
        "SELECT from_note_id, to_note_id, edge_kind, target, start_byte, end_byte \
         FROM bases_dependency_edge WHERE from_note_id = ?1 ORDER BY start_byte, edge_kind",
        note_id,
    )
}

/// 指向某篇笔记的依赖边（被链接笔记变更 → 失效引用它的行）。
pub fn edges_to<Q: BasesQuery + ?Sized>(
    q: &Q,
    note_id: &str,
) -> Result<Vec<DependencyEdgeView>, StorageError> {
    query_edges(
        q,
        "SELECT from_note_id, to_note_id, edge_kind, target, start_byte, end_byte \
         FROM bases_dependency_edge WHERE to_note_id = ?1 ORDER BY from_note_id, start_byte",
        note_id,
    )
}

fn query_edges<Q: BasesQuery + ?Sized>(
    q: &Q,
    sql: &str,
    note_id: &str,
) -> Result<Vec<DependencyEdgeView>, StorageError> {
    let rows = q.bq_query(sql, &[Value::Text(note_id.to_owned())])?;
    rows.iter()
        .map(|row| {
            Ok(DependencyEdgeView {
                from_note_id: text_at(row, 0, "from_note_id")?,
                to_note_id: opt_text_at(row, 1, "to_note_id")?,
                edge_kind: text_at(row, 2, "edge_kind")?,
                target: text_at(row, 3, "target")?,
                span: ByteRange::new(u64_at(row, 4, "start_byte")?, u64_at(row, 5, "end_byte")?),
            })
        })
        .collect()
}

/// 构建 note_id → (树路径, 当前标题)；无树节点时调用方回退标题。
fn tree_paths<Q: BasesQuery + ?Sized>(
    q: &Q,
) -> Result<HashMap<String, (String, String)>, StorageError> {
    let rows = q.bq_query(
        "SELECT node_id, parent_id, note_id, title FROM tree WHERE deleted = 0",
        &[],
    )?;
    let mut parents: HashMap<String, Option<String>> = HashMap::new();
    let mut titles: HashMap<String, String> = HashMap::new();
    let mut note_nodes: Vec<(String, String)> = Vec::new();
    for row in &rows {
        let node_id = text_at(row, 0, "tree.node_id")?;
        parents.insert(node_id.clone(), opt_text_at(row, 1, "tree.parent_id")?);
        titles.insert(node_id.clone(), text_at(row, 3, "tree.title")?);
        if let Some(note_id) = opt_text_at(row, 2, "tree.note_id")? {
            note_nodes.push((note_id, node_id));
        }
    }

    let mut out = HashMap::with_capacity(note_nodes.len());
    for (note_id, node_id) in note_nodes {
        let mut path = Vec::new();
        let mut current = Some(node_id.as_str());
        let mut guard = 0usize;
        while let Some(id) = current {
            guard += 1;
            if guard > 64 {
                break;
            }
            let Some(title) = titles.get(id) else { break };
            path.push(title.clone());
            current = parents.get(id).and_then(|parent| parent.as_deref());
        }
        path.reverse();
        let title = titles
            .get(&node_id)
            .cloned()
            .unwrap_or_else(|| path.last().cloned().unwrap_or_default());
        out.insert(note_id, (path.join("/"), title));
    }
    Ok(out)
}

/// 链接目标归一化：去首尾空白、去 `.md`、去两侧 `/`、小写。
fn normalize_link_target(target: &str) -> String {
    target
        .trim()
        .trim_end_matches(".md")
        .trim_matches('/')
        .to_lowercase()
}

fn text_at(row: &Row, index: usize, field: &str) -> Result<String, StorageError> {
    match row.get(index) {
        Some(Value::Text(value)) => Ok(value.clone()),
        other => Err(StorageError::Corrupt {
            context: format!("{field} 读回异常：{other:?}"),
        }),
    }
}

fn opt_text_at(row: &Row, index: usize, field: &str) -> Result<Option<String>, StorageError> {
    match row.get(index) {
        Some(Value::Text(value)) => Ok(Some(value.clone())),
        Some(Value::Null) | None => Ok(None),
        other => Err(StorageError::Corrupt {
            context: format!("{field} 读回异常：{other:?}"),
        }),
    }
}

fn u64_at(row: &Row, index: usize, field: &str) -> Result<u64, StorageError> {
    match row.get(index) {
        Some(Value::Integer(value)) if *value >= 0 => Ok(*value as u64),
        other => Err(StorageError::Corrupt {
            context: format!("{field} 读回异常：{other:?}"),
        }),
    }
}
