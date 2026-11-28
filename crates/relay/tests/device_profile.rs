//! ADR 0028：`POST /vaults/{vault}/device-profiles` 的生产 `Ed25519Hook` 负例/重放回归。
//!
//! 与 `management_body` 同口径：真实管理私钥 + `Ed25519Hook`，不能只靠
//! `DevRelay` 的 permissive hook。

mod support;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use ed25519_dalek::{Signer, SigningKey};
use http_body_util::BodyExt;
use relay::api::{router, AppState};
use relay::verify::Ed25519Hook;
use relay::wire;
use support::*;
use tower::ServiceExt;

fn block<T>(f: impl FnOnce() -> T) -> T {
    tokio::task::block_in_place(f)
}

fn app_ed25519(fx: &Fixture) -> axum::Router {
    let state = AppState::new(fx.db.inner().clone(), fx.cfg.clone(), Arc::new(Ed25519Hook));
    router(state)
}

async fn call(app: &axum::Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes()
        .to_vec();
    (status, bytes)
}

fn post_cbor(uri: &str, token: &str, fields: wire::Fields) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, wire::CONTENT_TYPE)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(cbor_body(fields)))
        .expect("request")
}

fn profile_path(fx: &Fixture) -> String {
    format!(
        "/v1/vaults/{}/device-profiles",
        relay::ids::b64url_encode(&fx.vault_id)
    )
}

fn error_code(body: &[u8]) -> String {
    wire::text_field(&cbor_fields(body), 0).unwrap_or_default()
}

fn control_commits(fx: &Fixture) -> i64 {
    fx.db
        .read(|conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM control_commits WHERE vault_id = ?1",
                [fx.db.scope().as_slice()],
                |row| row.get(0),
            )?)
        })
        .expect("control_commits count")
}

/// 构造 `(profile 规范字节, 签名)`；`vault_id` 可显式传错以测跨 vault。
fn signed_profile(
    fx: &Fixture,
    target: relay::ids::Id16,
    name: &str,
    updated_at: u64,
    vault_id: relay::ids::Id16,
    signer: &SigningKey,
) -> (Vec<u8>, Vec<u8>) {
    let profile = relay::proto::DeviceProfileV1 {
        version: relay::proto::DeviceProfileV1::VERSION,
        vault_id,
        device_id: target,
        name: name.to_owned(),
        updated_at,
    };
    let bytes = profile.encode().expect("profile encode");
    let instance_id = fx.vault().instance_id;
    let input = relay::proto::device_profile_signing_input(&instance_id, &vault_id, &profile)
        .expect("signing input");
    let signature = signer.sign(&input).to_bytes().to_vec();
    (bytes, signature)
}

fn body_fields(
    profile: Vec<u8>,
    signature: Vec<u8>,
    request_id: relay::ids::Id16,
    expected_control_rev: u64,
) -> wire::Fields {
    body_fields_signer(profile, signature, request_id, expected_control_rev, 0)
}

fn body_fields_signer(
    profile: Vec<u8>,
    signature: Vec<u8>,
    request_id: relay::ids::Id16,
    expected_control_rev: u64,
    signer: u64,
) -> wire::Fields {
    vec![
        (0, wire::bytes(profile)),
        (1, wire::bytes(signature)),
        (2, wire::bytes(request_id)),
        (3, wire::uint(expected_control_rev)),
        (4, wire::uint(signer)),
    ]
}

fn signed_self_profile(
    fx: &Fixture,
    target: relay::ids::Id16,
    name: &str,
    updated_at: u64,
    signer: &SigningKey,
) -> (Vec<u8>, Vec<u8>) {
    let profile = relay::proto::DeviceProfileV1 {
        version: relay::proto::DeviceProfileV1::VERSION,
        vault_id: fx.vault_id,
        device_id: target,
        name: name.to_owned(),
        updated_at,
    };
    let bytes = profile.encode().expect("profile encode");
    let instance_id = fx.vault().instance_id;
    let input =
        relay::proto::device_profile_self_signing_input(&instance_id, &fx.vault_id, &profile)
            .expect("self signing input");
    (bytes, signer.sign(&input).to_bytes().to_vec())
}

fn control_format(fx: &Fixture) -> i64 {
    fx.db
        .read(|conn| {
            Ok(conn.query_row(
                "SELECT control_format FROM vaults WHERE vault_id = ?1",
                [fx.db.scope().as_slice()],
                |row| row.get(0),
            )?)
        })
        .expect("control_format")
}

