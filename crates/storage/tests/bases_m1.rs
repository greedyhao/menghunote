//! Bases M1 数据层集成收口：PM PRD AC-1..AC-11 端到端回归。
//!
//! 与分任务单测（schema_v5 / bases_materialize / bases_read）互补：这里从"建库 →
//! 迁移 → 结构树 → A 事务 → B 物化 → file.* 读接口"走完整链路，钉住 ADR 0027
//! §6.1 的四项用户裁定与 U-02/U-05 冻结边界。所有异步收敛点用 `materialize_body`
//! 返回与库内水位，禁止 sleep / 队列空判据（AGENTS §4）。
//!
//! # AC 编号对照（QA 修正）
//!
//! 初版函数名按工程师写作顺序 `ac01..ac11` 顺序编号，与 PM PRD 的 AC 定义**错位**。
//! 现已按 PM PRD 定义重命名为 `pm_acNN_...`；下方逐条注释同步修正。映射如下：
//!
//! | 本文件测试（重命名后） | PM PRD AC | 说明 |
//! |---|---|---|
//! | pm_ac11_schema_v5_is_stable_and_rejects_newer_db | AC-11（部分） | 迁移/拒写；完整重建见 QA `qa_independent.rs` |
//! | pm_ac01_frontmatter_raw_and_spans_are_byte_exact | AC-1 | frontmatter 原文 + span |
//! | pm_ac07_all_five_file_fields_are_queryable | AC-7 | 五字段全进 |
//! | pm_ac05_tags_merge_and_slash_boundary | AC-5 | tags 合并去重 + 边界 |
//! | pm_ac06_wiki_embed_forward_reverse_and_edges | AC-6 | wiki/embed 正反查 |
//! | pm_ac04_base_gating_keeps_frontmatter_and_index | AC-4 | `.base` 门控 + 全文索引 |
//! | pm_ac03_bases_seq_guard_rebuilds_derived_tables | AC-3 | body_seq 链路 + 漂移检出 |
//! | stale_scan_tracks_bases_seq | AC-3（支撑） | 启动扫描纳入 bases_seq |
//! | pm_ac05_crdt_tags_and_index_are_untouched | AC-5（支撑） | note_tags / index_outbox 不碰 |
//! | pm_ac08_and_ac10_unverified_items_stay_frozen | AC-8 + AC-10 | U-02 / U-03 错误态（U-05 见冻结清单） |
//! | pm_ac09_dual_connection_and_pending_interfaces | AC-9 | 失效接口存在 + 无重算 |
//!
//! 注：PM AC-2（区间唯一定位 + 无类型化列）与 AC-8（Object/File raw 形状）的
//! 独立覆盖见 `qa_independent.rs` / `qa_frontmatter_span.rs` 与 `bases_read.rs`。

mod support;

use std::path::Path;

use menghunote_storage::{
    edges_from, edges_to, file_backlinks, file_embeds, file_has_tag, file_links, file_properties,
    file_tags, materialize_body, note_by_id, note_by_path, resolve_link_target, scan_stale_bodies,
    BacklinksBudget, DependencyInvalidator, InvalidatedRow, LinkKindView, MaterializeOutcome,
    StorageError, TagSourceView, UnverifiedTag, Value, Vault, BACKLINKS_BUDGET_PENDING,
    SCHEMA_VERSION,
};
use support::{commit_now, fresh_vault, seed_note, vault_path, PEER_A};

const SOURCE: &str =
    "---\nstatus: 进行中\ntags: [项目]\n---\n[[目标]] 与 ![[目标]]，中文😀 #a/b #ab";

/// 建两篇带结构树的笔记并物化到 seq1。
fn seed_pair(vault: &Vault) {
    let source_doc = seed_note(vault, "n1", "d1");
    let target_doc = seed_note(vault, "n2", "d2");
    for (node, note, title, rank) in [("node1", "n1", "源笔记", 0), ("node2", "n2", "目标", 1)]
    {
        vault
            .exec(
                "INSERT INTO tree(node_id, parent_id, note_id, title, sibling_rank, deleted, meta_seq) \
                 VALUES(?1, NULL, ?2, ?3, ?4, 0, 0)",
                &[
                    Value::Text(node.to_owned()),
                    Value::Text(note.to_owned()),
                    Value::Text(title.to_owned()),
                    Value::Integer(rank),
                ],
            )
            .expect("结构树节点");
    }
    source_doc.insert_scalars(0, SOURCE).expect("源正文");
    commit_now(vault, &source_doc, "batch-1");
    target_doc.insert_scalars(0, "目标正文").expect("目标正文");
    commit_now(vault, &target_doc, "batch-1");
    for (note, doc) in [("n1", "d1"), ("n2", "d2")] {
        assert!(matches!(
            materialize_body(vault, note, doc, 1, PEER_A).expect("B 物化"),
            MaterializeOutcome::Applied { .. }
        ));
    }
}

