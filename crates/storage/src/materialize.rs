//! 两阶段物化的 **B 事务**骨架：从固定 frontier 把正文写进 `notes.body_md`。
//!
//! 规则（ADR 0001 §3.4）：
//!
//! - B 只从**已持久化的固定 frontier**（本实现用 batch `seq` 表示）物化，
//!   不在事务里读「当前最新状态」，否则同一任务重跑会得到不同结果；
//! - 物化结果用 CAS 写入：`WHERE body_seq < :target_seq`。
//!   旧任务（target 更小）永远命中 0 行 → [`MaterializeOutcome::Stale`]，**不会覆盖新结果**；
//! - `projection_outbox` 只在成功物化到目标 seq 后清掉（且只清 `target_seq <= 已物化`）；
//! - 启动时 `body_frontier ≠ head_frontier`（或 body_seq 落后）必须重算，
//!   见 [`scan_stale_bodies`] / [`reconcile`]。

use std::time::{Duration, Instant};

use menghunote_markdown::doc_kind::{doc_kind, DocKind};
use menghunote_markdown::frontmatter::{self, Frontmatter};
use rusqlite::types::Value;

use crate::actor::Statement;
use crate::bases_dependency_edge::{edges_from_links, DependencyEdge};
use crate::error::StorageError;
use crate::links::{resolve_links, ResolvedLink};
use crate::store;
use crate::tags::{extract_tags, DerivedTag};
use crate::Vault;

/// 派生表写入的统一守卫：只有本篇的 `bases_seq` 已被守卫语句推进到目标水位，
/// 才允许改写派生表；旧任务（target 更小）因此不可能覆盖新结果。
const DERIVE_GUARD: &str =
    "EXISTS(SELECT 1 FROM notes WHERE note_id=?1 AND body_doc_id=?2 AND bases_seq=?3)";

/// `bases_seq` 守卫在单篇语句序列中的下标（紧跟 body CAS 之后）。
const BASES_GUARD_OFFSET: usize = 1;

/// 一篇需要重算正文投影的笔记。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleBody {
    /// 笔记 ID。
    pub note_id: String,
    /// 正文文档 ID。
    pub doc_id: String,
    /// 应该追到的 head seq。
    pub head_seq: u64,
    /// 当前物化水位。
    pub body_seq: u64,
}

/// B 事务的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaterializeOutcome {
    /// 已写入新的 body_md。
    Applied {
        /// 笔记 ID。
        note_id: String,
        /// 物化到哪个 seq。
        body_seq: u64,
        /// 物化出的正文长度（Unicode scalar）。
        body_scalars: u64,
    },
    /// 目标 seq 不比已有结果新，本次不写（旧任务不能覆盖新结果）。
    Stale {
        /// 笔记 ID。
        note_id: String,
        /// 库里已有的物化水位。
        body_seq: u64,
    },
}

/// B 事务各阶段耗时（单篇；bench/诊断用）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MaterializeStageTimings {
    /// 查固定 frontier（`end_frontier_at`）。
    pub frontier: Duration,
    /// Loro 重放/解码 + 应用 updates（`load_body_doc`）。
    pub loro_load: Duration,
    /// 取正文文本与 scalar 长度。
    pub text: Duration,
    /// SQL UPDATE + outbox DELETE + 事务提交。
    pub sql: Duration,
    /// 提交后发布事件。
    pub event: Duration,
}

impl MaterializeStageTimings {
    /// 各阶段总和。
    pub fn total(&self) -> Duration {
        self.frontier + self.loro_load + self.text + self.sql + self.event
    }
}

/// 批量物化的进度（每批一次）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterializeProgress {
    /// 已处理的笔记数（含失败/Stale）。
    pub done: usize,
    /// 总待处理笔记数。
    pub total: usize,
}

/// 批量物化汇总。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MaterializeSummary {
    /// 成功写入的篇数。
    pub materialized: usize,
    /// 目标不比已有结果新、未写的篇数。
    pub stale: usize,
    /// 准备或事务失败的篇数（失败批次继续处理）。
    pub failed: usize,
}

