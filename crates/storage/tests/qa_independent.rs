//! QA 独立验证（严过关 / Edward）：不复用工程师测试，独立构造并发迟到覆盖、`.base`
//! 大小写门控、note_tags 物理隔离、v4→v5 迁移与 reconcile 重建场景。
//!
//! 只新增测试代码，不改业务源码；临时目录遵循 `AGENTS.md` §6 用 `CARGO_TARGET_TMPDIR`，
//! 异步收敛点一律用 `materialize_body` / `reconcile` 的返回与库内水位，不用 sleep。

mod support;

use menghunote_storage::{
    file_tags, materialize_body, note_by_id, reconcile, scan_stale_bodies, MaterializeOutcome,
    StorageError, TagSourceView, Value, Vault, SCHEMA_VERSION,
};
use support::{commit_now, fresh_vault, seed_note, vault_path, PEER_A};

/// seq1 的旧正文（链接目标 = 旧目标，inline 标签 = #旧标签）。
const OLD_BODY: &str = "---\nstatus: 旧版\ntags: [旧属性]\n---\n[[旧目标]] #旧标签 😀";
/// seq2 的新正文（链接目标 = 新目标，inline 标签 = #新标签）。
const NEW_BODY: &str = "---\nstatus: 新版\ntags: [新属性]\n---\n[[新目标]] #新标签 😀";

/// 查询第一行第一列为整数。
fn scalar(vault: &Vault, sql: &str) -> i64 {
    let rows = vault.query(sql, &[]).expect("查询应成功");
    match rows.first().and_then(|row| row.first()) {
        Some(Value::Integer(value)) => *value,
        other => panic!("SQL `{sql}` 期望整数，实际 {other:?}"),
    }
}

/// 查询全部行。
fn rows(vault: &Vault, sql: &str) -> Vec<Vec<Value>> {
    vault.query(sql, &[]).expect("查询应成功")
}

/// V2：把 v4 库在磁盘上降级（复用受控夹具思路，但由 QA 独立实现）。
fn downgrade_to_v4(vault: &Vault) {
    vault
        .exec_batch(
            "DROP TRIGGER IF EXISTS links_kind_insert_guard;
             DROP TRIGGER IF EXISTS links_kind_update_guard;
             DROP INDEX IF EXISTS links_kind_backlinks;
             DROP INDEX IF EXISTS links_embed_from;
             DROP INDEX IF EXISTS bases_edge_to;
             DROP INDEX IF EXISTS bases_edge_from;
             DROP INDEX IF EXISTS note_tags_derived_tag;
             DROP INDEX IF EXISTS note_frontmatter_prop_key;
             DROP TABLE IF EXISTS bases_dependency_edge;
             DROP TABLE IF EXISTS note_tags_derived;
             DROP TABLE IF EXISTS note_frontmatter_prop;
             DROP TABLE IF EXISTS note_frontmatter;
             ALTER TABLE notes DROP COLUMN bases_seq;
             PRAGMA user_version = 4;",
        )
        .expect("QA 降级到 v4 应成功");
}

