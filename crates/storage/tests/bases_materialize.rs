//! B 事务派生表物化回归（ADR 0027 M1）：frontmatter/tags/links/embeds/edges 与
//! `.base` 门控、bases_seq 独立守卫、note_tags 物理隔离。
//!
//! 异步收敛点一律用 `materialize_body` 的返回与库内水位（`body_seq`/`bases_seq`），
//! 不用 sleep、不用事件队列空判据（AGENTS §4 历史教训）。

mod support;

use menghunote_storage::{materialize_body, scan_stale_bodies, MaterializeOutcome, Value, Vault};
use support::{commit_now, fresh_vault, seed_note, PEER_A};

/// 写入一版正文并物化到 seq 1。
fn seed_and_materialize(vault: &Vault, note_id: &str, doc_id: &str, source: &str) {
    let doc = seed_note(vault, note_id, doc_id);
    doc.insert_scalars(0, source).expect("插入正文");
    commit_now(vault, &doc, "batch-1");
    let outcome = materialize_body(vault, note_id, doc_id, 1, PEER_A).expect("B 物化");
    assert!(
        matches!(outcome, MaterializeOutcome::Applied { body_seq: 1, .. }),
        "物化应当 Applied：{outcome:?}"
    );
}

fn scalar_i64(vault: &Vault, sql: &str) -> i64 {
    let rows = vault.query(sql, &[]).expect("查询应成功");
    match rows.first().and_then(|row| row.first()) {
        Some(Value::Integer(value)) => *value,
        other => panic!("SQL `{sql}` 期望整数，实际 {other:?}"),
    }
}

/// 查表全部行。
fn rows(vault: &Vault, sql: &str) -> Vec<Vec<Value>> {
    vault.query(sql, &[]).expect("查询应成功")
}

const SOURCE: &str = "---\nstatus: 进行中\ntags: [项目, 工作]\n---\n开头 [[目标A]] 与 ![[目标B]]，还有 #标签/子项 😀";

#[test]
fn wiki_and_embed_share_links_table_with_distinct_kinds() {
    let (_dir, vault) = fresh_vault();
    seed_and_materialize(&vault, "n1", "d1", SOURCE);

    let found = rows(
        &vault,
        "SELECT start_byte, end_byte, target, kind, body_seq FROM links \
         WHERE from_note_id = 'n1' ORDER BY start_byte",
    );
    assert_eq!(found.len(), 2, "wiki 与 embed 都应写入 links：{found:?}");

    let wiki_at = SOURCE.find("[[目标A]]").expect("wiki 原文") as i64;
    let embed_at = SOURCE.find("![[目标B]]").expect("embed 原文") as i64;
    assert_eq!(found[0][0], Value::Integer(wiki_at));
    assert_eq!(found[0][2], Value::Text("目标A".to_owned()));
    assert_eq!(found[0][3], Value::Text("wiki".to_owned()));
    assert_eq!(found[1][0], Value::Integer(embed_at), "embed span 含前导 !");
    assert_eq!(
        found[1][1],
        Value::Integer(embed_at + "![[目标B]]".len() as i64)
    );
    assert_eq!(found[1][2], Value::Text("目标B".to_owned()));
    assert_eq!(found[1][3], Value::Text("embed".to_owned()));
    assert_eq!(found[0][4], Value::Integer(1));
}

#[test]
fn frontmatter_raw_and_spans_are_exact_for_chinese_and_emoji() {
    let (_dir, vault) = fresh_vault();
    seed_and_materialize(&vault, "n1", "d1", SOURCE);

    let found = rows(
        &vault,
        "SELECT raw, span_start, span_end, body_start, bases_seq FROM note_frontmatter \
         WHERE note_id = 'n1'",
    );
    assert_eq!(found.len(), 1);
    let raw = match &found[0][0] {
        Value::Text(value) => value.as_str(),
        other => panic!("raw 应为文本：{other:?}"),
    };
    let start = match found[0][1] {
        Value::Integer(value) => value as usize,
        _ => panic!("span_start 应为整数"),
    };
    let end = match found[0][2] {
        Value::Integer(value) => value as usize,
        _ => panic!("span_end 应为整数"),
    };
    let body_start = match found[0][3] {
        Value::Integer(value) => value as usize,
        _ => panic!("body_start 应为整数"),
    };
    assert_eq!(raw, &SOURCE[start..end], "raw 必须逐字节切回原文");
    assert_eq!(&SOURCE[..body_start], raw, "frontmatter 区间到 body_start");
    assert_eq!(SOURCE.find("开头").expect("正文"), body_start);
    assert_eq!(found[0][4], Value::Integer(1), "bases_seq 应随物化进位");

    let props = rows(
        &vault,
        "SELECT prop_key, raw_value, value_start, value_end FROM note_frontmatter_prop \
         WHERE note_id = 'n1' ORDER BY ordinal",
    );
    assert_eq!(props.len(), 2);
    assert_eq!(props[0][0], Value::Text("status".to_owned()));
    assert_eq!(props[0][1], Value::Text("进行中".to_owned()));
    let value_start = match props[0][2] {
        Value::Integer(value) => value as usize,
        _ => panic!("value_start 应为整数"),
    };
    let value_end = match props[0][3] {
        Value::Integer(value) => value as usize,
        _ => panic!("value_end 应为整数"),
    };
    assert_eq!(&SOURCE[value_start..value_end], "进行中");
}

