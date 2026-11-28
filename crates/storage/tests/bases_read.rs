//! `file.*` 读接口回归（ADR 0027 §6.1-B）：五字段、嵌套标签边界、正反查、
//! Vault / ReadSnapshot 双实现一致性，以及 U-02/U-03 错误态标识。

mod support;

use menghunote_storage::{
    edges_from, edges_to, file_backlinks, file_has_tag, materialize_body, note_by_id, note_by_path,
    resolve_link_target, BacklinksBudget, LinkKindView, MaterializeOutcome, TagSourceView,
    UnverifiedTag, Value, Vault,
};
use support::{commit_now, fresh_vault, seed_note, PEER_A};

const SOURCE: &str = "---\ntags: [项目]\n---\n[[目标]] 与 ![[目标]]，标签 #a/b #ab 😀";

/// 建两篇笔记并接入结构树（路径解析/反查依赖 tree 行），然后物化。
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
            .expect("插入结构树节点");
    }

    source_doc.insert_scalars(0, SOURCE).expect("源笔记正文");
    commit_now(vault, &source_doc, "batch-1");
    target_doc
        .insert_scalars(0, "目标正文")
        .expect("目标笔记正文");
    commit_now(vault, &target_doc, "batch-1");

    assert!(matches!(
        materialize_body(vault, "n1", "d1", 1, PEER_A).expect("物化 n1"),
        MaterializeOutcome::Applied { .. }
    ));
    assert!(matches!(
        materialize_body(vault, "n2", "d2", 1, PEER_A).expect("物化 n2"),
        MaterializeOutcome::Applied { .. }
    ));
}

#[test]
fn note_by_id_returns_raw_record_with_exact_spans() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);

    let record = note_by_id(&vault, "n1")
        .expect("读取 raw 记录")
        .expect("n1 应存在");
    assert_eq!(record.note_id, "n1");
    assert_eq!(record.title, "源笔记");
    assert_eq!(record.path, "源笔记");
    assert_eq!(record.body_md, SOURCE);
    assert_eq!(record.bases_seq, 1);

    assert_eq!(
        record.frontmatter_raw,
        &SOURCE[..record.body_start as usize]
    );
    assert_eq!(
        record.frontmatter_span.slice(&record.body_md),
        Some(record.frontmatter_raw.as_str())
    );
    assert_eq!(record.properties.len(), 1);
    assert_eq!(record.properties[0].key, "tags");
    assert_eq!(record.properties[0].raw_value, "[项目]");
    assert_eq!(
        record.properties[0].value_range.slice(&record.body_md),
        Some("[项目]")
    );

    // file.links / file.embeds 分流正确，span 逐字节精确。
    assert_eq!(record.links.len(), 1);
    assert_eq!(record.links[0].kind, LinkKindView::Wiki);
    assert_eq!(record.links[0].to_note_id.as_deref(), Some("n2"));
    assert_eq!(
        record.links[0].span.slice(&record.body_md),
        Some("[[目标]]")
    );
    assert_eq!(record.embeds.len(), 1);
    assert_eq!(record.embeds[0].kind, LinkKindView::Embed);
    assert_eq!(
        record.embeds[0].span.slice(&record.body_md),
        Some("![[目标]]")
    );

    // file.tags：frontmatter + inline 合并，嵌套保留。
    let names: Vec<&str> = record.tags.iter().map(|tag| tag.name.as_str()).collect();
    assert!(names.contains(&"项目"), "{names:?}");
    assert!(names.contains(&"a/b"), "{names:?}");
    assert!(names.contains(&"ab"), "{names:?}");
    assert!(record
        .tags
        .iter()
        .any(|tag| tag.source == TagSourceView::Frontmatter));
    assert!(record
        .tags
        .iter()
        .any(|tag| tag.source == TagSourceView::Inline));
}