/// V2-1（并发守卫，最容易出错的点）：先物化 seq2 的新结果，再用更小的 target seq=1
/// 让「旧任务迟到」重跑；断言所有派生表、水位与正文都**不被**旧结果覆盖。
#[test]
fn qa_stale_task_with_smaller_seq_never_overwrites_newer_derived_tables() {
    let (_dir, vault) = fresh_vault();
    let doc = seed_note(&vault, "qa-n1", "qa-d1");

    // Arrange：批次 1 → 物化 seq1。
    doc.insert_scalars(0, OLD_BODY).expect("写入旧正文");
    commit_now(&vault, &doc, "qa-batch-1");
    assert!(matches!(
        materialize_body(&vault, "qa-n1", "qa-d1", 1, PEER_A).expect("物化 seq1"),
        MaterializeOutcome::Applied { body_seq: 1, .. }
    ));
    let old_links = rows(
        &vault,
        "SELECT target, kind, body_seq FROM links WHERE from_note_id='qa-n1' ORDER BY start_byte",
    );
    assert_eq!(
        old_links,
        vec![vec![
            Value::Text("旧目标".to_owned()),
            Value::Text("wiki".to_owned()),
            Value::Integer(1),
        ]],
        "前置条件：seq1 派生出旧链接"
    );

    // Arrange：批次 2 → 物化 seq2（新结果）。
    doc.replace_scalars(0, OLD_BODY.chars().count(), NEW_BODY)
        .expect("替换为新正文");
    commit_now(&vault, &doc, "qa-batch-2");
    assert!(matches!(
        materialize_body(&vault, "qa-n1", "qa-d1", 2, PEER_A).expect("物化 seq2"),
        MaterializeOutcome::Applied { body_seq: 2, .. }
    ));
    let new_links = rows(
        &vault,
        "SELECT target, kind, body_seq FROM links WHERE from_note_id='qa-n1' ORDER BY start_byte",
    );
    assert_eq!(
        new_links,
        vec![vec![
            Value::Text("新目标".to_owned()),
            Value::Text("wiki".to_owned()),
            Value::Integer(2),
        ]],
        "前置条件：seq2 派生出新链接"
    );
    let new_edges = rows(
        &vault,
        "SELECT target, edge_kind, bases_seq FROM bases_dependency_edge \
         WHERE from_note_id='qa-n1' ORDER BY start_byte",
    );
    let new_fm = rows(
        &vault,
        "SELECT raw, bases_seq FROM note_frontmatter WHERE note_id='qa-n1'",
    );

    // Act：旧任务（target seq=1）迟到，尝试用 seq1 的旧结果覆盖 seq2。
    let stale = materialize_body(&vault, "qa-n1", "qa-d1", 1, PEER_A).expect("旧任务被守卫拦截");
    assert!(
        matches!(stale, MaterializeOutcome::Stale { body_seq: 2, .. }),
        "旧任务必须返回 Stale 且报出当前水位 2，实际 {stale:?}"
    );

    // Assert：派生表、水位、正文一律不被旧结果覆盖。
    assert_eq!(
        rows(
            &vault,
            "SELECT target, kind, body_seq FROM links WHERE from_note_id='qa-n1' ORDER BY start_byte"
        ),
        new_links,
        "links 不得被旧任务覆盖"
    );
    assert_eq!(
        rows(
            &vault,
            "SELECT target, edge_kind, bases_seq FROM bases_dependency_edge \
             WHERE from_note_id='qa-n1' ORDER BY start_byte"
        ),
        new_edges,
        "bases_dependency_edge 不得被旧任务覆盖"
    );
    assert_eq!(
        rows(
            &vault,
            "SELECT raw, bases_seq FROM note_frontmatter WHERE note_id='qa-n1'"
        ),
        new_fm,
        "frontmatter 缓存不得被旧任务覆盖"
    );
    assert_eq!(
        scalar(&vault, "SELECT body_seq FROM notes WHERE note_id='qa-n1'"),
        2,
        "body_seq 不得回退"
    );
    assert_eq!(
        scalar(&vault, "SELECT bases_seq FROM notes WHERE note_id='qa-n1'"),
        2,
        "bases_seq 不得回退"
    );
    let record = note_by_id(&vault, "qa-n1")
        .expect("读取 raw 记录")
        .expect("n1 存在");
    assert_eq!(record.body_md, NEW_BODY, "body_md 不得被旧任务覆盖");
    assert_eq!(
        record.properties[0].raw_value, "新版",
        "frontmatter 属性缓存不得被旧任务覆盖"
    );
    assert!(
        record.tags.iter().any(|tag| tag.name == "新标签"),
        "新 inline 标签应仍在：{:?}",
        record.tags
    );
    assert!(
        !record.tags.iter().any(|tag| tag.name == "旧标签"),
        "旧标签不得复活：{:?}",
        record.tags
    );
    assert!(
        scan_stale_bodies(&vault).expect("复扫").is_empty(),
        "迟到任务不应制造 stale 漂移"
    );
}

