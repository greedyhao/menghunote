//! 临时真实 TLS 验收：消费用户提供的 `mn-pair://create` 票据，走
//! create → publish → invite → join → 双向同步。链接只从环境变量读，不打印。
#![cfg(feature = "dev-sync")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use menghunote_app::dev_sync::DevIdentityStore;
use menghunote_storage::{
    append_updates_with_sync_intents, list_tree, load_body_doc, local_sync_intent, BodyDoc,
    HeadState, StructureWriter, SyncContext, UpdateRecord, Vault,
};
use menghunote_sync::api_version::RelayApiVersion;
use menghunote_sync::create_link::CreateLink;
use menghunote_sync::dev_local::{ApplyOutcome, DevLocal};
use menghunote_sync::http_relay::{
    Clock, MemberStatus, RelayControlCache, RelayTokenCache, SystemClock,
};
use menghunote_sync::http_transport::{tls_handshake_count, DEFAULT_TRANSPORT_TIMEOUTS};
use menghunote_sync::identity::LocalIdentityV1;
use menghunote_sync::invite_link::{
    approve_pending_device, create_invite_link, InviteFinish, InviteJoin, InviteLinkTarget,
};
use menghunote_sync::relay_context::RelayContext;
use menghunote_sync::relay_policy::RelayMode;
use menghunote_sync::remote_init::create_vault_with_ticket;
use menghunote_sync::SyncError;

/// 真实 relay origin 不入库：必须由 `MN_REAL_RELAY` 显式提供。
fn real_relay_origin() -> String {
    std::env::var("MN_REAL_RELAY")
        .expect("复用真实 TLS 实例必须设置 MN_REAL_RELAY（真实 relay 地址不入库）")
}

fn ensure_test_user_key() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        // 持久实例必须复用同一把用户主键；`MN_REAL_XDG` 指向已存在的
        // 实例用户主键目录（`.acceptance/real-tls-*/xdg`）。缺省按进程建新目录（一次性创建场景）。
        let dir = std::env::var_os("MN_REAL_XDG").map_or_else(
            || {
                Path::new(env!("CARGO_TARGET_TMPDIR"))
                    .join(format!("real-tls-xdg-{}", std::process::id()))
            },
            PathBuf::from,
        );
        std::fs::create_dir_all(&dir).expect("创建测试 XDG_DATA_HOME 失败");
        std::env::set_var("XDG_DATA_HOME", &dir);
        menghunote_sync::identity_wrap::initialize_user_key().expect("初始化测试用户主键失败");
    });
}

/// 仓库根的验收实例目录：`.acceptance/`（已 `.gitignore`）。
///
/// 放在仓库内但**不在 `target/` 下**，避免清理构建产物时把持久实例连带删掉
/// （2026-12-15 教训：上一轮 `target/tmp/real-tls-manual-49e23f25` 已被清理）。
fn acceptance_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(".acceptance")
}

/// 持久测试目录：不自动删除，供后续继续使用。
///
/// 默认 `.acceptance/real-tls-manual-<unix秒>`；可用 `MN_REAL_TEST_ROOT` 指定
/// 绝对路径（必须尚不存在，避免复用旧身份/恢复码导致混淆）。
fn test_root() -> PathBuf {
    let root = std::env::var_os("MN_REAL_TEST_ROOT").map_or_else(
        || {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("系统时钟早于 UNIX_EPOCH")
                .as_secs();
            acceptance_dir().join(format!("real-tls-manual-{stamp}"))
        },
        PathBuf::from,
    );
    assert!(
        !root.exists(),
        "MN_REAL_TEST_ROOT 必须不存在：{root:?}（避免复用旧身份/恢复码）"
    );
    std::fs::create_dir_all(&root).expect("创建持久测试目录失败");
    root
}

fn write_recovery_code(path: &Path, code: &str) {
    std::fs::write(path, code).expect("写恢复码失败");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .expect("设置恢复码文件权限失败");
    }
}

fn seed_note(vault: &Vault, peer: u64, epoch: u64, title: &str, text: &str) -> String {
    let ctx = SyncContext::new(peer, epoch);
    let mut writer = StructureWriter::open_with_sync(vault, peer, Some(ctx)).expect("结构写入口");
    let seed = writer.doc().create_note(title, 1).expect("新建笔记失败");
    writer.commit("real-tls-note").expect("结构提交");
    let (doc, head) = load_body_doc(vault, &seed.body_doc_id, peer, None).expect("正文");
    doc.insert_scalars(0, text).expect("写正文");
    let base = head.version_vector().expect("vv");
    let update = doc.pending_update(&base).expect("增量");
    let seq = head.head_seq.saturating_add(1);
    let intent = local_sync_intent(
        &seed.body_doc_id,
        seq,
        "real-tls-body",
        SyncContext::new(peer, epoch),
    )
    .expect("intent");
    append_updates_with_sync_intents(
        vault,
        &seed.body_doc_id,
        head.head_seq,
        &[UpdateRecord::new(intent.batch_id.clone(), update)],
        &[intent],
    )
    .expect("正文提交");
    seed.body_doc_id
}