fn scalar_i64(vault: &Vault, sql: &str) -> i64 {
    let rows = vault.query(sql, &[]).expect("查询应成功");
    match rows.first().and_then(|row| row.first()) {
        Some(Value::Integer(value)) => *value,
        other => panic!("SQL `{sql}` 期望整数，实际 {other:?}"),
    }
}

/// 测试桩：只证明 trait 签名可消费；**不是**库的失效实现（M2 才做传播/环检测）。
struct ProbeInvalidator;

impl DependencyInvalidator for ProbeInvalidator {
    fn invalidate(&self, _changed: &[String]) -> Result<Vec<InvalidatedRow>, StorageError> {
        Ok(Vec::new())
    }

    fn detect_cycles(&self) -> Result<Vec<Vec<String>>, StorageError> {
        Ok(Vec::new())
    }
}

/// PM AC-11（部分）：schema v5 是最新稳定版本，v6 库拒写。
#[test]
fn pm_ac11_schema_v5_is_stable_and_rejects_newer_db() {
    let (dir, vault) = fresh_vault();
    assert_eq!(SCHEMA_VERSION, 5);
    assert_eq!(vault.user_version().expect("版本"), 5);
    for table in [
        "note_frontmatter",
        "note_frontmatter_prop",
        "note_tags_derived",
        "bases_dependency_edge",
    ] {
        assert_eq!(
            scalar_i64(
                &vault,
                &format!(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='{table}'"
                )
            ),
            1,
            "缺少 v5 表 {table}"
        );
    }
    vault
        .exec_batch("PRAGMA user_version = 6")
        .expect("模拟 v6");
    drop(vault);
    let error = Vault::open(vault_path(&dir)).expect_err("v6 必须拒写");
    assert!(matches!(
        error,
        StorageError::UnsupportedSchemaVersion {
            found: 6,
            supported: 5
        }
    ));
}

/// PM AC-1：frontmatter 原文 + 字节 span 精确（中文/emoji）。
#[test]
fn pm_ac01_frontmatter_raw_and_spans_are_byte_exact() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    let record = note_by_id(&vault, "n1").expect("读").expect("n1");
    assert_eq!(
        record.frontmatter_span.slice(&record.body_md),
        Some("---\nstatus: 进行中\ntags: [项目]\n---\n")
    );
    assert_eq!(
        record.properties[0].value_range.slice(&record.body_md),
        Some("进行中")
    );
    assert_eq!(
        record.frontmatter_raw.as_bytes(),
        &record.body_md.as_bytes()[..record.body_start as usize]
    );
}

/// PM AC-7：`file.properties/tags/links/embeds/backlinks` 五字段全进 v1。
#[test]
fn pm_ac07_all_five_file_fields_are_queryable() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    assert_eq!(file_properties(&vault, "n1").expect("properties").len(), 2);
    assert!(!file_tags(&vault, "n1").expect("tags").is_empty());
    assert_eq!(file_links(&vault, "n1").expect("links").len(), 1);
    assert_eq!(file_embeds(&vault, "n1").expect("embeds").len(), 1);
    assert_eq!(
        file_backlinks(&vault, "n2", &BacklinksBudget::default())
            .expect("backlinks")
            .len(),
        2
    );
}

/// PM AC-5：tags 合并去重，`hasTag("a")` 命中 `#a/b` 但不命中 `#ab` 的前缀误判。
#[test]
fn pm_ac05_tags_merge_and_slash_boundary() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    let tags = file_tags(&vault, "n1").expect("tags");
    assert!(tags
        .iter()
        .any(|tag| tag.source == TagSourceView::Frontmatter));
    assert!(tags.iter().any(|tag| tag.source == TagSourceView::Inline));
    let names: Vec<&str> = tags.iter().map(|tag| tag.name.as_str()).collect();
    let unique: std::collections::HashSet<&str> = names.iter().copied().collect();
    assert_eq!(names.len(), unique.len(), "合并后按归一化名去重");

    assert!(file_has_tag(&vault, "n1", "a").expect("a 命中 a/b"));
    assert!(file_has_tag(&vault, "n1", "ab").expect("ab 精确命中"));
    assert!(!file_has_tag(&vault, "n1", "b").expect("b 不命中 a/b"));
}