struct PreparedMaterialize {
    note_id: String,
    doc_id: String,
    target_seq: u64,
    frontier: Vec<u8>,
    body_text: String,
    body_scalars: u64,
    links: Vec<ResolvedLink>,
    frontmatter: Option<Frontmatter>,
    derived_tags: Vec<DerivedTag>,
    edges: Vec<DependencyEdge>,
    /// ADR 0027 §3.2：`.base` 文档不写 links/tags/edges，但照常缓存 frontmatter 与水位。
    is_base: bool,
}

/// 一篇物化的 SQL 计划：语句 + 两个 CAS 守卫的下标。
struct MaterializePlan {
    statements: Vec<Statement>,
    /// `notes.body_md` 的 CAS 语句下标（0）。
    body_guard: usize,
    /// `notes.bases_seq` 的守卫语句下标（1）。
    bases_guard: usize,
}

/// 一条待物化的 outbox 记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingProjection {
    /// 文档 ID。
    pub doc_id: String,
    /// 期望物化到的 seq。
    pub target_seq: u64,
    /// 关联的笔记（结构投影尚未建行时为 `None`）。
    pub note_id: Option<String>,
}

/// 从 `up_to_seq` 这个**固定 frontier** 物化一篇笔记的正文。
pub fn materialize_body(
    vault: &Vault,
    note_id: &str,
    doc_id: &str,
    up_to_seq: u64,
    peer_id: u64,
) -> Result<MaterializeOutcome, StorageError> {
    let mut timings = None;
    materialize_body_impl(vault, note_id, doc_id, up_to_seq, peer_id, &mut timings)
}

/// 带阶段计时的单篇物化（bench/诊断用；不改变语义）。
#[doc(hidden)]
pub fn materialize_body_profiled(
    vault: &Vault,
    note_id: &str,
    doc_id: &str,
    up_to_seq: u64,
    peer_id: u64,
) -> Result<(MaterializeOutcome, MaterializeStageTimings), StorageError> {
    let mut timings = Some(MaterializeStageTimings::default());
    let outcome = materialize_body_impl(vault, note_id, doc_id, up_to_seq, peer_id, &mut timings)?;
    Ok((outcome, timings.unwrap_or_default()))
}

fn materialize_body_impl(
    vault: &Vault,
    note_id: &str,
    doc_id: &str,
    up_to_seq: u64,
    peer_id: u64,
    timings: &mut Option<MaterializeStageTimings>,
) -> Result<MaterializeOutcome, StorageError> {
    if up_to_seq == 0 {
        // 还没有任何 durable batch，正文就是空串；仍走一次写入把 body_frontier 对齐。
        let current = store::load_body_state(vault, note_id)?;
        return Ok(MaterializeOutcome::Stale {
            note_id: note_id.to_owned(),
            body_seq: current.body_seq,
        });
    }

    let prepared = prepare_materialize(vault, note_id, doc_id, up_to_seq, peer_id, timings)?;
    write_prepared(vault, &prepared, timings)
}

fn prepare_materialize(
    vault: &Vault,
    note_id: &str,
    doc_id: &str,
    up_to_seq: u64,
    peer_id: u64,
    timings: &mut Option<MaterializeStageTimings>,
) -> Result<PreparedMaterialize, StorageError> {
    // 固定 frontier：取该 batch 落库时记录的 end_frontier，并从同样的重放边界取文本
    let started = Instant::now();
    let frontier = store::end_frontier_at(vault, doc_id, up_to_seq)?;
    add_stage(timings, |timings| timings.frontier += started.elapsed());

    let started = Instant::now();
    let (doc, _head) = store::load_body_doc(vault, doc_id, peer_id, Some(up_to_seq))?;
    add_stage(timings, |timings| timings.loro_load += started.elapsed());

    let started = Instant::now();
    let body_text = doc.text();
    let body_scalars = doc.scalar_len() as u64;
    let links = resolve_links(vault, note_id, &body_text)?;
    let frontmatter = frontmatter::parse(&body_text);
    let derived_tags = extract_tags(&body_text, frontmatter.as_ref());
    let edges = edges_from_links(&links);
    let title = load_note_title(vault, note_id)?;
    let is_base = doc_kind(&title) == DocKind::Base;
    add_stage(timings, |timings| timings.text += started.elapsed());

    Ok(PreparedMaterialize {
        note_id: note_id.to_owned(),
        doc_id: doc_id.to_owned(),
        target_seq: up_to_seq,
        frontier,
        body_text,
        body_scalars,
        links,
        frontmatter,
        derived_tags,
        edges,
        is_base,
    })
}