fn body_text(vault: &Vault, doc_id: &str, peer: u64) -> String {
    let (doc, _) = load_body_doc(vault, doc_id, peer, None).expect("读正文");
    doc.text()
}

#[test]
#[ignore = "需要真实 TLS relay 与一次性 mn-pair://create 票据（MN_REAL_CREATE_LINK）"]
fn real_tls_create_publish_invite_join_sync() {
    let dir = test_root();
    // 持久实例的用户主键跟实例一起保留，后续复用身份才能解封。
    if std::env::var_os("MN_REAL_XDG").is_none() {
        std::env::set_var("MN_REAL_XDG", dir.join("xdg"));
    }
    ensure_test_user_key();
    let raw = std::env::var("MN_REAL_CREATE_LINK").expect("必须设置 MN_REAL_CREATE_LINK");
    let link = CreateLink::parse(&raw).expect("解析创建链接失败");
    assert_eq!(
        link.mode,
        menghunote_sync::relay_policy::RelayMode::RemoteTls,
        "必须是真实 TLS 链接"
    );
    let a_path = dir.join("a").join("vault.sqlite3");
    let store = DevIdentityStore;
    let context = RelayContext::from_mode(link.mode, &link.relay, DEFAULT_TRANSPORT_TIMEOUTS)
        .expect("构造 remote_tls context 失败")
        .with_api_version(RelayApiVersion::V2);

    let created = create_vault_with_ticket(
        context.clone(),
        link.vault_id,
        &link.ticket,
        link.pin,
        &a_path,
        "real-tls",
        |identity| {
            store
                .persist_protected(&a_path, identity)
                .map_err(|error| menghunote_sync::SyncError::Io(format!("身份落盘：{error:#}")))
        },
    )
    .expect("真实 TLS 票据创建失败");
    let recovery_path = dir.join("a").join("recovery-code.txt");
    write_recovery_code(&recovery_path, &created.recovery_code);
    let peer = created.identity.loro_peer_id();
    let epoch = created.identity.current_epoch;
    DevLocal::publish_initial_pair_with_identity(&context, &created.vault, &created.identity)
        .expect("发布初始基线失败");
    let _doc_id = seed_note(
        &created.vault,
        peer,
        epoch,
        "真实 TLS 笔记",
        "real tls line",
    );
    DevLocal::sync_once(&context, &created.vault, &created.identity).expect("A 同步失败");

    let invite =
        create_invite_link(&context, &created.vault, &created.identity).expect("生成邀请失败");
    let target = InviteLinkTarget::parse(&invite.url).expect("解析邀请失败");
    let b_path = dir.join("b").join("vault.sqlite3");
    let now = SystemClock.now_secs();
    let started = InviteJoin::redeem(&context, &target, &b_path, now).expect("B 兑换失败");
    let b_device = started.pending.device_id;
    drop(started.vault);
    let b_vault = Vault::open(&b_path).expect("重开 B 库失败");
    let approved =
        approve_pending_device(&context, &created.vault, &created.identity, b_device, now)
            .expect("A 批准 B 失败");
    assert!(approved.changed);
    let joined = match InviteJoin::finish(&context, &b_vault, now).expect("B bootstrap 失败") {
        InviteFinish::Joined(joined) => joined,
        InviteFinish::WaitingForApproval => panic!("批准后仍等待"),
    };
    store
        .persist_protected(&b_path, &joined.identity)
        .expect("B 身份落盘失败");
    DevLocal::sync_once(&context, &b_vault, &joined.identity).expect("B 同步失败");
    let tree = list_tree(&b_vault).expect("B 结构树");
    let entry = tree
        .iter()
        .find(|entry| entry.title == "真实 TLS 笔记")
        .expect("B 必须看到 A 的笔记");
    let doc_id = entry.body_doc_id.as_deref().expect("笔记必须有正文 id");
    assert!(body_text(&b_vault, doc_id, joined.identity.loro_peer_id()).contains("real tls line"));
    eprintln!(
        "[real-tls] create/publish/invite/join/sync OK vault={} device={}",
        menghunote_sync::ids::hex_of(&created.vault_id),
        menghunote_sync::ids::hex_of(&b_device)
    );
    eprintln!("[real-tls] A 实例保留在 {}", a_path.display());
    eprintln!("[real-tls] B 实例保留在 {}", b_path.display());
    eprintln!(
        "[real-tls] A 恢复码（0600）保留在 {}",
        recovery_path.display()
    );
}