fn rev_of(body: &[u8]) -> u64 {
    wire::uint_field(&cbor_fields(body), 0).expect("control rev")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_profile_requires_manager_signature() {
    let fx = block(|| Fixture::with_real_manager("profile-signature"));
    let app = app_ed25519(&fx);
    let token = block(|| fx.device_token());
    let vault = fx.vault();
    let before = block(|| control_commits(&fx));
    let (profile, signature) = block(|| {
        // 用**设备**私钥冒充管理签名。
        signed_profile(
            &fx,
            fx.device,
            "not-manager",
            vault.control_rev + 1,
            fx.vault_id,
            &fx.device_signing_key,
        )
    });
    let fields = body_fields(profile, signature, [0x11; 16], vault.control_rev);
    let (status, resp) = call(&app, post_cbor(&profile_path(&fx), &token, fields)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", error_code(&resp));
    assert_eq!(block(|| control_commits(&fx)), before, "验签失败不得追加");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_profile_rejects_non_active_target() {
    let fx = block(|| Fixture::with_real_manager("profile-target"));
    let app = app_ed25519(&fx);
    let token = block(|| fx.device_token());
    let vault = fx.vault();
    let manager = fx.manager_signing_key.as_ref().expect("manager key");
    let target = [0xEE; 16];
    let (profile, signature) =
        block(|| signed_profile(&fx, target, "ghost", 1_000, fx.vault_id, manager));
    let fields = body_fields(profile, signature, [0x12; 16], vault.control_rev);
    let (status, resp) = call(&app, post_cbor(&profile_path(&fx), &token, fields)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", error_code(&resp));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_profile_replay_is_idempotent_and_does_not_append() {
    let fx = block(|| Fixture::with_real_manager("profile-replay"));
    let app = app_ed25519(&fx);
    let token = block(|| fx.device_token());
    let vault = fx.vault();
    let before = block(|| control_commits(&fx));
    let manager = fx.manager_signing_key.as_ref().expect("manager key");
    let request_id = [0x21; 16];
    let (profile, signature) = block(|| {
        signed_profile(
            &fx,
            fx.device,
            "我的笔记本",
            1_700_000_000_000,
            fx.vault_id,
            manager,
        )
    });
    let fields = body_fields(profile, signature, request_id, vault.control_rev);
    let (status, resp) = call(&app, post_cbor(&profile_path(&fx), &token, fields.clone())).await;
    assert_eq!(status, StatusCode::OK, "{}", error_code(&resp));
    let rev = rev_of(&resp);
    assert_eq!(
        block(|| control_commits(&fx)),
        before + 1,
        "首次必须追加一条"
    );

    // control_rev 已推进、expected_control_rev 仍是旧值：幂等查询必须先于 CAS。
    let (status, replay) = call(&app, post_cbor(&profile_path(&fx), &token, fields)).await;
    assert_eq!(status, StatusCode::OK, "{}", error_code(&replay));
    assert_eq!(rev_of(&replay), rev, "重放必须原样返回原 rev");
    assert_eq!(block(|| control_commits(&fx)), before + 1, "重放不得追加");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_profile_same_request_id_different_body_conflicts() {
    let fx = block(|| Fixture::with_real_manager("profile-conflict"));
    let app = app_ed25519(&fx);
    let token = block(|| fx.device_token());
    let vault = fx.vault();
    let manager = fx.manager_signing_key.as_ref().expect("manager key");
    let request_id = [0x31; 16];
    let (profile, signature) =
        block(|| signed_profile(&fx, fx.device, "first", 1_000, fx.vault_id, manager));
    let (status, resp) = call(
        &app,
        post_cbor(
            &profile_path(&fx),
            &token,
            body_fields(profile, signature, request_id, vault.control_rev),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", error_code(&resp));

    let (other_profile, other_signature) =
        block(|| signed_profile(&fx, fx.device, "second", 1_001, fx.vault_id, manager));
    let (status, resp) = call(
        &app,
        post_cbor(
            &profile_path(&fx),
            &token,
            body_fields(
                other_profile,
                other_signature,
                request_id,
                vault.control_rev,
            ),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{}", error_code(&resp));
    assert_eq!(error_code(&resp), "ID_CONFLICT");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_profile_rejects_non_increasing_updated_at() {
    let fx = block(|| Fixture::with_real_manager("profile-monotonic"));
    let app = app_ed25519(&fx);
    let token = block(|| fx.device_token());
    let vault = fx.vault();
    let manager = fx.manager_signing_key.as_ref().expect("manager key");
    let (profile, signature) =
        block(|| signed_profile(&fx, fx.device, "first", 1_000, fx.vault_id, manager));
    let (status, _) = call(
        &app,
        post_cbor(
            &profile_path(&fx),
            &token,
            body_fields(profile, signature, [0x41; 16], vault.control_rev),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // 新 request_id，但 updated_at 不前进 → relay 权威单调校验拒绝。
    let (profile, signature) =
        block(|| signed_profile(&fx, fx.device, "stale", 1_000, fx.vault_id, manager));
    let new_vault = block(|| fx.vault());
    let (status, resp) = call(
        &app,
        post_cbor(
            &profile_path(&fx),
            &token,
            body_fields(profile, signature, [0x42; 16], new_vault.control_rev),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{}", error_code(&resp));
    assert_eq!(error_code(&resp), "CAS_CONFLICT");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_profile_rejects_cross_vault_profile() {
    let fx = block(|| Fixture::with_real_manager("profile-cross-vault"));
    let app = app_ed25519(&fx);
    let token = block(|| fx.device_token());
    let vault = fx.vault();
    let manager = fx.manager_signing_key.as_ref().expect("manager key");
    let (profile, signature) = block(|| {
        // 签名对「另一个 vault」合法，但目标路径是当前 vault。
        signed_profile(&fx, fx.device, "cross", 1_000, [0xAA; 16], manager)
    });
    let fields = body_fields(profile, signature, [0x51; 16], vault.control_rev);
    let (status, resp) = call(&app, post_cbor(&profile_path(&fx), &token, fields)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{}", error_code(&resp));
    assert_eq!(error_code(&resp), "INVALID_REQUEST");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_self_profile_updates_own_name_without_manager_approval() {
    let fx = block(|| Fixture::with_real_manager("profile-self"));
    let app = app_ed25519(&fx);
    let token = block(|| fx.device_token());
    let vault = fx.vault();
    let (profile, signature) = block(|| {
        signed_self_profile(
            &fx,
            fx.device,
            "本机自签",
            1_700_000_000_000,
            &fx.device_signing_key,
        )
    });
    let fields = body_fields_signer(profile, signature, [0x61; 16], vault.control_rev, 1);
    let (status, resp) = call(&app, post_cbor(&profile_path(&fx), &token, fields)).await;
    assert_eq!(status, StatusCode::OK, "{}", error_code(&resp));
    assert_eq!(block(|| control_format(&fx)), 3, "设备自签必须推进到格式 3");
    let name: Option<String> = fx
        .db
        .read(|conn| {
            Ok(conn.query_row(
                "SELECT display_name FROM devices WHERE device_id = ?1",
                [fx.device.as_slice()],
                |row| row.get(0),
            )?)
        })
        .expect("display_name");
    assert_eq!(name.as_deref(), Some("本机自签"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_self_profile_cannot_rename_another_device() {
    let fx = block(|| Fixture::with_real_manager("profile-self-other"));
    let app = app_ed25519(&fx);
    let token = block(|| fx.device_token());
    let vault = fx.vault();
    let target = [0xEE; 16];
    let (profile, signature) =
        block(|| signed_self_profile(&fx, target, "别人的名字", 1_000, &fx.device_signing_key));
    let fields = body_fields_signer(profile, signature, [0x62; 16], vault.control_rev, 1);
    let (status, resp) = call(&app, post_cbor(&profile_path(&fx), &token, fields)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", error_code(&resp));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_self_profile_rejects_manager_signature() {
    let fx = block(|| Fixture::with_real_manager("profile-self-manager-sig"));
    let app = app_ed25519(&fx);
    let token = block(|| fx.device_token());
    let vault = fx.vault();
    let manager = fx.manager_signing_key.as_ref().expect("manager key");
    let (profile, signature) = block(|| {
        // 用管理私钥签，但 signer=1：relay 必须用设备公钥验签并拒绝。
        signed_self_profile(&fx, fx.device, "冒充自签", 1_000, manager)
    });
    let fields = body_fields_signer(profile, signature, [0x63; 16], vault.control_rev, 1);
    let (status, resp) = call(&app, post_cbor(&profile_path(&fx), &token, fields)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", error_code(&resp));
}