#[test]
fn derived_tags_merge_frontmatter_and_inline_with_nested_names() {
    let (_dir, vault) = fresh_vault();
    seed_and_materialize(&vault, "n1", "d1", SOURCE);

    let found = rows(
        &vault,
        "SELECT tag, source, start_byte, end_byte FROM note_tags_derived \
         WHERE note_id = 'n1' ORDER BY start_byte",
    );
    let tags: Vec<&str> = found
        .iter()
        .map(|row| match &row[0] {
            Value::Text(value) => value.as_str(),
            other => panic!("tag 应为文本：{other:?}"),
        })
        .collect();
    assert!(tags.contains(&"项目"), "frontmatter 标签：{tags:?}");
    assert!(tags.contains(&"工作"), "frontmatter 标签：{tags:?}");
    assert!(
        tags.contains(&"标签/子项"),
        "嵌套 inline 标签保留 /：{tags:?}"
    );

    let inline = found
        .iter()
        .find(|row| row[1] == Value::Text("inline".to_owned()))
        .expect("应有 inline 来源");
    let start = match inline[2] {
        Value::Integer(value) => value as usize,
        _ => panic!("start_byte 应为整数"),
    };
    let end = match inline[3] {
        Value::Integer(value) => value as usize,
        _ => panic!("end_byte 应为整数"),
    };
    assert_eq!(
        &SOURCE[start..end],
        "#标签/子项",
        "inline span 含 # 且逐字节精确"
    );
}

#[test]
fn dependency_edges_persist_both_kinds() {
    let (_dir, vault) = fresh_vault();
    seed_and_materialize(&vault, "n1", "d1", SOURCE);

    let found = rows(
        &vault,
        "SELECT edge_kind, target, start_byte, bases_seq FROM bases_dependency_edge \
         WHERE from_note_id = 'n1' ORDER BY start_byte",
    );
    assert_eq!(found.len(), 2);
    assert_eq!(found[0][0], Value::Text("link".to_owned()));
    assert_eq!(found[1][0], Value::Text("embed".to_owned()));
    assert_eq!(found[1][1], Value::Text("目标B".to_owned()));
    assert_eq!(found[0][3], Value::Integer(1));
}

#[test]
fn base_document_skips_links_tags_edges_but_caches_frontmatter() {
    let (_dir, vault) = fresh_vault();
    let doc = seed_note(&vault, "n1", "d1");
    vault
        .exec(
            "UPDATE notes SET title = 'Books.base' WHERE note_id = 'n1'",
            &[],
        )
        .expect("改成 .base 标题");
    // index_outbox 属于全文索引链路（不是 B 事务写）；预置一行验证 B 物化对它零改动。
    vault
        .exec(
            "INSERT INTO index_outbox(note_id, target_body_seq, target_meta_seq, index_version, action) \
             VALUES('n1', 1, 1, 1, 'upsert')",
            &[],
        )
        .expect("预置索引待办");
    doc.insert_scalars(0, SOURCE).expect("插入正文");
    commit_now(&vault, &doc, "batch-1");
    materialize_body(&vault, "n1", "d1", 1, PEER_A).expect("物化");

    assert_eq!(
        scalar_i64(&vault, "SELECT count(*) FROM links WHERE from_note_id='n1'"),
        0
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM note_tags_derived WHERE note_id='n1'"
        ),
        0
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM bases_dependency_edge WHERE from_note_id='n1'"
        ),
        0
    );
    // frontmatter 与水位照常写；.base 正文仍进 index_outbox（本测试确认未被门控清掉）。
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM note_frontmatter WHERE note_id='n1'"
        ),
        1
    );
    assert_eq!(
        scalar_i64(&vault, "SELECT bases_seq FROM notes WHERE note_id='n1'"),
        1
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM index_outbox WHERE note_id='n1'"
        ),
        1,
        "裁定 D：B 事务不碰 index_outbox，已有的全文索引待办原样保留"
    );
}