/// 已保留实例上的缓存失效验收：A 改名推进 control_rev，B 的跨轮控制链缓存必须
/// 失效，同一 client 新读到的成员视图必须带新名字。
#[test]
#[ignore = "需要已保留的真实 TLS 实例（MN_REAL_TEST_ROOT）"]
fn real_tls_control_cache_invalidates_after_rename() {
    ensure_test_user_key();
    let root = std::env::var_os("MN_REAL_TEST_ROOT")
        .map(PathBuf::from)
        .expect("必须设置 MN_REAL_TEST_ROOT 指向已保留实例");
    let relay = real_relay_origin();
    let a_path = root.join("a").join("vault.sqlite3");
    let b_path = root.join("b").join("vault.sqlite3");
    let store = DevIdentityStore;
    let a_vault = Vault::open(&a_path).expect("打开 A 库失败");
    let b_vault = Vault::open(&b_path).expect("打开 B 库失败");
    let a_id = store.load(&a_path).expect("读取 A 身份失败");
    let b_id = store.load(&b_path).expect("读取 B 身份失败");
    let base = RelayContext::from_mode(
        menghunote_sync::relay_policy::RelayMode::RemoteTls,
        &relay,
        DEFAULT_TRANSPORT_TIMEOUTS,
    )
    .expect("构造 remote_tls context 失败")
    .with_api_version(RelayApiVersion::V2);
    let control = Arc::new(RelayControlCache::default());
    let cached = base.clone().with_control_cache(Arc::clone(&control));

    // 同一个 client 连读两次成员：第二次必须直接命中已验证控制链快照。
    let mut b_client = cached
        .clone()
        .open(&b_vault, &b_id)
        .expect("打开 B client 失败")
        .into_client();
    let first = b_client.members().expect("B 首次成员读取失败");
    assert!(
        first.iter().any(|member| {
            member.device_id == a_id.device_id && member.status == MemberStatus::Active
        }) && first.iter().any(|member| {
            member.device_id == b_id.device_id && member.status == MemberStatus::Active
        }),
        "A/B 必须都在 active 成员集合里（实例上可能还留有已吊销的临时设备）"
    );
    drop(b_client);
    // 新 client 从跨轮缓存安装已验证控制链；同 client 的 control 还在内存里，
    // 不会走 `RelayControlCache` 的安装路径。
    let mut b_client = cached
        .clone()
        .open(&b_vault, &b_id)
        .expect("重开 B client 失败")
        .into_client();
    let _second = b_client.members().expect("B 第二次成员读取失败");
    assert!(control.hits() > 0, "跨轮控制链缓存必须命中过");
    let control_hits = control.hits();

    // A 改自己的名字 → 控制链 control_rev 前进。
    let stamp = SystemClock.now_secs().saturating_mul(1000);
    let a_name = format!("A 真机 {stamp}");
    DevLocal::rename_device(
        &base,
        &a_vault,
        &a_id,
        a_id.device_id,
        a_name.clone(),
        stamp,
    )
    .expect("A 改名失败");

    // 同一 client 再读：/state 发现 control_rev 前进，旧快照必须失效并重拉。
    let members = b_client.members().expect("B 改名后成员读取失败");
    assert_eq!(
        control.hits(),
        control_hits,
        "control_rev 前进后不得命中旧控制链缓存"
    );
    assert!(
        members
            .iter()
            .any(|member| member.device_id == a_id.device_id
                && member.display_name.as_deref() == Some(a_name.as_str())),
        "B 必须看到 A 的新名字"
    );

    // B 自签改名，A 下一轮必须看到。
    let b_name = format!("B 真机 {stamp}");
    DevLocal::rename_device(
        &base,
        &b_vault,
        &b_id,
        b_id.device_id,
        b_name.clone(),
        stamp,
    )
    .expect("B 自签改名失败");
    DevLocal::sync_once(&base, &a_vault, &a_id).expect("A 同步 B 改名失败");
    let members = DevLocal::members(&base, &a_vault, &a_id).expect("A 读成员失败");
    assert!(
        members
            .iter()
            .any(|member| member.device_id == b_id.device_id
                && member.display_name.as_deref() == Some(b_name.as_str())),
        "A 必须看到 B 的新名字"
    );
    eprintln!(
        "[real-tls] cache invalidation OK A={} B={}",
        menghunote_sync::ids::hex_of(&a_id.device_id),
        menghunote_sync::ids::hex_of(&b_id.device_id)
    );
}