/// V2-2：`.base` 大小写门控。`Books.base` 走 Base 路径（links/tags/edges 零行、frontmatter
/// 有行、index_outbox 保留）；`Books.BASE` 与 `Books.base.md` 走 Note 路径。
#[test]
fn qa_base_gating_is_case_sensitive_and_keeps_fulltext_outbox() {
    let (_dir, vault) = fresh_vault();
    let source = "---\nfilter: '[[link]]'\n---\n正文 [[link]] #tag 😀";

    // Base 路径：Books.base
    let base_doc = seed_note(&vault, "qa-base", "qa-db1");
    vault
        .exec(
            "UPDATE notes SET title='Books.base' WHERE note_id='qa-base'",
            &[],
        )
        .expect("改成 .base 标题");
    vault
        .exec(
            "INSERT INTO index_outbox(note_id,target_body_seq,target_meta_seq,index_version,action) \
             VALUES('qa-base',1,1,1,'upsert')",
            &[],
        )
        .expect("预置全文索引待办");
    base_doc.insert_scalars(0, source).expect("写入 base 正文");
    commit_now(&vault, &base_doc, "qa-batch-base");
    assert!(matches!(
        materialize_body(&vault, "qa-base", "qa-db1", 1, PEER_A).expect("物化 base"),
        MaterializeOutcome::Applied { .. }
    ));
    for (table, column) in [
        ("links", "from_note_id"),
        ("note_tags_derived", "note_id"),
        ("bases_dependency_edge", "from_note_id"),
    ] {
        assert_eq!(
            scalar(
                &vault,
                &format!("SELECT count(*) FROM {table} WHERE {column}='qa-base'")
            ),
            0,
            ".base 的 {table} 必须零行"
        );
    }
    assert_eq!(
        scalar(
            &vault,
            "SELECT count(*) FROM note_frontmatter WHERE note_id='qa-base'"
        ),
        1,
        ".base 的 frontmatter 缓存必须有行"
    );
    assert_eq!(
        scalar(
            &vault,
            "SELECT count(*) FROM index_outbox WHERE note_id='qa-base'"
        ),
        1,
        "裁定 D：全文索引待办原样保留"
    );
    let base_record = note_by_id(&vault, "qa-base")
        .expect("读取 base")
        .expect("存在");
    assert_eq!(base_record.properties.len(), 1);
    assert!(base_record.links.is_empty());
    assert!(base_record.embeds.is_empty());
    assert!(base_record.tags.is_empty());

    // Note 路径：Books.BASE（大写后缀）与 Books.base.md（普通笔记）
    for (note, doc, title) in [
        ("qa-upper", "qa-db2", "Books.BASE"),
        ("qa-md", "qa-db3", "Books.base.md"),
    ] {
        let note_doc = seed_note(&vault, note, doc);
        vault
            .exec(
                "UPDATE notes SET title=?2 WHERE note_id=?1",
                &[Value::Text(note.to_owned()), Value::Text(title.to_owned())],
            )
            .expect("改标题");
        note_doc.insert_scalars(0, source).expect("写入正文");
        commit_now(&vault, &note_doc, "qa-batch-note");
        assert!(matches!(
            materialize_body(&vault, note, doc, 1, PEER_A).expect("物化 note"),
            MaterializeOutcome::Applied { .. }
        ));
        // AC-6：frontmatter 内链接也纳入 file.links，故 `filter: '[[link]]'` 与正文
        // `[[link]]` 各产生一行，共 2 行（QA 初版误写为 1，实测后按契约修正测试断言）。
        assert_eq!(
            scalar(
                &vault,
                &format!("SELECT count(*) FROM links WHERE from_note_id='{note}'")
            ),
            2,
            "{title} 应走 Note 路径并物化 wiki 链接（含 frontmatter 内链接）"
        );
        assert_eq!(
            scalar(
                &vault,
                &format!("SELECT count(*) FROM note_tags_derived WHERE note_id='{note}'")
            ),
            1,
            "{title} 应走 Note 路径并物化 inline 标签"
        );
    }
}