#[test]
fn lagging_bases_seq_rebuilds_derived_tables_without_body_rewrite() {
    let (_dir, vault) = fresh_vault();
    seed_and_materialize(&vault, "n1", "d1", SOURCE);

    // 模拟旧库/半途状态：正文已追平 seq1，bases_seq 却退回 0，派生表被清空。
    vault
        .exec_batch(
            "UPDATE notes SET bases_seq = 0 WHERE note_id = 'n1'; \
             DELETE FROM links WHERE from_note_id = 'n1'; \
             DELETE FROM note_frontmatter WHERE note_id = 'n1'; \
             DELETE FROM note_tags_derived WHERE note_id = 'n1'; \
             DELETE FROM bases_dependency_edge WHERE from_note_id = 'n1';",
        )
        .expect("制造 bases_seq 落后状态");

    let outcome = materialize_body(&vault, "n1", "d1", 1, PEER_A).expect("守卫驱动的重建");
    assert!(
        matches!(outcome, MaterializeOutcome::Applied { body_seq: 1, .. }),
        "body CAS 命中 0 行但 bases_seq 守卫命中，仍应 Applied：{outcome:?}"
    );
    assert_eq!(
        scalar_i64(&vault, "SELECT bases_seq FROM notes WHERE note_id='n1'"),
        1,
        "守卫应把 bases_seq 推到目标水位"
    );
    assert_eq!(
        scalar_i64(&vault, "SELECT body_seq FROM notes WHERE note_id='n1'"),
        1,
        "正文水位不应变化"
    );
    assert_eq!(
        scalar_i64(&vault, "SELECT count(*) FROM links WHERE from_note_id='n1'"),
        2,
        "派生链接应被重建"
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM note_frontmatter WHERE note_id='n1'"
        ),
        1,
        "frontmatter 缓存应被重建"
    );
    assert!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM note_tags_derived WHERE note_id='n1'"
        ) > 0,
        "派生标签应被重建"
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM bases_dependency_edge WHERE from_note_id='n1'"
        ),
        2,
        "依赖边应被重建"
    );
}

#[test]
fn stale_scan_includes_lagging_bases_seq() {
    let (_dir, vault) = fresh_vault();
    seed_and_materialize(&vault, "n1", "d1", SOURCE);
    assert!(scan_stale_bodies(&vault).expect("扫描").is_empty());

    vault
        .exec("UPDATE notes SET bases_seq = 0 WHERE note_id = 'n1'", &[])
        .expect("把 bases_seq 退回 0");
    let stale = scan_stale_bodies(&vault).expect("扫描");
    assert_eq!(stale.len(), 1, "bases_seq 落后必须进入启动重建队列");
    assert_eq!(stale[0].note_id, "n1");

    // 走明确的收敛点重建，禁止 sleep。
    let outcome = materialize_body(&vault, "n1", "d1", 1, PEER_A).expect("重建");
    assert!(matches!(outcome, MaterializeOutcome::Applied { .. }));
    assert_eq!(
        scalar_i64(&vault, "SELECT bases_seq FROM notes WHERE note_id='n1'"),
        1
    );
    assert!(scan_stale_bodies(&vault).expect("复扫").is_empty());
}

#[test]
fn note_tags_crdt_table_is_never_touched_by_b_transaction() {
    let (_dir, vault) = fresh_vault();
    let doc = seed_note(&vault, "n1", "d1");
    vault
        .exec(
            "INSERT INTO tags(tag_id, name, normalized_name) VALUES('t1','权威标签','权威标签')",
            &[],
        )
        .expect("插入标签字典");
    vault
        .exec(
            "INSERT INTO note_tags(note_id, tag_id) VALUES('n1','t1')",
            &[],
        )
        .expect("插入 CRDT 权威成员关系");

    doc.insert_scalars(0, SOURCE).expect("插入正文");
    commit_now(&vault, &doc, "batch-1");
    materialize_body(&vault, "n1", "d1", 1, PEER_A).expect("B 物化");
    let rows = rows(&vault, "SELECT note_id, tag_id FROM note_tags");
    assert_eq!(rows.len(), 1, "B 事务不得删改 note_tags");
    assert_eq!(rows[0][0], Value::Text("n1".to_owned()));
    assert_eq!(rows[0][1], Value::Text("t1".to_owned()));
    // 派生标签在另一张表，来源独立。
    assert!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM note_tags_derived WHERE note_id='n1'"
        ) > 0
    );
}