/// 真实 TLS 下的 UPDATE worker 池：一批 UPDATE 必须命中跨对象预取，且握手数
/// 不能随对象数线性增长（4 个长驻 worker 复用连接）。
#[test]
#[ignore = "需要已保留的真实 TLS 实例（MN_REAL_TEST_ROOT）"]
fn real_tls_update_worker_pool_uses_bounded_handshakes() {
    ensure_test_user_key();
    let root = std::env::var_os("MN_REAL_TEST_ROOT")
        .map(PathBuf::from)
        .expect("必须设置 MN_REAL_TEST_ROOT 指向已保留实例");
    let relay = real_relay_origin();
    let a_path = root.join("a").join("vault.sqlite3");
    let b_path = root.join("b").join("vault.sqlite3");
    let store = DevIdentityStore;
    let a_vault = Vault::open(&a_path).expect("打开 A 库失败");
    let b_vault = Vault::open(&b_path).expect("打开 B 库失败");
    let a_id = store.load(&a_path).expect("读取 A 身份失败");
    let b_id = store.load(&b_path).expect("读取 B 身份失败");
    let base = RelayContext::from_mode(
        menghunote_sync::relay_policy::RelayMode::RemoteTls,
        &relay,
        DEFAULT_TRANSPORT_TIMEOUTS,
    )
    .expect("构造 remote_tls context 失败")
    .with_api_version(RelayApiVersion::V2);

    // 12 篇笔记 = 12 条正文 UPDATE + 结构 UPDATE；足以触发 4 个 worker 的滚动窗口。
    for index in 0..12 {
        seed_note(
            &a_vault,
            a_id.loro_peer_id(),
            a_id.current_epoch,
            &format!("worker-{index}"),
            &format!("worker line {index}"),
        );
    }
    DevLocal::sync_once(&base, &a_vault, &a_id).expect("A 推送 worker 数据失败");

    let handshakes_before = tls_handshake_count();
    let report = DevLocal::sync_once(&base, &b_vault, &b_id).expect("B 拉取 worker 数据失败");
    let handshakes_after = tls_handshake_count();
    assert!(
        report.pull.update_prefetch_hits >= 4,
        "必须命中跨对象 UPDATE 预取：{:?}",
        report.pull
    );
    let delta = handshakes_after.saturating_sub(handshakes_before);
    assert!(
        delta <= 10,
        "12 条 UPDATE 的握手数必须受 4 worker 限制，实际 {delta}"
    );
    eprintln!(
        "[real-tls] worker pool OK updates={} handshakes={delta}",
        report.pull.update_prefetch_hits
    );
}

/// 用 A 的邀请把一台新设备加入已保留实例，落盘身份与库并完成首次同步。
fn join_new_device(
    base: &RelayContext,
    a_vault: &Vault,
    a_id: &LocalIdentityV1,
    vault_path: &Path,
) -> LocalIdentityV1 {
    let invite = create_invite_link(base, a_vault, a_id).expect("生成邀请失败");
    let target = InviteLinkTarget::parse(&invite.url).expect("解析邀请失败");
    let now = SystemClock.now_secs();
    let started = InviteJoin::redeem(base, &target, vault_path, now).expect("C 兑换邀请失败");
    let device = started.pending.device_id;
    drop(started.vault);
    let vault = Vault::open(vault_path).expect("重开 C 库失败");
    let approved = approve_pending_device(base, a_vault, a_id, device, now).expect("A 批准 C 失败");
    assert!(approved.changed, "批准新设备必须改变 pending 状态");
    let joined = match InviteJoin::finish(base, &vault, now).expect("C bootstrap 失败") {
        InviteFinish::Joined(joined) => joined,
        InviteFinish::WaitingForApproval => panic!("批准后 C 仍等待"),
    };
    DevIdentityStore
        .persist_protected(vault_path, &joined.identity)
        .expect("C 身份落盘失败");
    DevLocal::sync_once(base, &vault, &joined.identity).expect("C 首次同步失败");
    joined.identity
}