/// V2-3：note_tags 物理隔离。显式 CRDT 标签在 projector 写入后、B 事务重算两次都仍在，
/// 且与派生表 separated。
#[test]
fn qa_note_tags_survive_repeated_b_recomputation() {
    let (_dir, vault) = fresh_vault();
    let doc = seed_note(&vault, "qa-nt", "qa-nd");
    vault
        .exec(
            "INSERT INTO tags(tag_id,name,normalized_name) VALUES('qa-t','权威','权威')",
            &[],
        )
        .expect("标签字典");
    vault
        .exec(
            "INSERT INTO note_tags(note_id,tag_id) VALUES('qa-nt','qa-t')",
            &[],
        )
        .expect("显式 CRDT 标签");
    doc.insert_scalars(0, "正文 #派生 😀").expect("写入正文");
    commit_now(&vault, &doc, "qa-batch-tags");
    materialize_body(&vault, "qa-nt", "qa-nd", 1, PEER_A).expect("第一次物化");

    // 制造派生表落后后重算，验证显式标签不被 B 事务碰。
    vault
        .exec("UPDATE notes SET bases_seq=0 WHERE note_id='qa-nt'", &[])
        .expect("回退派生水位");
    materialize_body(&vault, "qa-nt", "qa-nd", 1, PEER_A).expect("第二次物化");

    assert_eq!(
        rows(&vault, "SELECT note_id, tag_id FROM note_tags"),
        vec![vec![
            Value::Text("qa-nt".to_owned()),
            Value::Text("qa-t".to_owned()),
        ]],
        "B 事务任何 SQL 都不得写 note_tags"
    );
    assert_eq!(
        scalar(
            &vault,
            "SELECT count(*) FROM note_tags_derived WHERE note_id='qa-nt'"
        ),
        1,
        "派生标签在隔离表里"
    );
    let tags = file_tags(&vault, "qa-nt").expect("合并标签");
    assert!(
        tags.iter().any(|tag| tag.source == TagSourceView::Crdt),
        "CRDT 来源仍可见：{tags:?}"
    );
    assert!(
        tags.iter().any(|tag| tag.source == TagSourceView::Inline),
        "inline 来源仍可见：{tags:?}"
    );
}

