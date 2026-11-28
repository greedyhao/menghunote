//! 本地仓库大小（设置页「同步」分类展示用；只读，不触发同步/轮转）。
//!
//! 口径（刻意保守）：
//! - **主库** = SQLite 主文件 + `-wal`（不含 `-shm`，它只是 WAL 索引）；
//! - **资产** = `assets.byte_len` 之和（原始字节，不含 SQLite 页/索引开销）；
//! - **待同步** = `sync_outbox` 中 `pending`/`encrypted`/`sent` 的行数（未 durable ACK）；
//! - **待应用** = 已验证但尚未集成的 inbox 行数（与自动同步状态行同口径）。
//!
//! 统计失败（库打不开/查询失败）只返回 `None` 给 UI，不阻塞设置页；不对大小做任何
//! 配额/删除判断。

use std::path::{Path, PathBuf};

use menghunote_storage::{asset_bytes_total, count_inbox_ready, count_outbox_pending, Vault};

/// 一次大小快照（打开设置页/切到「同步」分类时重算）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultSizeReport {
    /// 主库文件字节（不含 WAL）。
    pub db_bytes: u64,
    /// WAL 文件字节。
    pub wal_bytes: u64,
    /// `assets.byte_len` 之和（原始字节）。
    pub asset_bytes: u64,
    /// 未 ACK 的 outbox 行数。
    pub outbox_pending: u64,
    /// 已验证、待集成的 inbox 行数。
    pub inbox_ready: u64,
}

impl VaultSizeReport {
    /// 统计一个已打开的 vault（只读查询；调用方负责不阻塞 UI 线程）。
    pub fn measure(vault: &Vault) -> Result<Self, String> {
        let db = vault.path();
        let db_bytes = file_len(db);
        let wal_bytes = file_len(&sidecar(db, "-wal"));
        let asset_bytes = asset_bytes_total(vault).map_err(|error| error.to_string())?;
        let outbox_pending = count_outbox_pending(vault).map_err(|error| error.to_string())?;
        let inbox_ready = count_inbox_ready(vault).map_err(|error| error.to_string())?;
        Ok(Self {
            db_bytes,
            wal_bytes,
            asset_bytes,
            outbox_pending,
            inbox_ready,
        })
    }

    /// 主库 + WAL 的合计（UI 里「主库」显示这个数）。
    #[must_use]
    pub const fn db_total_bytes(&self) -> u64 {
        self.db_bytes.saturating_add(self.wal_bytes)
    }

    /// 设置页一行文案（固定标签走 i18n，数字/单位不翻译）。
    #[must_use]
    pub fn line(&self) -> String {
        crate::ui_text::settings_vault_size_line(
            &format_bytes(self.db_total_bytes()),
            &format_bytes(self.wal_bytes),
            &format_bytes(self.asset_bytes),
            self.outbox_pending,
            self.inbox_ready,
        )
    }
}

/// SQLite sidecar 路径（`<db>.db-wal` → 在完整文件名后追加 `-wal`，不是换扩展名）。
fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map_or_else(std::ffi::OsString::new, std::ffi::OsString::from);
    name.push(suffix);
    path.with_file_name(name)
}

/// 文件大小；不存在/无权限按 0（大小展示不应因此报错）。
fn file_len(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |meta| meta.len())
}

/// 人类可读字节数：`0 B` / `12 B` / `1.2 KiB` / `3.4 MiB` / `5.6 GiB`。
///
/// 固定一位小数（KiB 及以上），单位用二进制（1024）。
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let bytes_f = bytes as f64;
    if bytes_f >= GIB {
        format!("{:.1} GiB", bytes_f / GIB)
    } else if bytes_f >= MIB {
        format!("{:.1} MiB", bytes_f / MIB)
    } else if bytes_f >= KIB {
        format!("{:.1} KiB", bytes_f / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_formatted_with_binary_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1536), "1.5 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MiB");
        assert_eq!(format_bytes(3 * 1024 * 1024 + 512 * 1024), "3.5 MiB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.0 GiB");
    }

    #[test]
    fn sidecar_appends_suffix_to_full_file_name() {
        let path = Path::new("/tmp/vault.db");
        assert_eq!(sidecar(path, "-wal"), PathBuf::from("/tmp/vault.db-wal"));
        assert_eq!(sidecar(path, "-shm"), PathBuf::from("/tmp/vault.db-shm"));
    }

    #[test]
    fn measure_reports_an_empty_vault_without_errors() {
        // 仓库纪律：测试临时目录落仓库 `target/tmp`（不要 `%TEMP%`）。
        // lib 单测拿不到 `CARGO_TARGET_TMPDIR`，与 `export.rs` 的回退顺序一致。
        let base = std::env::var_os("CARGO_TARGET_TMPDIR").map_or_else(
            || {
                std::env::var_os("CARGO_TARGET_DIR").map_or_else(
                    || {
                        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("..")
                            .join("..")
                            .join("target")
                            .join("tmp")
                    },
                    |dir| std::path::PathBuf::from(dir).join("tmp"),
                )
            },
            std::path::PathBuf::from,
        );
        let dir = base.join(format!(
            "menghunote-vault-size-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        let path = dir.join("vault.db");
        let vault = Vault::open(&path).expect("打开空库");
        let report = VaultSizeReport::measure(&vault).expect("统计空库");
        assert!(report.db_bytes > 0, "主库文件必须存在：{report:?}");
        assert_eq!(report.asset_bytes, 0);
        assert_eq!(report.outbox_pending, 0);
        assert_eq!(report.inbox_ready, 0);
        assert!(report.line().contains("MiB") || report.line().contains("KiB"));
        drop(vault);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