/// 真实 TLS 下的访问吊销 + 跨轮缓存失效重认证（SYNC-02）：
///
/// 1. 新设备 C 加入后，B 用带跨轮 token/控制链缓存的 context 连续同步，第二轮确认真实命中缓存；
/// 2. A 吊销 C → `auth_rev` 前进，全 vault 旧 token 立即失效；
/// 3. C 的下一轮同步必须显式失败（`REVOKED`、不可重试），不能静默卡死；
/// 4. B 带着旧 token 发起下一轮：relay 403 REVOKED → 清缓存重认证一次 → 同步恢复；
/// 5. A 继续正常同步，C 在权威成员视图里是 `Revoked`。
#[test]
#[ignore = "需要已保留的真实 TLS 实例（MN_REAL_TEST_ROOT）"]
fn real_tls_revocation_forces_reauth_and_blocks_revoked_device() {
    ensure_test_user_key();
    let root = std::env::var_os("MN_REAL_TEST_ROOT")
        .map(PathBuf::from)
        .expect("必须设置 MN_REAL_TEST_ROOT 指向已保留实例");
    let relay = real_relay_origin();
    let store = DevIdentityStore;
    let a_path = root.join("a").join("vault.sqlite3");
    let b_path = root.join("b").join("vault.sqlite3");
    let a_vault = Vault::open(&a_path).expect("打开 A 库失败");
    let b_vault = Vault::open(&b_path).expect("打开 B 库失败");
    let a_id = store.load(&a_path).expect("读取 A 身份失败");
    let b_id = store.load(&b_path).expect("读取 B 身份失败");
    let base = RelayContext::from_mode(RelayMode::RemoteTls, &relay, DEFAULT_TRANSPORT_TIMEOUTS)
        .expect("构造 remote_tls context 失败")
        .with_api_version(RelayApiVersion::V2);

    // 新设备 C 只用于被吊销；A/B 保持可用。
    let c_path = root.join("c").join("vault.sqlite3");
    let c_id = join_new_device(&base, &a_vault, &a_id, &c_path);
    let c_vault = Vault::open(&c_path).expect("打开 C 库失败");

    // B 预热跨轮缓存：第二轮必须命中 token 缓存。
    let token_cache = Arc::new(RelayTokenCache::default());
    let control_cache = Arc::new(RelayControlCache::default());
    let cached = base
        .clone()
        .with_token_cache(Arc::clone(&token_cache))
        .with_control_cache(Arc::clone(&control_cache));
    DevLocal::sync_once(&cached, &b_vault, &b_id).expect("B 预热同步失败");
    let hits_before = token_cache.hits();
    DevLocal::sync_once(&cached, &b_vault, &b_id).expect("B 缓存轮同步失败");
    assert!(
        token_cache.hits() > hits_before,
        "第二轮必须复用跨轮 token 缓存（命中数 {hits_before} → {}）",
        token_cache.hits()
    );

    // A 吊销 C：auth_rev 前进，全 vault 的旧 token 立即失效。
    let revoked =
        DevLocal::revoke_device(&base, &a_vault, &a_id, c_id.device_id).expect("A 吊销 C 失败");
    assert!(revoked.outcome.changed, "首次吊销必须改变状态");
    assert_eq!(
        revoked
            .members
            .iter()
            .find(|member| member.device_id == c_id.device_id)
            .map(|member| member.status),
        Some(MemberStatus::Revoked),
        "吊销后 C 必须显示 Revoked"
    );

    // C 的下一轮必须显式失败（不是静默卡死、也不是可重试错误）。
    let error = DevLocal::sync_once(&base, &c_vault, &c_id).expect_err("被吊销的 C 必须同步失败");
    match &error {
        SyncError::RelayApi {
            code, retryable, ..
        } => {
            assert_eq!(code, "REVOKED", "C 的错误码必须是 REVOKED：{error}");
            assert!(!retryable, "吊销是永久拒绝，不应标记为可重试");
        }
        other => panic!("C 必须得到 REVOKED，而不是 {other:?}"),
    }
    assert!(!error.is_retryable(), "被吊销设备的失败不可重试：{error}");

    // B 带着旧 token 发起下一轮：403 REVOKED → 清缓存重认证一次 → 恢复。
    let hits_before_recovery = token_cache.hits();
    DevLocal::sync_once(&cached, &b_vault, &b_id).expect("B 必须清缓存重认证后恢复同步");
    assert!(
        token_cache.hits() > hits_before_recovery,
        "B 恢复轮必须先安装缓存里的旧 token（命中数应增加），才算真正走到 403 → 重认证"
    );
    let hits_after_recovery = token_cache.hits();
    DevLocal::sync_once(&cached, &b_vault, &b_id).expect("B 重认证后的下一轮同步失败");
    assert!(
        token_cache.hits() > hits_after_recovery,
        "重认证后的新 token 必须写回缓存并在下一轮再次命中"
    );

    // 权威成员视图：C 是 Revoked；A 继续同步正常。
    let members = DevLocal::members(&base, &b_vault, &b_id).expect("B 读成员视图失败");
    assert_eq!(
        members
            .iter()
            .find(|member| member.device_id == c_id.device_id)
            .map(|member| member.status),
        Some(MemberStatus::Revoked),
        "B 的权威成员视图必须把 C 标为 Revoked"
    );
    DevLocal::sync_once(&base, &a_vault, &a_id).expect("A 吊销后必须继续正常同步");
    eprintln!(
        "[real-tls] revocation/reauth OK C={} revoked_auth_rev={}",
        menghunote_sync::ids::hex_of(&c_id.device_id),
        revoked.outcome.auth_rev
    );
}

/// 轮换交接文件路径（与 `dev-identity.bin` 同目录、不同文件；用完即删）。
fn identity_handoff_path(store_path: &Path) -> PathBuf {
    store_path.with_file_name(format!(".dev-identity.handoff.{}", std::process::id()))
}

/// 库级轮换入口的 `identity_path` 是**裸 `protect()` 字节**，不是 MNID 外层：
/// 这里按 app 的 `LibraryIdentityHandoff` 同格式准备交接文件。
fn prepare_identity_handoff(store_path: &Path, identity: &LocalIdentityV1) -> PathBuf {
    let blob = identity.protect().expect("封装身份失败（交接文件）");
    let path = identity_handoff_path(store_path);
    std::fs::write(&path, &blob).expect("写身份交接文件失败");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .expect("设置交接身份文件权限失败");
    }
    path
}