/// 读笔记标题（结构树当前值优先，回退 notes.title）。
///
/// `doc_kind` 判定必须用当前标题；结构树是标题权威，但测试/新建流程可能只有
/// notes 行，所以保留回退。缺行说明库不自洽，按损坏报错而不是猜一个标题。
fn load_note_title(vault: &Vault, note_id: &str) -> Result<String, StorageError> {
    let rows = vault.query(
        "SELECT COALESCE(t.title, n.title) AS title FROM notes n \
         LEFT JOIN tree t ON t.note_id = n.note_id AND t.deleted = 0 \
         WHERE n.note_id = ?1",
        &[Value::Text(note_id.to_owned())],
    )?;
    match rows.first().and_then(|row| row.first()) {
        Some(Value::Text(title)) => Ok(title.clone()),
        other => Err(StorageError::Corrupt {
            context: format!("notes/tree 里找不到 {note_id} 的标题：{other:?}"),
        }),
    }
}

fn materialize_statements(prepared: &PreparedMaterialize) -> Result<MaterializePlan, StorageError> {
    let note = Value::Text(prepared.note_id.clone());
    let doc = Value::Text(prepared.doc_id.clone());
    let seq = Value::Integer(i64_of(prepared.target_seq)?);
    // 派生表写入的统一守卫参数（?1 note_id / ?2 doc_id / ?3 target_seq）。
    let guard = || vec![note.clone(), doc.clone(), seq.clone()];

    let mut statements = vec![
        Statement::new(
            // body CAS 规则：
            //  - body_seq 落后 → 正常推进；
            //  - body_seq 相同但 frontier 不一致 → 允许重算修复（启动校验用）；
            //  - body_seq 更大（旧任务迟到）→ 一行都不命中，绝不覆盖新结果。
            // 同时把 bases_seq 置 0：只要正文被重算，下面的守卫必然命中，
            // 保证 frontmatter/tags/links/edges 与正文一起重建（旧库升级同理）。
            "UPDATE notes SET body_md = ?2, body_seq = ?3, body_frontier = ?4, bases_seq = 0 \
             WHERE note_id = ?1 AND body_doc_id = ?5 \
               AND (body_seq < ?3 \
                    OR (body_seq = ?3 AND (body_frontier IS NULL OR body_frontier <> ?4)))",
            vec![
                note.clone(),
                Value::Text(prepared.body_text.clone()),
                seq.clone(),
                Value::Blob(prepared.frontier.clone()),
                doc.clone(),
            ],
        ),
        Statement::new(
            // 独立的派生表水位守卫：body_seq 已追到 target 且 bases_seq 落后才进位。
            // 派生表写入成功与否以**这条语句**的 affected 行判定，不再只看 body_md 的。
            "UPDATE notes SET bases_seq = ?2 \
             WHERE note_id = ?1 AND body_seq >= ?2 AND bases_seq < ?2",
            vec![note.clone(), seq.clone()],
        ),
        Statement::new(
            "DELETE FROM projection_outbox WHERE doc_id = ?1 AND target_seq <= ?2",
            vec![doc.clone(), seq.clone()],
        ),
    ];
    debug_assert!(statements[BASES_GUARD_OFFSET]
        .sql
        .contains("SET bases_seq = ?2"));

    // links 是本地派生表：先清后插，和 body_md 同一个 B 事务提交。
    // DELETE 带守卫，旧任务不得清掉新结果；`.base` 文档同样清（防止历史脏行残留），
    // 但不重新插入任何链接。
    statements.push(Statement::new(
        format!("DELETE FROM links WHERE from_note_id = ?1 AND {DERIVE_GUARD}"),
        guard(),
    ));
    if !prepared.is_base {
        for link in &prepared.links {
            statements.push(Statement::new(
                format!(
                    "INSERT INTO links(from_note_id, start_byte, end_byte, to_note_id, target, kind, body_seq) \
                     SELECT ?1, ?4, ?5, ?6, ?7, ?8, ?3 WHERE {DERIVE_GUARD} \
                     ON CONFLICT(from_note_id, start_byte, target) DO UPDATE SET \
                       end_byte = excluded.end_byte, to_note_id = excluded.to_note_id, \
                       kind = excluded.kind, body_seq = excluded.body_seq"
                ),
                vec![
                    note.clone(),
                    doc.clone(),
                    seq.clone(),
                    Value::Integer(i64_of(link.span_start)?),
                    Value::Integer(i64_of(link.span_end)?),
                    link.to_note_id.clone().map_or(Value::Null, Value::Text),
                    Value::Text(link.target.clone()),
                    Value::Text(link.kind.as_str().to_owned()),
                ],
            ));
        }
    }

    // frontmatter 缓存：`.base` 也照常写（裁定 D：正文仍进索引，属性面板也要读）。
    let (fm_raw, fm_start, fm_end, fm_body_start) = match &prepared.frontmatter {
        Some(frontmatter) => {
            let raw = prepared
                .body_text
                .get(frontmatter.span.start..frontmatter.span.end)
                .unwrap_or("")
                .to_owned();
            (
                raw,
                frontmatter.span.start as i64,
                frontmatter.span.end as i64,
                frontmatter.body_start as i64,
            )
        }
        None => (String::new(), 0, 0, 0),
    };
    statements.push(Statement::new(
        format!("DELETE FROM note_frontmatter WHERE note_id = ?1 AND {DERIVE_GUARD}"),
        guard(),
    ));
    statements.push(Statement::new(
        format!(
            "INSERT INTO note_frontmatter(note_id, raw, span_start, span_end, body_start, bases_seq) \
             SELECT ?1, ?4, ?5, ?6, ?7, ?3 WHERE {DERIVE_GUARD} \
             ON CONFLICT(note_id) DO UPDATE SET raw = excluded.raw, \
               span_start = excluded.span_start, span_end = excluded.span_end, \
               body_start = excluded.body_start, bases_seq = excluded.bases_seq"
        ),
        vec![
            note.clone(),
            doc.clone(),
            seq.clone(),
            Value::Text(fm_raw),
            Value::Integer(fm_start),
            Value::Integer(fm_end),
            Value::Integer(fm_body_start),
        ],
    ));

    statements.push(Statement::new(
        format!("DELETE FROM note_frontmatter_prop WHERE note_id = ?1 AND {DERIVE_GUARD}"),
        guard(),
    ));
    if let Some(frontmatter) = &prepared.frontmatter {
        for (ordinal, property) in frontmatter.properties.iter().enumerate() {
            let ordinal = i64::try_from(ordinal).map_err(|_| StorageError::Corrupt {
                context: format!("frontmatter 属性下标 {ordinal} 超出 SQLite INTEGER 范围"),
            })?;
            statements.push(Statement::new(
                format!(
                    "INSERT INTO note_frontmatter_prop(note_id, ordinal, prop_key, raw_value, \
                     key_start, key_end, value_start, value_end, line_start, line_end) \
                     SELECT ?1, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12 WHERE {DERIVE_GUARD} \
                     ON CONFLICT(note_id, ordinal) DO UPDATE SET prop_key = excluded.prop_key, \
                       raw_value = excluded.raw_value, key_start = excluded.key_start, \
                       key_end = excluded.key_end, value_start = excluded.value_start, \
                       value_end = excluded.value_end, line_start = excluded.line_start, \
                       line_end = excluded.line_end"
                ),
                vec![
                    note.clone(),
                    doc.clone(),
                    seq.clone(),
                    Value::Integer(ordinal),
                    Value::Text(property.key.clone()),
                    Value::Text(property.value.clone()),
                    Value::Integer(property.key_range.start as i64),
                    Value::Integer(property.key_range.end as i64),
                    Value::Integer(property.value_range.start as i64),
                    Value::Integer(property.value_range.end as i64),
                    Value::Integer(property.line.start as i64),
                    Value::Integer(property.line.end as i64),
                ],
            ));
        }
    }

    // 派生标签：物理隔离于 note_tags（CRDT 权威），`.base` 不写。
    statements.push(Statement::new(
        format!("DELETE FROM note_tags_derived WHERE note_id = ?1 AND {DERIVE_GUARD}"),
        guard(),
    ));
    if !prepared.is_base {
        for tag in &prepared.derived_tags {
            statements.push(Statement::new(
                format!(
                    "INSERT INTO note_tags_derived(note_id, tag, source, start_byte, end_byte) \
                     SELECT ?1, ?4, ?5, ?6, ?7 WHERE {DERIVE_GUARD} \
                     ON CONFLICT(note_id, tag, source, start_byte) DO UPDATE SET \
                       end_byte = excluded.end_byte"
                ),
                vec![
                    note.clone(),
                    doc.clone(),
                    seq.clone(),
                    Value::Text(tag.tag.clone()),
                    Value::Text(tag.source.as_str().to_owned()),
                    Value::Integer(i64_of(tag.start_byte)?),
                    Value::Integer(i64_of(tag.end_byte)?),
                ],
            ));
        }
    }

    // 跨笔记依赖边：M1 只写 link/embed，重算接口在 T05 预留。
    statements.push(Statement::new(
        format!("DELETE FROM bases_dependency_edge WHERE from_note_id = ?1 AND {DERIVE_GUARD}"),
        guard(),
    ));
    if !prepared.is_base {
        for edge in &prepared.edges {
            statements.push(Statement::new(
                format!(
                    "INSERT INTO bases_dependency_edge\
                     (from_note_id, to_note_id, edge_kind, target, start_byte, end_byte, bases_seq) \
                     SELECT ?1, ?4, ?5, ?6, ?7, ?8, ?3 WHERE {DERIVE_GUARD} \
                     ON CONFLICT(from_note_id, start_byte, edge_kind, target) DO UPDATE SET \
                       to_note_id = excluded.to_note_id, end_byte = excluded.end_byte, \
                       bases_seq = excluded.bases_seq"
                ),
                vec![
                    note.clone(),
                    doc.clone(),
                    seq.clone(),
                    edge.to_note_id.clone().map_or(Value::Null, Value::Text),
                    Value::Text(edge.edge_kind.to_owned()),
                    Value::Text(edge.target.clone()),
                    Value::Integer(i64_of(edge.start_byte)?),
                    Value::Integer(i64_of(edge.end_byte)?),
                ],
            ));
        }
    }

    Ok(MaterializePlan {
        statements,
        body_guard: 0,
        bases_guard: BASES_GUARD_OFFSET,
    })
}

