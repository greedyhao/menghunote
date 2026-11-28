//! 临时真实 TLS 验收：消费用户提供的 `mn-pair://create` 票据，走
//! create → publish → invite → join → 双向同步。链接只从环境变量读，不打印。
#![cfg(feature = "dev-sync")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use menghunote_app::dev_sync::DevIdentityStore;
use menghunote_storage::{
    append_updates_with_sync_intents, list_tree, load_body_doc, local_sync_intent, StructureWriter,
    SyncContext, UpdateRecord, Vault,
};
use menghunote_sync::api_version::RelayApiVersion;
use menghunote_sync::create_link::CreateLink;
use menghunote_sync::dev_local::DevLocal;
use menghunote_sync::http_relay::{Clock, RelayControlCache, SystemClock};
use menghunote_sync::http_transport::{tls_handshake_count, DEFAULT_TRANSPORT_TIMEOUTS};
use menghunote_sync::invite_link::{
    approve_pending_device, create_invite_link, InviteFinish, InviteJoin, InviteLinkTarget,
};
use menghunote_sync::relay_context::RelayContext;
use menghunote_sync::remote_init::create_vault_with_ticket;

fn ensure_test_user_key() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        // 持久实例必须复用同一把用户主键；`MN_REAL_XDG` 指向已存在的
        // `target/tmp/real-tls-xdg-*`。缺省按进程建新目录（一次性创建场景）。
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

/// 持久测试目录：不自动删除，供后续继续使用。
///
/// 默认 `target/tmp/real-tls-manual-<unix秒>`；可用 `MN_REAL_TEST_ROOT` 指定
/// 绝对路径（必须尚不存在，避免复用旧身份/恢复码导致混淆）。
fn test_root() -> PathBuf {
    let root = std::env::var_os("MN_REAL_TEST_ROOT").map_or_else(
        || {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("系统时钟早于 UNIX_EPOCH")
                .as_secs();
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("real-tls-manual-{stamp}"))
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
    let relay = std::env::var("MN_REAL_RELAY")
        .unwrap_or_else(|_| "https://zh-menghu-relay.odn.cc".to_owned());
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
    assert_eq!(first.len(), 2);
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
    let relay = std::env::var("MN_REAL_RELAY")
        .unwrap_or_else(|_| "https://zh-menghu-relay.odn.cc".to_owned());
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