#[test]
fn note_by_path_and_resolve_link_target() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);

    assert_eq!(
        note_by_path(&vault, "源笔记")
            .expect("按路径读")
            .map(|record| record.note_id),
        Some("n1".to_owned())
    );
    assert_eq!(
        note_by_path(&vault, "不存在")
            .expect("按路径读")
            .map(|record| record.note_id),
        None
    );
    assert_eq!(
        resolve_link_target(&vault, "目标").expect("解析链接目标"),
        Some("n2".to_owned())
    );
    assert_eq!(
        resolve_link_target(&vault, "目标.md").expect("去 .md 后解析"),
        Some("n2".to_owned())
    );
    assert_eq!(
        resolve_link_target(&vault, "").expect("空目标"),
        None,
        "空目标指向当前笔记，不由全局解析决定"
    );
}

#[test]
fn has_tag_matches_nested_with_slash_boundary_only() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);

    assert!(file_has_tag(&vault, "n1", "a").expect("a 命中 a/b"));
    assert!(file_has_tag(&vault, "n1", "ab").expect("ab 精确命中"));
    assert!(!file_has_tag(&vault, "n1", "b").expect("b 不是 a/b 的前缀边界"));
    assert!(file_has_tag(&vault, "n1", "项目").expect("frontmatter 标签"));
    assert!(file_has_tag(&vault, "n1", "A").expect("归一化后大小写不敏感"));
    assert!(!file_has_tag(&vault, "n1", "").expect("空标签不命中"));
}

#[test]
fn backlinks_and_dependency_edges_support_forward_and_reverse_lookup() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);

    let back = file_backlinks(&vault, "n2", &BacklinksBudget::default()).expect("反查");
    assert_eq!(back.len(), 2, "wiki 与 embed 都产生反向链接");
    let kinds: Vec<LinkKindView> = back.iter().map(|link| link.kind).collect();
    assert!(kinds.contains(&LinkKindView::Wiki));
    assert!(kinds.contains(&LinkKindView::Embed));
    assert!(back
        .iter()
        .all(|link| link.to_note_id.as_deref() == Some("n1")));

    let outgoing = edges_from(&vault, "n1").expect("出边");
    assert_eq!(outgoing.len(), 2);
    assert!(outgoing.iter().any(|edge| edge.edge_kind == "link"));
    assert!(outgoing.iter().any(|edge| edge.edge_kind == "embed"));

    let incoming = edges_to(&vault, "n2").expect("入边");
    assert_eq!(incoming.len(), 2, "被链接笔记变更要能反查到引用它的笔记");
    assert!(incoming.iter().all(|edge| edge.from_note_id == "n1"));
}

#[test]
fn read_snapshot_implements_the_same_queries() {
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    let snapshot = vault.open_read_snapshot().expect("打开只读快照");

    let from_vault = note_by_id(&vault, "n1").expect("Vault 读").expect("n1");
    let from_snapshot = note_by_id(&snapshot, "n1").expect("快照读").expect("n1");
    assert_eq!(from_vault.note_id, from_snapshot.note_id);
    assert_eq!(from_vault.body_md, from_snapshot.body_md);
    assert_eq!(from_vault.frontmatter_raw, from_snapshot.frontmatter_raw);
    assert_eq!(from_vault.properties, from_snapshot.properties);
    assert_eq!(from_vault.tags, from_snapshot.tags);
    assert_eq!(from_vault.links, from_snapshot.links);
    assert_eq!(from_vault.embeds, from_snapshot.embeds);

    assert!(file_has_tag(&snapshot, "n1", "a").expect("快照 hasTag"));
    assert_eq!(
        file_backlinks(&snapshot, "n2", &BacklinksBudget::default())
            .expect("快照反查")
            .len(),
        2
    );
}

#[test]
fn unverified_items_are_error_tags_not_real_fields() {
    assert_eq!(UnverifiedTag::file_basename().code, "U-02");
    assert_eq!(UnverifiedTag::render_comparison("Image").code, "U-03");
    // M1 的 raw 记录里没有 basename 字段；这里通过编译即证明没有偷加。
    let (_dir, vault) = fresh_vault();
    seed_pair(&vault);
    let record = note_by_id(&vault, "n1").expect("读").expect("n1");
    let _: &str = &record.title;
    let _: &str = &record.path;
}
