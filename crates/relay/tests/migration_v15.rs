//! ADR 0028：schema 14 → 15（`devices.display_name` / `devices.profile_updated_at`）。
//!
//! 覆盖：真实 v14 形状库（删掉两列 + 版本写回 14）升级后版本=15、两列到位、
//! 既有设备行保留且新列初始为 NULL；重复 apply 幂等。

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
fn v14_database_is_migrated_to_v15_and_keeps_device_rows() {
    let mut conn = Connection::open_in_memory().expect("open memory db");
    // 1) 先建当前（v15）库，再删两列/写回 14，得到真实 v14 形状。
    schema::apply(&mut conn).expect("建 v15 库");
    conn.execute_batch(
        "ALTER TABLE devices DROP COLUMN display_name;
         ALTER TABLE devices DROP COLUMN profile_updated_at;",
    )
    .expect("删两列");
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
    schema::apply(&mut conn).expect("14→15 迁移");
    assert_eq!(version(&conn), "15");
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

    // 4) 重复 apply 幂等。
    schema::apply(&mut conn).expect("重复 apply 幂等");
    assert_eq!(version(&conn), "15");
}