/// V3：独立验证 v4→v5 迁移 + reconcile 重建 + 幂等 + v6 拒写。
#[test]
fn qa_v4_migration_preserves_old_rows_and_reconcile_rebuilds_derived_tables() {
    let (dir, vault) = fresh_vault();
    assert_eq!(SCHEMA_VERSION, 5);

    // 在 v5 库上先造一篇"旧库时代已物化"的笔记与 links 行。
    let doc = seed_note(&vault, "qa-mig", "qa-md1");
    vault
        .exec(
            "INSERT INTO tree(node_id,parent_id,note_id,title,sibling_rank,deleted,meta_seq) \
             VALUES('qa-node',NULL,'qa-mig','目标',0,0,0)",
            &[],
        )
        .expect("结构树：供链接解析");
    doc.insert_scalars(0, "[[]] 无关\n[[目标]] #旧标签")
        .expect("写入正文");
    commit_now(&vault, &doc, "qa-batch-mig");
    materialize_body(&vault, "qa-mig", "qa-md1", 1, PEER_A).expect("先物化一次");
    let old_links_before = rows(
        &vault,
        "SELECT from_note_id,start_byte,end_byte,to_note_id,target,kind,body_seq \
         FROM links WHERE from_note_id='qa-mig'",
    );
    assert!(!old_links_before.is_empty(), "前置：旧 links 行存在");
    let old_body_before = rows(
        &vault,
        "SELECT body_md, body_seq FROM notes WHERE note_id='qa-mig'",
    );
    drop(vault);

    // 降级到纯 v4，再重新打开走真实迁移。
    {
        let vault = Vault::open(vault_path(&dir)).expect("重开以降级");
        downgrade_to_v4(&vault);
        assert_eq!(scalar(&vault, "PRAGMA user_version"), 4);
    }
    let vault = Vault::open(vault_path(&dir)).expect("v4 库应能升到 v5");
    assert_eq!(vault.user_version().expect("版本"), 5);

    // 断言：旧行内容不变，bases_seq=0，新表空。
    assert_eq!(
        rows(
            &vault,
            "SELECT from_note_id,start_byte,end_byte,to_note_id,target,kind,body_seq \
             FROM links WHERE from_note_id='qa-mig'"
        ),
        old_links_before,
        "迁移不得改写旧 links 行"
    );
    assert_eq!(
        rows(
            &vault,
            "SELECT body_md, body_seq FROM notes WHERE note_id='qa-mig'"
        ),
        old_body_before,
        "迁移不得改写旧正文与水位"
    );
    assert_eq!(
        scalar(&vault, "SELECT bases_seq FROM notes WHERE note_id='qa-mig'"),
        0,
        "旧库升级后 bases_seq 必须为 0，触发重建"
    );
    for table in [
        "note_frontmatter",
        "note_frontmatter_prop",
        "note_tags_derived",
        "bases_dependency_edge",
    ] {
        assert_eq!(
            scalar(&vault, &format!("SELECT count(*) FROM {table}")),
            0,
            "迁移只做 DDL，不回填 {table}"
        );
    }

    // 再由启动扫描发现 stale，reconcile 重建派生表并推进 bases_seq。
    let stale = scan_stale_bodies(&vault).expect("启动扫描");
    assert_eq!(stale.len(), 1, "bases_seq=0 的旧行必须进入 stale 集合");
    assert_eq!(stale[0].note_id, "qa-mig");
    let outcomes = reconcile(&vault, PEER_A).expect("reconcile");
    assert_eq!(outcomes.len(), 1);
    assert!(matches!(
        outcomes[0],
        MaterializeOutcome::Applied { body_seq: 1, .. }
    ));
    assert_eq!(
        scalar(&vault, "SELECT bases_seq FROM notes WHERE note_id='qa-mig'"),
        1,
        "reconcile 后 bases_seq 推进到 head"
    );
    assert_eq!(
        scalar(
            &vault,
            "SELECT count(*) FROM note_frontmatter WHERE note_id='qa-mig'"
        ),
        1
    );
    assert_eq!(
        scalar(
            &vault,
            "SELECT count(*) FROM note_tags_derived WHERE note_id='qa-mig'"
        ),
        1
    );
    let edge_kinds = rows(
        &vault,
        "SELECT edge_kind FROM bases_dependency_edge WHERE from_note_id='qa-mig'",
    );
    assert_eq!(
        edge_kinds,
        vec![vec![Value::Text("link".to_owned())]],
        "reconcile 重建依赖边"
    );
    assert!(
        scan_stale_bodies(&vault).expect("复扫").is_empty(),
        "重建后应收敛"
    );

    // 幂等：重复打开不再建表/不改版本。
    drop(vault);
    for round in 1..=2 {
        let vault = Vault::open(vault_path(&dir)).expect("幂等重开");
        assert_eq!(vault.user_version().expect("版本"), 5);
        assert_eq!(
            scalar(&vault, "SELECT count(*) FROM note_frontmatter"),
            1,
            "第 {round} 次重开不得重复回填"
        );
    }

    // v6 库拒写。
    let (dir6, vault6) = fresh_vault();
    vault6
        .exec_batch("PRAGMA user_version = 6")
        .expect("模拟 v6");
    drop(vault6);
    assert!(matches!(
        Vault::open(vault_path(&dir6)),
        Err(StorageError::UnsupportedSchemaVersion {
            found: 6,
            supported: 5
        })
    ));
}

/// V2-4：backlinks 预算与失效接口只有签名 + PENDING 标记，没有编造阈值。
#[test]
fn qa_backlinks_budget_and_invalidator_are_signature_only() {
    use menghunote_storage::DependencyInvalidator;
    use menghunote_storage::{
        BacklinksBudget, InvalidatedRow, StorageError, BACKLINKS_BUDGET_PENDING,
    };

    assert_eq!(BACKLINKS_BUDGET_PENDING, "PENDING_§6-12");
    let budget = BacklinksBudget::default();
    assert_eq!(budget.max_rows, 0, "0 = 未拍板，不是无限制");
    assert!(budget.notice.is_empty(), "文案未拍板，不编造");

    struct Probe;
    impl DependencyInvalidator for Probe {
        fn invalidate(&self, _changed: &[String]) -> Result<Vec<InvalidatedRow>, StorageError> {
            Ok(Vec::new())
        }
        fn detect_cycles(&self) -> Result<Vec<Vec<String>>, StorageError> {
            Ok(Vec::new())
        }
    }
    assert!(Probe.invalidate(&[]).expect("签名").is_empty());
    assert!(Probe.detect_cycles().expect("签名").is_empty());
}
