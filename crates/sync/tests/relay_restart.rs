//! 本机 TLS relay 重启后的重连回归（本地 harness：自签 CA + 放行验签 hook）。
//!
//! 真实 relay（生产 Ed25519Hook + 系统信任根）上的 TLS 验收见
//! `crates/app/tests/real_tls_acceptance.rs`；本文件不连远端，只验证：
//! relay 进程重启（监听重启、旧 TCP 连接被切断、DB 中的 token/控制链/游标保留）后，
//! 客户端带着共享连接池与跨轮缓存仍能在下一轮同步恢复，不静默卡死。
//!
//! 注意：`menghunote-dev-relay` 的验签 hook 一律放行，本文件只验证**连接/重连**语义，
//! 不能当作鉴权/验签验收（那由真实 relay 的只读 TLS 用例覆盖）。

use std::path::Path;
use std::sync::Arc;

use menghunote_dev_relay::DevRelay;
use menghunote_storage::{list_tree, StructureWriter, SyncContext, Vault};
use menghunote_sync::dev_local::DevLocal;
use menghunote_sync::http_relay::{RelayControlCache, RelayTokenCache};
use menghunote_sync::http_transport::DEFAULT_TRANSPORT_TIMEOUTS;
use menghunote_sync::identity::LocalIdentityV1;
use menghunote_sync::relay_context::RelayContext;
use menghunote_sync::remote_init::{create_remote, join_remote};
use menghunote_sync::SyncError;
use tempfile::{Builder as TempDirBuilder, TempDir};

fn temp_root(prefix: &str) -> TempDir {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("relay-restart-{prefix}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("创建 target/tmp 下的测试根目录失败");
    TempDirBuilder::new()
        .prefix("case-")
        .tempdir_in(&root)
        .expect("在 target/tmp 下创建临时目录失败")
}

/// 生产 TLS context + 显式注入本地 harness 的自签 CA（只加信任根，不改校验策略）。
fn remote_context(relay: &DevRelay) -> RelayContext {
    let ca = relay.tls_ca_der().expect("必须是 TLS relay").to_vec();
    RelayContext::remote_tls(relay.base_url(), DEFAULT_TRANSPORT_TIMEOUTS)
        .expect("remote_tls context")
        .with_test_extra_roots(vec![ca])
        .expect("注入自签根")
}

/// 测试用"身份落盘"回调：只记录已调用，不写任何真实受保护文件。
fn ok_identity(_identity: &LocalIdentityV1) -> Result<(), SyncError> {
    Ok(())
}

/// 在 A 的库里建一篇笔记（结构 CRDT；足以验证基线导入与后续同步）。
fn seed_note(vault: &Vault, identity: &LocalIdentityV1, title: &str) {
    let peer = identity.loro_peer_id();
    let epoch = identity.current_epoch;
    let mut writer =
        StructureWriter::open_with_sync(vault, peer, Some(SyncContext::new(peer, epoch)))
            .expect("打开结构写入口");
    writer.doc().create_note(title, 1).expect("新建笔记");
    writer.commit("relay-restart-seed").expect("结构提交");
}

/// relay 重启（同 DB/端口/证书）后，两侧带共享连接池与跨轮缓存继续同步并双向可见。
#[test]
fn client_recovers_after_tls_relay_restart() {
    let mut relay = DevRelay::start_tls().expect("起进程内 TLS relay 失败");
    let dir = temp_root("tls");
    let a_path = dir.path().join("a/vault.sqlite3");
    let ctx = remote_context(&relay);
    let a = create_remote(
        ctx.clone(),
        relay.setup_secret(),
        &a_path,
        "relay-restart A",
        ok_identity,
    )
    .expect("A Create 失败");
    seed_note(&a.vault, &a.identity, "重启前的笔记");
    DevLocal::publish_initial_pair_with_identity(&ctx, &a.vault, &a.identity)
        .expect("发布初始基线失败");
    let b_path = dir.path().join("b/vault.sqlite3");
    let b = join_remote(
        ctx.clone(),
        a.vault_id,
        &a.recovery_code,
        &b_path,
        ok_identity,
    )
    .expect("B Join 失败");

    // 共享连接池 + 跨轮缓存：让重启前真实建立并缓存 TLS keep-alive 连接。
    let pool = ctx.new_transport_pool();
    let a_ctx = ctx
        .clone()
        .with_transport_pool(pool.clone())
        .with_token_cache(Arc::new(RelayTokenCache::default()))
        .with_control_cache(Arc::new(RelayControlCache::default()));
    let b_ctx = ctx
        .clone()
        .with_transport_pool(pool)
        .with_token_cache(Arc::new(RelayTokenCache::default()))
        .with_control_cache(Arc::new(RelayControlCache::default()));
    DevLocal::sync_once(&a_ctx, &a.vault, &a.identity).expect("A 预热同步失败");
    DevLocal::sync_once(&b_ctx, &b.vault, &b.identity).expect("B 预热同步失败");

    // A 写一篇新笔记（待推送的写请求），然后重启 relay：旧连接全部被切断。
    seed_note(&a.vault, &a.identity, "重启后的笔记");
    relay.restart().expect("重启本地 TLS relay 失败");

    // 旧连接已死；客户端必须重连并完成推送/拉取，不得静默卡死。
    DevLocal::sync_once(&a_ctx, &a.vault, &a.identity).expect("relay 重启后 A 必须同步成功");
    DevLocal::sync_once(&b_ctx, &b.vault, &b.identity).expect("relay 重启后 B 必须同步成功");
    let tree = list_tree(&b.vault).expect("B 结构树失败");
    let titles: Vec<&str> = tree.iter().map(|row| row.title.as_str()).collect();
    assert!(
        titles.contains(&"重启后的笔记"),
        "B 必须看到重启后 A 写入的笔记：{titles:?}"
    );

    // 反向再验证一轮：B 写 → A 读（确认不是单边偶然成功）。
    seed_note(&b.vault, &b.identity, "B 重启后回写");
    DevLocal::sync_once(&b_ctx, &b.vault, &b.identity).expect("B 重启后推送失败");
    DevLocal::sync_once(&a_ctx, &a.vault, &a.identity).expect("A 重启后拉取失败");
    let tree = list_tree(&a.vault).expect("A 结构树失败");
    let titles: Vec<&str> = tree.iter().map(|row| row.title.as_str()).collect();
    assert!(
        titles.contains(&"B 重启后回写"),
        "A 必须看到重启后 B 写入的笔记：{titles:?}"
    );
}