fn write_prepared(
    vault: &Vault,
    prepared: &PreparedMaterialize,
    timings: &mut Option<MaterializeStageTimings>,
) -> Result<MaterializeOutcome, StorageError> {
    let plan = materialize_statements(prepared)?;
    let started = Instant::now();
    let affected = vault.exec_transaction(&plan.statements, &[])?;
    add_stage(timings, |timings| timings.sql += started.elapsed());

    let body_updated = affected.get(plan.body_guard).copied().unwrap_or(0) == 1;
    let bases_updated = affected.get(plan.bases_guard).copied().unwrap_or(0) == 1;
    if body_updated || bases_updated {
        // 派生表写入成功以 bases_seq 守卫为主判据：旧库升级时 body_md 已经追平，
        // body CAS 命中 0 行，但 bases_seq 守卫命中 → 仍要发事件让上层重读派生表。
        // 提交成功之后才发通知：订阅者被唤醒时读到的一定是已提交的数据。
        let started = Instant::now();
        vault.publish_event(crate::StorageEvent::BodyMaterialized {
            note_id: prepared.note_id.clone(),
        });
        add_stage(timings, |timings| timings.event += started.elapsed());
        return Ok(MaterializeOutcome::Applied {
            note_id: prepared.note_id.clone(),
            body_seq: prepared.target_seq,
            body_scalars: prepared.body_scalars,
        });
    }

    // 两个守卫都没命中：body_seq / bases_seq 都已 >= up_to_seq（旧任务迟到）。
    let current = store::load_body_state(vault, &prepared.note_id)?;
    Ok(MaterializeOutcome::Stale {
        note_id: prepared.note_id.clone(),
        body_seq: current.body_seq,
    })
}