fn read_promoted_identity(handoff: &Path, identity: &LocalIdentityV1) -> LocalIdentityV1 {
    let blob = std::fs::read(handoff).expect("读轮换后身份交接文件失败");
    LocalIdentityV1::unprotect(&blob, &identity.vault_id, &identity.device_id)
        .expect("解封轮换后身份失败")
}

/// 真实 TLS 下的密钥轮换（epoch 切换）与继续同步：
///
/// A 发起轮换（把此前 status-only 已吊销的设备写进 `revoke[]`），B apply 新 epoch；
/// 双方把新身份写回受保护身份文件后，在新 epoch 下继续写/同步/读，确认真实 relay 上
/// 的认证、grant、基线合并与重拉都成立。
#[test]
#[ignore = "需要已保留的真实 TLS 实例（MN_REAL_TEST_ROOT）"]
fn real_tls_rotation_switches_epoch_and_keeps_sync_alive() {
    ensure_test_user_key();
    let root = std::env::var_os("MN_REAL_TEST_ROOT")
        .map(PathBuf::from)
        .expect("必须设置 MN_REAL_TEST_ROOT 指向已保留实例");
    let relay = real_relay_origin();
    let store = DevIdentityStore;
    let a_path = root.join("a").join("vault.sqlite3");
    let b_path = root.join("b").join("vault.sqlite3");
    let a_vault = Vault::open(&a_path).expect("打开 A 库失败");
    let b_vault = Vault::open(&b_path).expect("打开 B 库失败");
    let a_store_path = DevIdentityStore::path_for(&a_path);
    let b_store_path = DevIdentityStore::path_for(&b_path);
    let mut a_id = store.load(&a_path).expect("读取 A 身份失败");
    let mut b_id = store.load(&b_path).expect("读取 B 身份失败");
    let base = RelayContext::from_mode(RelayMode::RemoteTls, &relay, DEFAULT_TRANSPORT_TIMEOUTS)
        .expect("构造 remote_tls context 失败")
        .with_api_version(RelayApiVersion::V2);

    // 之前被独立吊销的设备也写进轮换 revoke[]：让签名事实覆盖 status-only 撤销。
    let revoked: Vec<_> = DevLocal::members(&base, &a_vault, &a_id)
        .expect("A 读成员视图失败")
        .into_iter()
        .filter(|member| member.status == MemberStatus::Revoked)
        .map(|member| member.device_id)
        .collect();

    let from_epoch = a_id.current_epoch;
    let a_handoff = prepare_identity_handoff(&a_store_path, &a_id);
    let outcome = DevLocal::rotate(&base, &a_vault, &a_handoff, &mut a_id, &revoked, None)
        .expect("A 轮换失败");
    assert_eq!(outcome.from_epoch, from_epoch, "轮换起点 epoch 不符");
    assert_eq!(outcome.to_epoch, from_epoch + 1, "轮换必须推进一个 epoch");
    assert!(
        outcome.grants >= 2,
        "A/B 都应收到 grant：{}",
        outcome.grants
    );
    let promoted = read_promoted_identity(&a_handoff, &a_id);
    store
        .replace_protected(&a_store_path, &promoted)
        .expect("A 新身份写回失败");
    let _ = std::fs::remove_file(&a_handoff);
    let a_id = store.load(&a_path).expect("重新加载 A 身份失败");
    assert_eq!(
        a_id.current_epoch, outcome.to_epoch,
        "A 身份未推广到新 epoch"
    );

    let b_handoff = prepare_identity_handoff(&b_store_path, &b_id);
    let applied = DevLocal::apply_latest_epoch(&base, &b_vault, &b_handoff, &mut b_id)
        .expect("B apply 新 epoch 失败");
    let applied_to = match applied {
        ApplyOutcome::Applied { to_epoch, .. } => to_epoch,
        other => panic!("B 必须应用到新 epoch，实际 {other:?}"),
    };
    assert_eq!(applied_to, outcome.to_epoch);
    let promoted = read_promoted_identity(&b_handoff, &b_id);
    store
        .replace_protected(&b_store_path, &promoted)
        .expect("B 新身份写回失败");
    let _ = std::fs::remove_file(&b_handoff);
    let b_id = store.load(&b_path).expect("重新加载 B 身份失败");
    assert_eq!(
        b_id.current_epoch, outcome.to_epoch,
        "B 身份未推广到新 epoch"
    );

    // 新 epoch 下继续写读：A 写一篇笔记 → 同步 → B 拉取并读到。
    let title = format!("rotation-{}", SystemClock.now_secs());
    seed_note(
        &a_vault,
        a_id.loro_peer_id(),
        a_id.current_epoch,
        &title,
        "rotation line",
    );
    DevLocal::sync_once(&base, &a_vault, &a_id).expect("A 新 epoch 推送失败");
    DevLocal::sync_once(&base, &b_vault, &b_id).expect("B 新 epoch 拉取失败");
    let tree = list_tree(&b_vault).expect("B 结构树失败");
    let entry = tree
        .iter()
        .find(|entry| entry.title == title)
        .expect("B 必须看到新 epoch 笔记");
    let doc_id = entry.body_doc_id.as_deref().expect("笔记必须有正文 id");
    assert!(body_text(&b_vault, doc_id, b_id.loro_peer_id()).contains("rotation line"));
    eprintln!(
        "[real-tls] rotation OK epoch {}->{} revoked={} grants={}",
        from_epoch,
        outcome.to_epoch,
        outcome.revoked.len(),
        outcome.grants
    );
}