/// PM AC-6：wiki/embed 共用 links 表且能正查、反查、出/入依赖边。
#[test]
fn pm_ac06_wiki_embed_forward_reverse_and_edges() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    let links = file_links(&vault, "n1").expect("links");
    let embeds = file_embeds(&vault, "n1").expect("embeds");
    assert_eq!(links[0].kind, LinkKindView::Wiki);
    assert_eq!(embeds[0].kind, LinkKindView::Embed);
    assert_eq!(links[0].to_note_id.as_deref(), Some("n2"));
    assert_eq!(
        resolve_link_target(&vault, "目标").expect("解析"),
        Some("n2".to_owned())
    );
    assert_eq!(edges_from(&vault, "n1").expect("出边").len(), 2);
    assert_eq!(edges_to(&vault, "n2").expect("入边").len(), 2);
}

/// PM AC-4：`.base` 不写 links/tags/edges，但 frontmatter 与全文索引零改动。
#[test]
fn pm_ac04_base_gating_keeps_frontmatter_and_index() {
    let (_dir, vault) = fresh_vault();
    let doc = seed_note(&vault, "b1", "db1");
    vault
        .exec(
            "UPDATE notes SET title = 'Books.base' WHERE note_id = 'b1'",
            &[],
        )
        .expect("改标题");
    vault
        .exec(
            "INSERT INTO index_outbox(note_id, target_body_seq, target_meta_seq, index_version, action) \
             VALUES('b1', 1, 1, 1, 'upsert')",
            &[],
        )
        .expect("预置索引待办");
    doc.insert_scalars(0, SOURCE).expect("正文");
    commit_now(&vault, &doc, "batch-1");
    materialize_body(&vault, "b1", "db1", 1, PEER_A).expect("物化");

    assert_eq!(
        scalar_i64(&vault, "SELECT count(*) FROM links WHERE from_note_id='b1'"),
        0
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM note_tags_derived WHERE note_id='b1'"
        ),
        0
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM bases_dependency_edge WHERE from_note_id='b1'"
        ),
        0
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM note_frontmatter WHERE note_id='b1'"
        ),
        1
    );
    assert_eq!(
        scalar_i64(&vault, "SELECT bases_seq FROM notes WHERE note_id='b1'"),
        1
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM index_outbox WHERE note_id='b1'"
        ),
        1
    );
}

/// PM AC-3：bases_seq 守卫让"正文已追平、派生表落后"的库靠 B 事务重建。
#[test]
fn pm_ac03_bases_seq_guard_rebuilds_derived_tables() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    vault
        .exec_batch(
            "UPDATE notes SET bases_seq = 0 WHERE note_id = 'n1'; \
             DELETE FROM links WHERE from_note_id = 'n1'; \
             DELETE FROM note_frontmatter WHERE note_id = 'n1';",
        )
        .expect("制造落后状态");
    let outcome = materialize_body(&vault, "n1", "d1", 1, PEER_A).expect("重建");
    assert!(matches!(
        outcome,
        MaterializeOutcome::Applied { body_seq: 1, .. }
    ));
    assert_eq!(
        scalar_i64(&vault, "SELECT bases_seq FROM notes WHERE note_id='n1'"),
        1
    );
    assert_eq!(
        scalar_i64(&vault, "SELECT count(*) FROM links WHERE from_note_id='n1'"),
        2
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM note_frontmatter WHERE note_id='n1'"
        ),
        1
    );
}

/// 支撑 PM AC-3：启动扫描把 bases_seq 落后纳入 stale 集合，重建后收敛。
#[test]
fn stale_scan_tracks_bases_seq() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    assert!(scan_stale_bodies(&vault).expect("扫描").is_empty());
    vault
        .exec("UPDATE notes SET bases_seq = 0 WHERE note_id='n1'", &[])
        .expect("退回水位");
    let stale = scan_stale_bodies(&vault).expect("扫描");
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].note_id, "n1");
    materialize_body(&vault, "n1", "d1", 1, PEER_A).expect("收敛");
    assert!(scan_stale_bodies(&vault).expect("复扫").is_empty());
}

