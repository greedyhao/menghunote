//! 回收站的**彻底删除**：SQL 投影清理（结构侧由 `StructureDoc::purge_node` 先做）。
//!
//! 语义边界（ADR 0001 §3.3 的修订）：
//! - 普通删除仍是 grow-only 删除事件；只有用户在回收站里二次确认的「彻底删除」
//!   才会真正移除结构节点与本地正文/投影行；
//! - 这是**不可逆的本地清理**：正文历史、版本、派生表、同步 outbox 一并删除；
//!   `assets` 数据不在这里物理删（交给资产 GC 的 dry-run/后续策略）；
//! - 结构节点必须先由结构写入口删除并提交；本函数只清 SQL，避免投影在提交后
//!   把旧行重新写回来；
//! - 有子节点的笔记拒绝清理（当前删除入口只对叶子笔记开放；避免级联误删）。
//!
//! 外键顺序（SQLite `foreign_keys=ON`）：引用 `notes` 的派生表 → `tree` → `notes`
//! → `loro_updates` → `loro_docs`；其它笔记指向本笔记的 `links.to_note_id` /
//! `bases_dependency_edge.to_note_id` 置 NULL（不级联删别人的正文）。

use rusqlite::types::Value;

use crate::actor::{AffectedGuard, Statement, Vault};
use crate::error::StorageError;

/// 清理一个已从结构树移除的笔记的全部 SQL 投影行。
///
/// `node_id` 是结构树节点 ID；函数自己解析 `note_id` / `body_doc_id`。
/// 调用前**必须**已经执行 `StructureWriter::doc().purge_node(node_id)` 并成功提交。
pub fn purge_note_rows(vault: &Vault, node_id: &str) -> Result<(), StorageError> {
    let rows = vault.query(
        "SELECT n.note_id, n.body_doc_id FROM tree t JOIN notes n ON n.note_id = t.note_id \
         WHERE t.node_id = ?1",
        &[Value::Text(node_id.to_owned())],
    )?;
    let Some(row) = rows.first() else {
        return Err(StorageError::UnknownNode {
            node_id: node_id.to_owned(),
        });
    };
    let note_id = match row.first() {
        Some(Value::Text(value)) => value.clone(),
        other => {
            return Err(StorageError::Corrupt {
                context: format!("purge tree.note_id 读回异常：{other:?}"),
            });
        }
    };
    let body_doc_id = match row.get(1) {
        Some(Value::Text(value)) => value.clone(),
        other => {
            return Err(StorageError::Corrupt {
                context: format!("purge notes.body_doc_id 读回异常：{other:?}"),
            });
        }
    };

    let children = vault.query(
        "SELECT COUNT(*) FROM tree WHERE parent_id = ?1",
        &[Value::Text(node_id.to_owned())],
    )?;
    let child_count = children
        .first()
        .and_then(|row| row.first())
        .and_then(|value| match value {
            Value::Integer(count) => Some(*count),
            _ => None,
        })
        .unwrap_or(0);
    if child_count > 0 {
        return Err(StorageError::Corrupt {
            context: format!("彻底删除被拒绝：node {node_id} 仍有 {child_count} 个子节点"),
        });
    }

    let note_param = vec![Value::Text(note_id.clone())];
    let doc_param = vec![Value::Text(body_doc_id.clone())];
    let statements = vec![
        // 本笔记的出链 + 其它笔记指向本笔记的反向链接。
        Statement::new(
            "DELETE FROM links WHERE from_note_id = ?1",
            note_param.clone(),
        ),
        Statement::new(
            "UPDATE links SET to_note_id = NULL WHERE to_note_id = ?1",
            note_param.clone(),
        ),
        // Bases 依赖边同理。
        Statement::new(
            "DELETE FROM bases_dependency_edge WHERE from_note_id = ?1",
            note_param.clone(),
        ),
        Statement::new(
            "UPDATE bases_dependency_edge SET to_note_id = NULL WHERE to_note_id = ?1",
            note_param.clone(),
        ),
        Statement::new("DELETE FROM chunks WHERE note_id = ?1", note_param.clone()),
        Statement::new(
            "DELETE FROM asset_refs WHERE note_id = ?1",
            note_param.clone(),
        ),
        Statement::new(
            "DELETE FROM versions WHERE note_id = ?1",
            note_param.clone(),
        ),
        Statement::new(
            "DELETE FROM note_tags WHERE note_id = ?1",
            note_param.clone(),
        ),
        Statement::new(
            "DELETE FROM note_tags_derived WHERE note_id = ?1",
            note_param.clone(),
        ),
        Statement::new(
            "DELETE FROM note_frontmatter_prop WHERE note_id = ?1",
            note_param.clone(),
        ),
        Statement::new(
            "DELETE FROM note_frontmatter WHERE note_id = ?1",
            note_param.clone(),
        ),
        Statement::new(
            "DELETE FROM index_outbox WHERE note_id = ?1",
            note_param.clone(),
        ),
        Statement::new(
            "DELETE FROM projection_outbox WHERE doc_id = ?1",
            doc_param.clone(),
        ),
        // sync_outbox 必须先于 loro_updates 删除（外键引用 doc_id, seq）。
        Statement::new(
            "DELETE FROM sync_outbox WHERE doc_id = ?1",
            doc_param.clone(),
        ),
        Statement::new(
            "DELETE FROM tree WHERE node_id = ?1",
            vec![Value::Text(node_id.to_owned())],
        ),
        Statement::new("DELETE FROM notes WHERE note_id = ?1", note_param),
        Statement::new(
            "DELETE FROM loro_updates WHERE doc_id = ?1",
            doc_param.clone(),
        ),
        Statement::new("DELETE FROM loro_docs WHERE doc_id = ?1", doc_param),
    ];
    // `notes` 是第 15 条（0 起）；并发下若已经被删掉，整笔回滚，不留下半清理状态。
    let note_statement = 15usize;
    vault.exec_transaction(&statements, &[AffectedGuard::exactly(note_statement, 1)])?;
    Ok(())
}