fn add_stage(
    timings: &mut Option<MaterializeStageTimings>,
    update: impl FnOnce(&mut MaterializeStageTimings),
) {
    if let Some(timings) = timings.as_mut() {
        update(timings);
    }
}

/// 启动扫描：找出正文或 Bases 派生表落后的笔记。
///
/// `bases_seq < body_seq` 覆盖两类场景：schema v5 升级后的旧库（bases_seq=0），
/// 以及正文已追平但派生表写入失败的半途状态——两者都要靠 B 事务重建。
pub fn scan_stale_bodies(vault: &Vault) -> Result<Vec<StaleBody>, StorageError> {
    let rows = vault.query(
        "SELECT n.note_id, n.body_doc_id, d.head_seq, n.body_seq, n.body_frontier, d.head_frontier \
         FROM notes n JOIN loro_docs d ON d.doc_id = n.body_doc_id \
         WHERE n.body_frontier IS NULL \
            OR n.body_frontier <> d.head_frontier \
            OR n.body_seq < d.head_seq \
            OR n.bases_seq < n.body_seq \
         ORDER BY n.note_id",
        &[],
    )?;

    let mut stale = Vec::with_capacity(rows.len());
    for row in &rows {
        stale.push(StaleBody {
            note_id: text_of(row, 0, "notes.note_id")?,
            doc_id: text_of(row, 1, "notes.body_doc_id")?,
            head_seq: integer_u64(row, 2, "loro_docs.head_seq")?,
            body_seq: integer_u64(row, 3, "notes.body_seq")?,
        });
    }
    Ok(stale)
}

