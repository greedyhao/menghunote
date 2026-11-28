//! schema v5 迁移回归（ADR 0027 M1）：v4 升级、幂等、高版本拒写、links.kind 守卫。
//!
//! 临时目录一律用 `CARGO_TARGET_TMPDIR`（见 support/mod.rs），不使用 `tempfile::tempdir()`。

mod support;

use menghunote_storage::{StorageError, Value, Vault, SCHEMA_VERSION};
use support::{fresh_vault, seed_note, vault_path};

/// v5 新增的 4 张表。
const V5_TABLES: [&str; 4] = [
    "bases_dependency_edge",
    "note_frontmatter",
    "note_frontmatter_prop",
    "note_tags_derived",
];

/// 把 v5 库在磁盘上"降级"回纯 v4 形态：删掉 v5 的全部 DDL 产物并把版本号退回 4。
///
/// 这是迁移测试的受控夹具：先让代码建出 v5 库，再人为拆掉 v5 增量，
/// 重新打开时就能真实走一遍 `migrate_v5`，而不是靠伪造版本号蒙混。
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
        .expect("降级到 v4 应当成功");
}

/// 查第一行第一列为整数。
fn scalar_i64(vault: &Vault, sql: &str) -> i64 {
    let rows = vault.query(sql, &[]).expect("查询应成功");
    match rows.first().and_then(|row| row.first()) {
        Some(Value::Integer(value)) => *value,
        other => panic!("SQL `{sql}` 期望整数，实际 {other:?}"),
    }
}

#[test]
fn upgrade_from_v4_adds_v5_objects_without_backfilling_bases_seq() {
    let (dir, vault) = fresh_vault();
    assert_eq!(SCHEMA_VERSION, 5, "本测试钉住 v5 为当前最高版本");

    // 造一篇"v4 时代已经物化过正文"的笔记：body_seq 远大于 0。
    let _doc = seed_note(&vault, "note-v4", "doc-v4");
    vault
        .exec(
            "UPDATE notes SET body_md = '旧正文', body_seq = 7 WHERE note_id = 'note-v4'",
            &[],
        )
        .expect("写入模拟的 v4 正文水位");
    drop(vault);

    // 拆掉 v5 DDL 后重新打开，走真实的 v4 → v5 迁移。
    {
        let vault = Vault::open(vault_path(&dir)).expect("打开 v5 库");
        downgrade_to_v4(&vault);
        assert_eq!(scalar_i64(&vault, "PRAGMA user_version"), 4);
    }
    let vault = Vault::open(vault_path(&dir)).expect("v4 库应当能升级到 v5");

    assert_eq!(
        vault.user_version().expect("读取升级后版本"),
        5,
        "迁移应把 user_version 推到 5"
    );
    for table in V5_TABLES {
        assert!(
            scalar_i64(
                &vault,
                &format!(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='{table}'"
                )
            ) == 1,
            "缺少 v5 新表 {table}"
        );
    }

    // PRAGMA table_info 的第二列才是列名。
    let column_names: Vec<String> = vault
        .query("PRAGMA table_info(notes)", &[])
        .expect("读取 notes 表结构")
        .iter()
        .filter_map(|row| match row.get(1) {
            Some(Value::Text(name)) => Some(name.clone()),
            _ => None,
        })
        .collect();
    assert!(
        column_names.iter().any(|name| name == "bases_seq"),
        "notes 应有 bases_seq 列，实际 {column_names:?}"
    );

    // 核心：只做 DDL，不回填。旧行的 body_seq=7 但 bases_seq 仍是默认 0。
    let rows = vault
        .query(
            "SELECT body_seq, bases_seq FROM notes WHERE note_id = 'note-v4'",
            &[],
        )
        .expect("读取旧行水位");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0][0], Value::Integer(7), "body_seq 不应被迁移改写");
    assert_eq!(
        rows[0][1],
        Value::Integer(0),
        "bases_seq 必须由 0 触发启动重建，迁移不得回填"
    );

    // 新表全部 STRICT（vault 测试也逐表校验，这里钉住 v5 表）。
    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM sqlite_master WHERE type='table' \
             AND name IN ('bases_dependency_edge','note_frontmatter','note_frontmatter_prop','note_tags_derived') \
             AND sql NOT LIKE '%STRICT%'"
        ),
        0,
        "v5 新表必须都是 STRICT"
    );
}