/// 追加正文一行并同事务写一条出站同步意图（与既有 e2e 夹具同形）。
fn append_body(vault: &Vault, doc_id: &str, peer: u64, epoch: u64, suffix: &str) {
    let (doc, head) = load_body_doc(vault, doc_id, peer, None).expect("加载正文失败");
    let pos = doc.scalar_len();
    doc.insert_scalars(pos, suffix).expect("追加正文失败");
    commit_body(vault, doc_id, peer, epoch, &doc, &head, "real-tls-append");
}

fn commit_body(
    vault: &Vault,
    doc_id: &str,
    peer: u64,
    epoch: u64,
    doc: &BodyDoc,
    head: &HeadState,
    batch: &str,
) {
    let base = head.version_vector().expect("解码 head VV 失败");
    let update = doc.pending_update(&base).expect("导出增量失败");
    let seq = head.head_seq.saturating_add(1);
    let intent = local_sync_intent(doc_id, seq, batch, SyncContext::new(peer, epoch))
        .expect("派生 sync intent 失败");
    append_updates_with_sync_intents(
        vault,
        doc_id,
        head.head_seq,
        &[UpdateRecord::new(intent.batch_id.clone(), update)],
        &[intent],
    )
    .expect("A 事务写入正文 + intent 失败");
}

/// 真实 TLS 下的 keep-alive 空闲淘汰：同一 `SharedTransportPool` 连续两轮应复用连接；
/// 空闲超过 25s 后下一轮必须丢弃旧连接、新建连接并同步成功（不会打到一个已被中间
/// 设备悄悄关掉的连接上）。
///
/// 需要真实等待 26s（这是场景本身，不是用 sleep 等异步收敛）。
#[test]
#[ignore = "需要已保留的真实 TLS 实例（MN_REAL_TEST_ROOT）；含 26s 真实空闲等待"]
fn real_tls_idle_connection_is_evicted_after_25s() {
    ensure_test_user_key();
    let root = std::env::var_os("MN_REAL_TEST_ROOT")
        .map(PathBuf::from)
        .expect("必须设置 MN_REAL_TEST_ROOT 指向已保留实例");
    let relay = real_relay_origin();
    let store = DevIdentityStore;
    let a_path = root.join("a").join("vault.sqlite3");
    let a_vault = Vault::open(&a_path).expect("打开 A 库失败");
    let a_id = store.load(&a_path).expect("读取 A 身份失败");
    let base = RelayContext::from_mode(RelayMode::RemoteTls, &relay, DEFAULT_TRANSPORT_TIMEOUTS)
        .expect("构造 remote_tls context 失败")
        .with_api_version(RelayApiVersion::V2);
    let token_cache = Arc::new(RelayTokenCache::default());
    let control_cache = Arc::new(RelayControlCache::default());
    let context = base
        .clone()
        .with_transport_pool(base.new_transport_pool())
        .with_token_cache(Arc::clone(&token_cache))
        .with_control_cache(Arc::clone(&control_cache));

    DevLocal::sync_once(&context, &a_vault, &a_id).expect("A 预热同步失败");
    let before_reuse = tls_handshake_count();
    DevLocal::sync_once(&context, &a_vault, &a_id).expect("A 复用连接同步失败");
    let reuse_delta = tls_handshake_count().saturating_sub(before_reuse);

    std::thread::sleep(std::time::Duration::from_secs(26));
    let before_idle = tls_handshake_count();
    DevLocal::sync_once(&context, &a_vault, &a_id).expect("A 空闲 26s 后同步失败");
    let idle_delta = tls_handshake_count().saturating_sub(before_idle);
    assert!(
        idle_delta >= 1,
        "空闲超过 25s 后必须丢弃旧连接并新建连接（至少 1 次握手，实际 {idle_delta}）"
    );
    assert!(
        token_cache.hits() >= 2,
        "空闲前后 token 缓存应跨轮复用：token={}（control={}）",
        token_cache.hits(),
        control_cache.hits()
    );
    eprintln!(
        "[real-tls] idle OK reuse_handshakes={reuse_delta} idle_handshakes={idle_delta} token_hits={} control_hits={}",
        token_cache.hits(),
        control_cache.hits()
    );
}