/// 启动重算：把所有 stale 的正文按当前 head 重算一遍。
pub fn reconcile(vault: &Vault, peer_id: u64) -> Result<Vec<MaterializeOutcome>, StorageError> {
    let stale = scan_stale_bodies(vault)?;
    let mut outcomes = Vec::with_capacity(stale.len());
    for item in stale {
        outcomes.push(materialize_body(
            vault,
            &item.note_id,
            &item.doc_id,
            item.head_seq,
            peer_id,
        )?);
    }
    Ok(outcomes)
}

/// 批量重算：语义同 [`reconcile`]，但**每批一个 SQLite 事务**，每批回调一次进度。
///
/// 单篇准备失败或单批事务失败只计入 `failed`，继续处理后续批次；已提交的
/// 批次不受影响。`batch_size=0` 按 1 处理。
pub fn reconcile_batched(
    vault: &Vault,
    peer_id: u64,
    batch_size: usize,
    progress: &mut dyn FnMut(MaterializeProgress),
) -> Result<MaterializeSummary, StorageError> {
    let stale = scan_stale_bodies(vault)?;
    let total = stale.len();
    if total == 0 {
        progress(MaterializeProgress { done: 0, total: 0 });
        return Ok(MaterializeSummary::default());
    }

    let batch_size = batch_size.max(1);
    let mut summary = MaterializeSummary::default();
    let mut done = 0usize;

    for chunk in stale.chunks(batch_size) {
        let mut prepared = Vec::with_capacity(chunk.len());
        for item in chunk {
            if item.head_seq == 0 {
                // 与单篇 materialize_body(up_to_seq=0) 一致：没有 durable batch 时不写。
                summary.stale += 1;
                continue;
            }
            let mut no_profile = None;
            match prepare_materialize(
                vault,
                &item.note_id,
                &item.doc_id,
                item.head_seq,
                peer_id,
                &mut no_profile,
            ) {
                Ok(item) => prepared.push(item),
                Err(_) => summary.failed += 1,
            }
        }

        if !prepared.is_empty() {
            let mut statements = Vec::with_capacity(prepared.len() * 8);
            let mut guard_offsets = Vec::with_capacity(prepared.len());
            let mut statement_error = false;
            for item in &prepared {
                // bases_seq 守卫紧跟 body CAS；记录绝对下标供提交后判定。
                guard_offsets.push(statements.len() + BASES_GUARD_OFFSET);
                match materialize_statements(item) {
                    Ok(mut plan) => statements.append(&mut plan.statements),
                    Err(_) => {
                        statement_error = true;
                        break;
                    }
                }
            }

            if statement_error {
                summary.failed += prepared.len();
            } else {
                match vault.exec_transaction(&statements, &[]) {
                    Ok(affected) => {
                        for (index, item) in prepared.iter().enumerate() {
                            let bases_at = guard_offsets[index];
                            let body_updated =
                                affected.get(bases_at - 1).copied().unwrap_or(0) == 1;
                            let bases_updated = affected.get(bases_at).copied().unwrap_or(0) == 1;
                            if body_updated || bases_updated {
                                summary.materialized += 1;
                                vault.publish_event(crate::StorageEvent::BodyMaterialized {
                                    note_id: item.note_id.clone(),
                                });
                            } else {
                                summary.stale += 1;
                            }
                        }
                    }
                    Err(_) => {
                        // 整批回滚；已完成批次已经 commit，不受影响。
                        summary.failed += prepared.len();
                    }
                }
            }
        }

        done += chunk.len();
        progress(MaterializeProgress { done, total });
    }

    Ok(summary)
}