#[test]
fn reopening_v5_is_idempotent() {
    let dir = support::temp_dir();
    let path = vault_path(&dir);
    let vault = Vault::open(&path).expect("首次建库");
    let count_before = scalar_i64(
        &vault,
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
    );
    drop(vault);

    for round in 1..=2 {
        let vault = Vault::open(&path).expect("重复打开应当幂等");
        assert_eq!(
            vault.user_version().expect("读取版本"),
            SCHEMA_VERSION,
            "第 {round} 次重开不应改变版本"
        );
        assert_eq!(
            scalar_i64(
                &vault,
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'"
            ),
            count_before,
            "第 {round} 次重开不应重复建表"
        );
    }
}

#[test]
fn rejects_database_from_v6() {
    let (dir, vault) = fresh_vault();
    vault
        .exec_batch("PRAGMA user_version = 6")
        .expect("模拟更高版本库");
    drop(vault);

    let error = Vault::open(vault_path(&dir)).expect_err("v6 库必须拒绝以可写方式打开");
    assert!(
        matches!(
            error,
            StorageError::UnsupportedSchemaVersion {
                found: 6,
                supported: 5
            }
        ),
        "错误类型不符：{error}"
    );
}

#[test]
fn links_kind_trigger_accepts_wiki_and_embed_only() {
    let (_dir, vault) = fresh_vault();
    seed_note(&vault, "n1", "d1");

    let insert = |start: i64, kind: &str| {
        vault.exec(
            "INSERT INTO links(from_note_id,start_byte,end_byte,to_note_id,target,kind,body_seq) \
             VALUES('n1', ?1, ?2, NULL, ?3, ?4, 1)",
            &[
                Value::Integer(start),
                Value::Integer(start + 2),
                Value::Text("目标".to_owned()),
                Value::Text(kind.to_owned()),
            ],
        )
    };

    assert_eq!(insert(0, "wiki").expect("wiki 应写入"), 1);
    assert_eq!(insert(10, "embed").expect("embed 应写入"), 1);

    let rejected = insert(20, "formula_file").expect_err("M2 的 kind 不得写进 links");
    assert!(
        rejected.to_string().contains("links.kind only permits"),
        "应命中 kind 守卫触发器：{rejected}"
    );

    let updated = vault.exec(
        "UPDATE links SET kind = 'bogus' WHERE from_note_id = 'n1' AND start_byte = 0",
        &[],
    );
    assert!(updated.is_err(), "UPDATE 非法 kind 也必须被触发器挡住");

    assert_eq!(
        scalar_i64(
            &vault,
            "SELECT count(*) FROM links WHERE from_note_id = 'n1'"
        ),
        2,
        "非法写入不得留下脏行"
    );
}

#[test]
fn bases_dependency_edge_reserves_m2_kinds() {
    let (_dir, vault) = fresh_vault();
    seed_note(&vault, "n1", "d1");

    for (index, kind) in ["link", "embed", "formula_file", "property_ref", "as_file"]
        .into_iter()
        .enumerate()
    {
        let start = i64::try_from(index * 10).expect("测试下标可转换");
        vault
            .exec(
                "INSERT INTO bases_dependency_edge\
                 (from_note_id,to_note_id,edge_kind,target,start_byte,end_byte,bases_seq) \
                 VALUES('n1', NULL, ?1, '目标', ?2, ?3, 1)",
                &[
                    Value::Text(kind.to_owned()),
                    Value::Integer(start),
                    Value::Integer(start + 2),
                ],
            )
            .unwrap_or_else(|error| panic!("kind={kind} 应被 CHECK 放行：{error}"));
    }

    let rejected = vault.exec(
        "INSERT INTO bases_dependency_edge\
         (from_note_id,to_note_id,edge_kind,target,start_byte,end_byte,bases_seq) \
         VALUES('n1', NULL, 'bogus', '目标', 99, 101, 1)",
        &[],
    );
    assert!(rejected.is_err(), "未知 edge_kind 必须被 CHECK 拒绝");
}
