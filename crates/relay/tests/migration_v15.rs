//! ADR 0028：schema 14 → 17（v15 设备名两列 + v16 `control_format`/`profile_signer`
//! + v17 `log.device_id`）。
//!
//! 覆盖：真实 v14 形状库（删掉 v15/v16/v17 列 + 版本写回 14）升级后版本=17、
//! 五列/索引到位、既有设备行保留且新列初始为 NULL；重复 apply 幂等。

mod support;

use rusqlite::Connection;
use support::relay::db::schema;

const DEVICE: [u8; 16] = [7u8; 16];

fn version(conn: &Connection) -> String {
    let raw: Vec<u8> = conn
        .query_row(
            "SELECT value FROM relay_meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .expect("读 schema_version");
    String::from_utf8(raw).expect("schema_version 是 UTF-8")
}

#[test]
fn v14_database_is_migrated_to_v17_and_keeps_device_rows() {
    let mut conn = Connection::open_in_memory().expect("open memory db");
    // 1) 先建当前（v15）库，再删两列/写回 14，得到真实 v14 形状。
    schema::apply(&mut conn).expect("建 v16 库");
    conn.execute_batch(
        "ALTER TABLE devices DROP COLUMN profile_signer;
         ALTER TABLE devices DROP COLUMN profile_updated_at;
         ALTER TABLE devices DROP COLUMN display_name;
         ALTER TABLE vaults DROP COLUMN control_format;
         DROP INDEX IF EXISTS log_device;
         ALTER TABLE log DROP COLUMN device_id;",
    )
    .expect("删 v15/v16/v17 列");
    conn.execute(
        "UPDATE relay_meta SET value = ?1 WHERE key = ?2",
        (b"14".as_slice(), "schema_version"),
    )
    .expect("写回版本 14");

    // 2) 旧形状设备行（v14 列集）。
    conn.execute(
        "INSERT INTO devices(vault_id, device_id, sign_pk, hpke_pk, certificate,
                             certificate_signature, status, created_at, revoked_at,
                             last_seen, approval_control_rev, issued_authz_rev)
         VALUES (?1, ?2, ?3, ?4, X'', NULL, 'active', ?5, NULL, NULL, NULL, NULL)",
        (
            [1u8; 16].as_slice(),
            DEVICE.as_slice(),
            [2u8; 32].as_slice(),
            [3u8; 32].as_slice(),
            1_800_000_000_i64,
        ),
    )
    .expect("插入 v14 设备行");

    // 3) 升级。
    schema::apply(&mut conn).expect("14→16 迁移");
    assert_eq!(version(&conn), "17");
    let name: Option<String> = conn
        .query_row(
            "SELECT display_name FROM devices WHERE device_id = ?1",
            [DEVICE.as_slice()],
            |row| row.get(0),
        )
        .expect("读 display_name");
    assert!(name.is_none(), "旧行新列必须为 NULL");
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM devices", [], |row| row.get(0))
        .expect("设备行数");
    assert_eq!(count, 1, "迁移不得丢设备行");
    for (table, column) in [("vaults", "control_format"), ("devices", "profile_signer")] {
        let has = conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .expect("pragma")
            .query_map([], |row| row.get::<_, String>(1))
            .expect("rows")
            .filter_map(Result::ok)
            .any(|name| name == column);
        assert!(has, "{table}.{column} 必须由 v16 迁移补齐");
    }

    let has_log_device_index: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master \
             WHERE type = 'index' AND name = 'log_device')",
            [],
            |row| row.get(0),
        )
        .expect("log_device index");
    assert!(has_log_device_index, "v17 必须建立 log_device 索引");

    // 4) 重复 apply 幂等。
    schema::apply(&mut conn).expect("重复 apply 幂等");
    assert_eq!(version(&conn), "17");
}

/// v17 标记不能单独成立：`log.device_id` 存在但 v16 形状缺失时必须 fail-closed。
#[test]
fn partial_v17_shape_is_rejected_as_ambiguous() {
    let mut conn = Connection::open_in_memory().expect("open memory db");
    schema::apply(&mut conn).expect("建 v17 库");
    conn.execute("ALTER TABLE vaults DROP COLUMN control_format", [])
        .expect("制造半迁移形状");
    conn.execute("DELETE FROM relay_meta WHERE key = 'schema_version'", [])
        .expect("删元数据触发形状推断");
    let error = schema::apply(&mut conn).expect_err("半迁移必须 fail-closed");
    assert!(
        format!("{error}").contains("ambiguous"),
        "必须报 ambiguous：{error}"
    );
}