/// 读 `projection_outbox` 里所有待物化的文档。
pub fn pending_outbox(vault: &Vault) -> Result<Vec<PendingProjection>, StorageError> {
    let rows = vault.query(
        "SELECT o.doc_id, o.target_seq, n.note_id \
         FROM projection_outbox o LEFT JOIN notes n ON n.body_doc_id = o.doc_id \
         ORDER BY o.doc_id",
        &[],
    )?;

    let mut pending = Vec::with_capacity(rows.len());
    for row in &rows {
        pending.push(PendingProjection {
            doc_id: text_of(row, 0, "projection_outbox.doc_id")?,
            target_seq: integer_u64(row, 1, "projection_outbox.target_seq")?,
            note_id: match row.get(2) {
                Some(Value::Text(note_id)) => Some(note_id.clone()),
                Some(Value::Null) | None => None,
                other => {
                    return Err(StorageError::Corrupt {
                        context: format!("notes.note_id 读回异常：{other:?}"),
                    });
                }
            },
        });
    }
    Ok(pending)
}

/// B 物化器的一轮：处理 outbox 里所有能处理的条目（没有 note 行的跳过）。
pub fn project_pending(
    vault: &Vault,
    peer_id: u64,
) -> Result<Vec<MaterializeOutcome>, StorageError> {
    let mut outcomes = Vec::new();
    for pending in pending_outbox(vault)? {
        let Some(note_id) = pending.note_id else {
            continue;
        };
        outcomes.push(materialize_body(
            vault,
            &note_id,
            &pending.doc_id,
            pending.target_seq,
            peer_id,
        )?);
    }
    Ok(outcomes)
}

fn i64_of(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| StorageError::Corrupt {
        context: format!("数值 {value} 超出 SQLite INTEGER 范围"),
    })
}

fn integer_u64(row: &[Value], index: usize, field: &str) -> Result<u64, StorageError> {
    match row.get(index) {
        Some(Value::Integer(value)) if *value >= 0 => Ok(*value as u64),
        other => Err(StorageError::Corrupt {
            context: format!("{field} 读回异常：{other:?}"),
        }),
    }
}

fn text_of(row: &[Value], index: usize, field: &str) -> Result<String, StorageError> {
    match row.get(index) {
        Some(Value::Text(text)) => Ok(text.clone()),
        other => Err(StorageError::Corrupt {
            context: format!("{field} 读回异常：{other:?}"),
        }),
    }
}