/// 真实 TLS 连续同步 soak（SYNC-02 收尾）：A/B 交替写同一篇正文并互相同步，
/// 每轮断言读端能看到新行；默认 120 秒，可用 `MN_REAL_SOAK_SECS` 调长
/// （设为 >600 可覆盖 token 自然过期后的重认证）。
#[test]
#[ignore = "需要已保留的真实 TLS 实例（MN_REAL_TEST_ROOT）；按 MN_REAL_SOAK_SECS 运行（默认 120s）"]
fn real_tls_soak_round_trip() {
    ensure_test_user_key();
    let root = std::env::var_os("MN_REAL_TEST_ROOT")
        .map(PathBuf::from)
        .expect("必须设置 MN_REAL_TEST_ROOT 指向已保留实例");
    let relay = real_relay_origin();
    let soak_secs: u64 = std::env::var("MN_REAL_SOAK_SECS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(120)
        .max(5);
    let store = DevIdentityStore;
    let a_path = root.join("a").join("vault.sqlite3");
    let b_path = root.join("b").join("vault.sqlite3");
    let a_vault = Vault::open(&a_path).expect("打开 A 库失败");
    let b_vault = Vault::open(&b_path).expect("打开 B 库失败");
    let a_id = store.load(&a_path).expect("读取 A 身份失败");
    let b_id = store.load(&b_path).expect("读取 B 身份失败");
    let base = RelayContext::from_mode(RelayMode::RemoteTls, &relay, DEFAULT_TRANSPORT_TIMEOUTS)
        .expect("构造 remote_tls context 失败")
        .with_api_version(RelayApiVersion::V2);
    let pool = base.new_transport_pool();
    let a_token = Arc::new(RelayTokenCache::default());
    let b_token = Arc::new(RelayTokenCache::default());
    let a_control = Arc::new(RelayControlCache::default());
    let b_control = Arc::new(RelayControlCache::default());
    let a_ctx = base
        .clone()
        .with_transport_pool(pool.clone())
        .with_token_cache(Arc::clone(&a_token))
        .with_control_cache(Arc::clone(&a_control));
    let b_ctx = base
        .clone()
        .with_transport_pool(pool)
        .with_token_cache(Arc::clone(&b_token))
        .with_control_cache(Arc::clone(&b_control));

    let title = "real-tls-soak";
    let existing = list_tree(&a_vault)
        .expect("A 结构树失败")
        .into_iter()
        .find(|entry| entry.title == title)
        .and_then(|entry| entry.body_doc_id);
    let doc_id = match existing {
        Some(doc_id) => doc_id,
        None => {
            let doc_id = seed_note(
                &a_vault,
                a_id.loro_peer_id(),
                a_id.current_epoch,
                title,
                "soak start\n",
            );
            DevLocal::sync_once(&a_ctx, &a_vault, &a_id).expect("A 预热 soak 笔记失败");
            DevLocal::sync_once(&b_ctx, &b_vault, &b_id).expect("B 拉取 soak 笔记失败");
            doc_id
        }
    };

    let started = std::time::Instant::now();
    let mut rounds = 0_u64;
    while started.elapsed().as_secs() < soak_secs {
        rounds += 1;
        let line = format!("soak-round-{rounds}\n");
        if rounds % 2 == 1 {
            append_body(
                &a_vault,
                &doc_id,
                a_id.loro_peer_id(),
                a_id.current_epoch,
                &line,
            );
            DevLocal::sync_once(&a_ctx, &a_vault, &a_id).expect("A 写端同步失败");
            DevLocal::sync_once(&b_ctx, &b_vault, &b_id).expect("B 读端同步失败");
            let text = body_text(&b_vault, &doc_id, b_id.loro_peer_id());
            assert!(text.contains(&line), "第 {rounds} 轮 B 未看到 A 写入");
        } else {
            append_body(
                &b_vault,
                &doc_id,
                b_id.loro_peer_id(),
                b_id.current_epoch,
                &line,
            );
            DevLocal::sync_once(&b_ctx, &b_vault, &b_id).expect("B 写端同步失败");
            DevLocal::sync_once(&a_ctx, &a_vault, &a_id).expect("A 读端同步失败");
            let text = body_text(&a_vault, &doc_id, a_id.loro_peer_id());
            assert!(text.contains(&line), "第 {rounds} 轮 A 未看到 B 写入");
        }
        if started.elapsed().as_secs() < soak_secs {
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    }
    eprintln!(
        "[real-tls] soak OK rounds={rounds} elapsed={}s a_token_hits={} b_token_hits={} a_control_hits={} b_control_hits={}",
        started.elapsed().as_secs(),
        a_token.hits(),
        b_token.hits(),
        a_control.hits(),
        b_control.hits()
    );
}