/// 支撑 PM AC-5：B 事务不写 CRDT 权威的 note_tags，也不碰 index_outbox。
#[test]
fn pm_ac05_crdt_tags_and_index_are_untouched() {
    let (_dir, vault) = fresh_vault();
    let doc = seed_note(&vault, "n1", "d1");
    vault
        .exec(
            "INSERT INTO tags(tag_id, name, normalized_name) VALUES('t1','权威标签','权威标签')",
            &[],
        )
        .expect("标签字典");
    vault
        .exec(
            "INSERT INTO note_tags(note_id, tag_id) VALUES('n1','t1')",
            &[],
        )
        .expect("CRDT 成员");
    vault
        .exec(
            "INSERT INTO index_outbox(note_id, target_body_seq, target_meta_seq, index_version, action) \
             VALUES('n1', 1, 1, 1, 'upsert')",
            &[],
        )
        .expect("索引待办");
    doc.insert_scalars(0, SOURCE).expect("正文");
    commit_now(&vault, &doc, "batch-1");
    materialize_body(&vault, "n1", "d1", 1, PEER_A).expect("物化");

    assert_eq!(
        scalar_i64(&vault, "SELECT count(*) FROM note_tags WHERE note_id='n1'"),
        1
    );
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM index_outbox WHERE note_id='n1'"
        ),
        1
    );
    let tags = file_tags(&vault, "n1").expect("合并标签");
    assert!(tags.iter().any(|tag| tag.source == TagSourceView::Crdt));
}

/// PM AC-8 + AC-10：U-02/U-03 保持冻结错误态，不暴露 file.basename 或渲染值比较。
#[test]
fn pm_ac08_and_ac10_unverified_items_stay_frozen() {
    assert_eq!(UnverifiedTag::file_basename().code, "U-02");
    assert_eq!(UnverifiedTag::render_comparison("Html").code, "U-03");
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    let record = note_by_id(&vault, "n1").expect("读").expect("n1");
    // Raw 记录只有 title/path，没有 basename 字段（编译期保证）。
    let _: &str = &record.title;
    let _: &str = &record.path;
    assert!(note_by_path(&vault, "源笔记").expect("路径读").is_some());
}

/// PM AC-9：Vault / ReadSnapshot 双实现一致；预算与失效接口只留签名（PENDING_§6-12）。
#[test]
fn pm_ac09_dual_connection_and_pending_interfaces() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    let snapshot = vault.open_read_snapshot().expect("只读快照");
    assert_eq!(
        note_by_id(&vault, "n1")
            .expect("vault")
            .map(|record| record.tags),
        note_by_id(&snapshot, "n1")
            .expect("snapshot")
            .map(|record| record.tags)
    );
    assert_eq!(BACKLINKS_BUDGET_PENDING, "PENDING_§6-12");
    let budget = BacklinksBudget::default();
    assert_eq!(budget.max_rows, 0, "数值未拍板，不是无限制");
    assert!(budget.notice.is_empty(), "文案未拍板，不编造");

    // trait 签名可消费；实现属于 M2（测试桩返回空，不代表库做了重算）。
    let probe = ProbeInvalidator;
    assert!(probe
        .invalidate(&["n2".to_owned()])
        .expect("接口")
        .is_empty());
    assert!(probe.detect_cycles().expect("接口").is_empty());
}

/// 结构树路径解析的退化场景：无 tree 节点时 note_by_path 仍能按标题命中。
#[test]
fn note_by_path_falls_back_to_title_without_tree() {
    let (_dir, vault) = fresh_vault();
    let doc = seed_note(&vault, "n1", "d1");
    doc.insert_scalars(0, "正文").expect("正文");
    commit_now(&vault, &doc, "batch-1");
    materialize_body(&vault, "n1", "d1", 1, PEER_A).expect("物化");
    let record = note_by_path(&vault, "测试笔记")
        .expect("按标题读")
        .expect("应存在");
    assert_eq!(record.note_id, "n1");
    assert_eq!(record.path, record.title);
}

/// 库文件路径在只读快照里保持一致（防止双实现指向不同库）。
#[test]
fn read_snapshot_points_to_the_same_file() {
    let (dir, vault) = fresh_vault();
    seed_pair(&vault);
    let snapshot = vault.open_read_snapshot().expect("快照");
    let expected: &Path = &vault_path(&dir);
    assert_eq!(snapshot.path(), expected);
}
