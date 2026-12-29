mod api;
mod auth;
mod camera_queue;
mod e2ee;
mod event_watcher;
mod ipc;
mod mdns;
mod photos;
mod power;
mod relay;
mod store;
mod telemetry;
mod tls;
mod win_security;
mod win_service;

use anyhow::Result;
use api::{build_router, ApiGuards, AppState, ServiceFlags};
use camera_queue::CameraQueue;
use e2ee::E2eeIdentity;
use ipc::{build_ipc_router, create_helper_token, IpcState, DEFAULT_IPC_PORT};
use mdns::MdnsController;
use photos::{PhotoStore, DEFAULT_RETENTION_DAYS};
use power::PowerManager;
use relay::RelayManager;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use store::Store;
use telemetry::TelemetryHub;
use tls::TlsIdentity;
use tokio::sync::Notify;
use tracing::{info, warn};

fn default_data_dir() -> PathBuf {
    if let Ok(program_data) = std::env::var("PROGRAMDATA") {
        let candidate = PathBuf::from(program_data).join("LaptopControl");
        if std::fs::create_dir_all(&candidate).is_ok() {
            return candidate;
        }
    }
    PathBuf::from("data")
}

fn laptop_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows-Laptop".to_string())
}

fn main() -> Result<()> {
    // Restrict DLL loading strictly to System32 at process entry (`SEC-10`).
    win_security::enable_dll_search_hardening();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "agent_service=info".into()),
        )
        .init();

    let is_service = std::env::args().any(|a| a == "--service");
    if is_service {
        #[cfg(target_os = "windows")]
        return win_service::imp::run_as_service();
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(run_server(false))
}

pub(crate) async fn run_server(enforce_dacl: bool) -> Result<()> {
    // Ensure rustls uses the configured ring crypto provider.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let name = laptop_name();
    let data_dir = default_data_dir();
    std::fs::create_dir_all(&data_dir)?;

    // Tighten DATA_DIR DACL before opening/creating secrets (`SEC-04`).
    if let Err(err) = win_security::harden_data_dir_dacl(&data_dir) {
        if enforce_dacl {
            return Err(err);
        }
        warn!("Could not tighten DATA_DIR DACL (non-service mode): {err}");
    }

    let tls_identity = TlsIdentity::load_or_create(&data_dir, &name)?;
    let e2ee = E2eeIdentity::load_or_create(&data_dir)?;
    let db_path = data_dir.join("laptopcontrol.db");
    let store = Store::open(&db_path)?;
    let saved_settings = store.load_settings().unwrap_or_default();
    let photos = PhotoStore::open(&data_dir, &db_path)?;
    if let Ok(pruned) = photos.prune_older_than_days(DEFAULT_RETENTION_DAYS) {
        if pruned > 0 {
            info!("Pruned {pruned} expired encrypted photos");
        }
    }
    let _ = store.prune_activity_log();

    // Skip generating a pairing token if a device is already paired, and NEVER log tokens (`SEC-16`).
    match store.has_active_device() {
        Ok(false) => match store.create_pairing_token() {
            Ok((_tok, expires_at)) => {
                info!("Generated initial one-time pairing token (redacted; expires {expires_at})");
            }
            Err(err) => warn!("Failed to generate initial pairing token: {err}"),
        },
        Ok(true) => {
            info!("Device already paired — skipping startup pairing token generation");
        }
        Err(err) => {
            return Err(err);
        }
    }

    let helper_token = create_helper_token(&data_dir, enforce_dacl)?;

    let port: u16 = std::env::var("LAPTOPCONTROL_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8443);
    let ipc_port: u16 = std::env::var("LAPTOPCONTROL_IPC_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_IPC_PORT);

    info!("Leash service starting for {name}");
    info!("Data directory: {}", data_dir.display());
    info!("TLS certificate SHA-256: {}", tls_identity.fingerprint_sha256);

    let dry_run = std::env::var("LAPTOPCONTROL_DRY_RUN")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let telemetry = TelemetryHub::start();
    let camera_queue = CameraQueue::new();
    let flags = ServiceFlags::with_mdns(
        saved_settings.paused,
        saved_settings.camera_enabled,
        saved_settings.mdns_enabled,
    );
    event_watcher::spawn_failed_logon_watcher(
        store.clone(),
        camera_queue.clone(),
        flags.camera_enabled.clone(),
        flags.paused.clone(),
    );

    // Periodic daily retention pruning + activity log quota (`SEC-25`).
    let prune_photos = photos.clone();
    let prune_store = store.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(86_400));
        interval.tick().await;
        loop {
            interval.tick().await;
            if let Ok(n) = prune_photos.prune_older_than_days(DEFAULT_RETENTION_DAYS) {
                if n > 0 {
                    info!("Daily prune removed {n} expired/over-quota encrypted photos");
                }
            }
            let _ = prune_store.prune_activity_log();
        }
    });

    let mdns = MdnsController::new(name.clone(), port, tls_identity.fingerprint_sha256.clone());
    mdns.set_active(saved_settings.mdns_enabled && !saved_settings.paused);

    let rustls_config = tls_identity.to_rustls_config().await?;
    let power = PowerManager::with_paused(dry_run, flags.paused.clone());
    let state = AppState {
        laptop_name: name,
        cert_fingerprint: tls_identity.fingerprint_sha256,
        store,
        power,
        telemetry: telemetry.clone(),
        photos,
        camera_queue,
        flags,
        last_connection_type: Arc::new(Mutex::new("unknown".to_string())),
        e2ee: e2ee.clone(),
        disconnect_live: Arc::new(Notify::new()),
        active_live_ws: Arc::new(AtomicUsize::new(0)),
        mdns: Some(mdns),
        photo_retention_days: DEFAULT_RETENTION_DAYS,
        wrong_password_alerts: Arc::new(AtomicBool::new(true)),
        guards: ApiGuards::default(),
    };
    let app = build_router(state.clone());
    let relay_mgr = RelayManager::new(data_dir.clone(), app.clone(), telemetry, e2ee);

    // Spawn authenticated loopback-only IPC server for agent-helper.
    let ipc_app = build_ipc_router(IpcState::new(
        state,
        helper_token.to_string(),
        port,
        ipc_port,
        Some(relay_mgr),
    ));
    let ipc_addr = SocketAddr::from(([127, 0, 0, 1], ipc_port));
    info!("Loopback IPC listening on http://{ipc_addr}");
    tokio::spawn(async move {
        match tokio::net::TcpListener::bind(ipc_addr).await {
            Ok(listener) => {
                if let Err(err) = axum::serve(listener, ipc_app).await {
                    warn!("loopback IPC server exited with error: {err}");
                }
            }
            Err(err) => warn!("failed to bind loopback IPC on {ipc_addr}: {err}"),
        }
    });

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    info!("Listening on https://{addr}");

    let res = axum_server::bind_rustls(addr, rustls_config)
        .serve(app.into_make_service_with_connect_info::<SocketAddr>())
        .await;
    win_security::remove_helper_token(&data_dir);
    res?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    use chrono::Utc;
    use http_body_util::BodyExt;
    use p256::ecdsa::{signature::Signer, DerSignature, SigningKey};
    use p256::pkcs8::{DecodePublicKey, EncodePublicKey};
    use tower::ServiceExt;

    const VALID_JPEG: &[u8] = b"\xFF\xD8\xFF\xE0FAKE_JPEG_HEADER_SECRET_IMAGE_BYTES";

    fn test_state() -> (AppState, String) {
        let store = Store::open_in_memory().unwrap();
        let (token, _) = store.create_pairing_token().unwrap();
        let tmp_dir = std::env::temp_dir().join(format!("lc-test-{}", rand::random::<u64>()));
        let photos = PhotoStore::open_temp(&tmp_dir).unwrap();
        let flags = ServiceFlags::new(false, true);
        let state = AppState {
            laptop_name: "TestLaptop".to_string(),
            cert_fingerprint: "AA:BB:CC:DD:EE:FF".to_string(),
            store,
            power: PowerManager::with_paused(true, flags.paused.clone()),
            telemetry: TelemetryHub::start(),
            photos,
            camera_queue: CameraQueue::new(),
            flags,
            last_connection_type: Arc::new(Mutex::new("unknown".to_string())),
            e2ee: E2eeIdentity::ephemeral_for_test(),
            disconnect_live: Arc::new(Notify::new()),
            active_live_ws: Arc::new(AtomicUsize::new(0)),
            mdns: None,
            photo_retention_days: DEFAULT_RETENTION_DAYS,
            wrong_password_alerts: Arc::new(AtomicBool::new(true)),
            guards: ApiGuards::default(),
        };
        (state, token)
    }

    fn make_keypair() -> (SigningKey, String) {
        let signing = SigningKey::random(&mut rand::thread_rng());
        let spki = signing.verifying_key().to_public_key_der().unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(spki.as_bytes());
        (signing, b64)
    }

    fn sign_request(
        signing: &SigningKey,
        device_id: &str,
        method: &str,
        path: &str,
        timestamp: i64,
        nonce: &str,
        body: &[u8],
    ) -> Request<Body> {
        let ts_str = timestamp.to_string();
        let payload = auth::canonical_payload(method, path, &ts_str, nonce, body);
        let sig: DerSignature = signing.sign(&payload);
        let sig_b64 = base64::engine::general_purpose::STANDARD.encode(sig.as_bytes());

        Request::builder()
            .method(method)
            .uri(path)
            .header("x-device-id", device_id)
            .header("x-timestamp", ts_str)
            .header("x-nonce", nonce)
            .header("x-signature", sig_b64)
            .body(Body::from(body.to_vec()))
            .unwrap()
    }

    fn ipc_req(method: &str, uri: &str, token: &str, unlock: Option<&str>, body: Vec<u8>) -> Request<Body> {
        let mut b = Request::builder()
            .method(method)
            .uri(uri)
            .header("host", "127.0.0.1:8444")
            .header("x-helper-token", token)
            .header("content-type", "application/json");
        if let Some(u) = unlock {
            b = b.header("x-unlock-token", u);
        }
        b.body(Body::from(body)).unwrap()
    }

    #[tokio::test]
    async fn unpaired_phone_is_rejected() {
        let (state, _) = test_state();
        let app = build_router(state);
        let (signing, _) = make_keypair();
        let req = sign_request(
            &signing,
            "unknown-phone",
            "GET",
            "/status",
            Utc::now().timestamp(),
            "n1",
            b"",
        );
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(resp.headers().get("x-content-type-options").unwrap(), "nosniff");
        assert_eq!(resp.headers().get("cache-control").unwrap(), "no-store");
    }

    #[tokio::test]
    async fn pair_once_sign_status_block_replay_and_revoked() {
        let (state, token) = test_state();
        let store = state.store.clone();
        let app = build_router(state);
        let (signing, pub_b64) = make_keypair();

        // 1. Pair with valid one-time token (LAN direct returns telemetry_key)
        let pair_body = serde_json::json!({
            "token": token,
            "device_id": "phone-1",
            "device_name": "RMX3710",
            "public_key_spki_b64": pub_b64
        })
        .to_string();
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/pair")
                    .header("content-type", "application/json")
                    .body(Body::from(pair_body.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let pair_json: serde_json::Value =
            serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let tkey = pair_json["telemetry_key"].as_str().unwrap();
        assert_eq!(URL_SAFE_NO_PAD.decode(tkey).unwrap().len(), 32);

        // 2. Second pairing attempt fails with 409 ALREADY_PAIRED
        let (fresh_token, _) = store.create_pairing_token().unwrap();
        let second_body = serde_json::json!({
            "token": fresh_token,
            "device_id": "phone-2",
            "device_name": "Pixel 9",
            "public_key_spki_b64": pub_b64
        })
        .to_string();
        let resp2 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/pair")
                    .header("content-type", "application/json")
                    .body(Body::from(second_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp2.status(), StatusCode::CONFLICT);

        // 3. Valid signed GET /status succeeds and includes read-only settings (SEC-47)
        let now = Utc::now().timestamp();
        let resp_ok = app
            .clone()
            .oneshot(sign_request(&signing, "phone-1", "GET", "/status", now, "nonce-abc", b""))
            .await
            .unwrap();
        assert_eq!(resp_ok.status(), StatusCode::OK);
        let status_json: serde_json::Value =
            serde_json::from_slice(&resp_ok.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(status_json["photo_retention_days"], 14);
        assert_eq!(status_json["wrong_password_alerts"], true);

        // 4. Query string rejected (SEC-41)
        let resp_qs = app
            .clone()
            .oneshot(sign_request(&signing, "phone-1", "GET", "/status?x=1", now, "nonce-qs", b""))
            .await
            .unwrap();
        assert_eq!(resp_qs.status(), StatusCode::BAD_REQUEST);

        // 5. Replaying same nonce rejected
        let resp_replay = app
            .clone()
            .oneshot(sign_request(&signing, "phone-1", "GET", "/status", now, "nonce-abc", b""))
            .await
            .unwrap();
        assert_eq!(resp_replay.status(), StatusCode::UNAUTHORIZED);

        // 6. Expired timestamp rejected
        let resp_old = app
            .clone()
            .oneshot(sign_request(&signing, "phone-1", "GET", "/status", now - 120, "nonce-old", b""))
            .await
            .unwrap();
        assert_eq!(resp_old.status(), StatusCode::UNAUTHORIZED);

        // 7. Revoked phone rejected
        assert!(store.revoke_device("phone-1").unwrap());
        let resp_revoked = app
            .clone()
            .oneshot(sign_request(&signing, "phone-1", "GET", "/status", now, "nonce-rev", b""))
            .await
            .unwrap();
        assert_eq!(resp_revoked.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn relay_pair_requires_e2ee_and_e2ee_http_roundtrip_works() {
        let (state, token) = test_state();
        let e2ee_pub_b64 = state.e2ee.public_key_b64url().to_string();
        let app = build_router(state);
        let (signing, pub_b64) = make_keypair();

        let pair_plain = serde_json::json!({
            "token": token,
            "device_id": "phone-e2ee",
            "device_name": "Pixel",
            "public_key_spki_b64": pub_b64
        })
        .to_string();

        // 1. Plaintext POST /pair via relay (ViaRelay(true)) MUST be rejected 403 E2EE_REQUIRED
        let mut relay_plain_req = Request::builder()
            .method("POST")
            .uri("/pair")
            .header("content-type", "application/json")
            .body(Body::from(pair_plain.clone()))
            .unwrap();
        relay_plain_req.extensions_mut().insert(api::ViaRelay(true));
        let r_plain = app.clone().oneshot(relay_plain_req).await.unwrap();
        assert_eq!(r_plain.status(), StatusCode::FORBIDDEN);

        // 2. Spoofed x-via-relay header does NOT fool direct LAN request into cloud mode (SEC-17)
        let eph_priv = p256::SecretKey::random(&mut rand::thread_rng());
        let eph_pub_b64 = URL_SAFE_NO_PAD.encode(eph_priv.public_key().to_public_key_der().unwrap().as_bytes());
        let server_pub = p256::PublicKey::from_public_key_der(&URL_SAFE_NO_PAD.decode(&e2ee_pub_b64).unwrap()).unwrap();
        let client_keys = e2ee::derive_keys_from_pair(&eph_priv, &server_pub).unwrap();

        let req_env = e2ee::encrypt_envelope(&client_keys.req_key, pair_plain.as_bytes(), b"req\nPOST\n/pair").unwrap();
        let mut e2ee_pair_req = Request::builder()
            .method("POST")
            .uri("/pair")
            .header("content-type", "application/json")
            .header("x-leash-e2ee", "v1")
            .header("x-leash-e2ee-eph", &eph_pub_b64)
            .body(Body::from(serde_json::to_vec(&req_env).unwrap()))
            .unwrap();
        e2ee_pair_req.extensions_mut().insert(api::ViaRelay(true));
        let r_ok = app.clone().oneshot(e2ee_pair_req).await.unwrap();
        assert_eq!(r_ok.status(), StatusCode::OK);
        assert_eq!(r_ok.headers().get("x-leash-e2ee").unwrap(), "v1");
        let enc_resp_bytes = r_ok.into_body().collect().await.unwrap().to_bytes();
        let resp_env: e2ee::E2eeEnvelope = serde_json::from_slice(&enc_resp_bytes).unwrap();
        let dec_resp = e2ee::decrypt_envelope(&client_keys.resp_key, &resp_env, b"resp\nPOST\n/pair\n200").unwrap();
        let dec_json: serde_json::Value = serde_json::from_slice(&dec_resp).unwrap();
        assert_eq!(dec_json["paired"], true);
        assert!(dec_json["telemetry_key"].as_str().is_some());

        // 3. E2EE protected POST /power signed over raw wire ciphertext bytes
        let power_plain = br#"{"action":"lock","delay_seconds":0}"#;
        let p_env = e2ee::encrypt_envelope(&client_keys.req_key, power_plain, b"req\nPOST\n/power").unwrap();
        let p_wire = serde_json::to_vec(&p_env).unwrap();
        let now = Utc::now().timestamp();
        let mut p_req = sign_request(&signing, "phone-e2ee", "POST", "/power", now, "e2ee-p1", &p_wire);
        p_req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        p_req.headers_mut().insert("x-leash-e2ee", "v1".parse().unwrap());
        p_req.headers_mut().insert("x-leash-e2ee-eph", eph_pub_b64.parse().unwrap());
        p_req.extensions_mut().insert(api::ViaRelay(true));
        let p_resp = app.clone().oneshot(p_req).await.unwrap();
        assert_eq!(p_resp.status(), StatusCode::OK);
        assert_eq!(p_resp.headers().get("x-leash-e2ee").unwrap(), "v1");

        // 4. Spoofed x-relay-auth-only header from non-relay caller does NOT return 200 {"ok":true}
        let mut live_req = sign_request(&signing, "phone-e2ee", "GET", "/live", now, "live-spoof", b"");
        live_req.headers_mut().insert("x-relay-auth-only", "1".parse().unwrap());
        let live_resp = app.oneshot(live_req).await.unwrap();
        assert_eq!(live_resp.status(), StatusCode::UPGRADE_REQUIRED);
    }

    #[tokio::test]
    async fn power_allowlist_schedule_and_cancel() {
        let (state, token) = test_state();
        let app = build_router(state);
        let (signing, pub_b64) = make_keypair();
        let now = Utc::now().timestamp();

        let pair_body = serde_json::json!({
            "token": token,
            "device_id": "phone-pwr",
            "device_name": "RMX3710",
            "public_key_spki_b64": pub_b64
        })
        .to_string();
        assert_eq!(
            app.clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/pair")
                        .header("content-type", "application/json")
                        .body(Body::from(pair_body))
                        .unwrap(),
                )
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        let lock_body = br#"{"action":"lock","delay_seconds":0}"#;
        let mut req = sign_request(&signing, "phone-pwr", "POST", "/power", now, "p1", lock_body);
        req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::OK);

        let bad_delay = br#"{"action":"lock","delay_seconds":60}"#;
        let mut req = sign_request(&signing, "phone-pwr", "POST", "/power", now, "p2", bad_delay);
        req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::BAD_REQUEST);

        let arb = br#"{"action":"exec","delay_seconds":0}"#;
        let mut req = sign_request(&signing, "phone-pwr", "POST", "/power", now, "p3", arb);
        req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);

        let sched = br#"{"action":"shutdown","delay_seconds":1800}"#;
        let mut req = sign_request(&signing, "phone-pwr", "POST", "/power", now, "p4", sched);
        req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::OK);

        assert_eq!(
            app.clone()
                .oneshot(sign_request(&signing, "phone-pwr", "DELETE", "/power", now, "p5", b""))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(sign_request(&signing, "phone-pwr", "DELETE", "/power", now, "p6", b""))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn photos_lcp2_aad_corrupt_key_fail_closed_and_jpeg_check() {
        let tmp_dir = std::env::temp_dir().join(format!("lc-photo-test-{}", rand::random::<u64>()));
        let store = PhotoStore::open_temp(&tmp_dir).unwrap();

        // Non-JPEG rejected
        assert!(store.save_photo(photos::PhotoSource::Manual, b"NOT_JPEG", "bad", false).is_err());

        // Valid JPEG saved with LCP2 prefix + AAD
        let meta1 = store
            .save_photo(photos::PhotoSource::WrongPassword, VALID_JPEG, "Event ID 4625", false)
            .unwrap()
            .expect("first wrong password photo saved");
        assert!(!meta1.notice_shown);
        let on_disk = std::fs::read(store.encrypted_file_path(&meta1.id)).unwrap();
        assert!(on_disk.starts_with(b"LCP2"));
        assert!(!on_disk.windows(6).any(|w| w == b"SECRET"));
        assert_eq!(store.read_photo_bytes(&meta1.id).unwrap().unwrap(), VALID_JPEG);

        // Second wrong-password capture inside 30s monotonic cooldown is skipped
        assert!(store
            .save_photo(photos::PhotoSource::WrongPassword, VALID_JPEG, "Event ID 4625", true)
            .unwrap()
            .is_none());

        // Swapping encrypted blob between two photo IDs fails GCM AAD check
        let manual = store
            .save_photo(photos::PhotoSource::Manual, VALID_JPEG, "Manual", true)
            .unwrap()
            .expect("manual photo saved");
        std::fs::copy(store.encrypted_file_path(&manual.id), store.encrypted_file_path(&meta1.id)).unwrap();
        assert!(store.read_photo_bytes(&meta1.id).is_err());

        // Retention pruning deletes backdated photo from DB and disk
        store
            .backdate_photo(&meta1.id, Utc::now().timestamp() - 20 * 86_400)
            .unwrap();
        let pruned = store.prune_older_than_days(14).unwrap();
        assert_eq!(pruned, 1);
        assert!(store.read_photo_bytes(&meta1.id).unwrap().is_none());

        // Delete removes manual photo
        assert!(store.delete_photo(&manual.id).unwrap());
        assert!(!store.delete_photo(&manual.id).unwrap());

        // Corrupt photo.key MUST fail closed and NOT overwrite the file!
        let bad_dir = tmp_dir.join("corrupt");
        std::fs::create_dir_all(&bad_dir).unwrap();
        let key_path = bad_dir.join("photo.key");
        std::fs::write(&key_path, b"short-corrupt").unwrap();
        assert!(PhotoStore::open_temp(&bad_dir).is_err());
        assert_eq!(std::fs::read(&key_path).unwrap(), b"short-corrupt");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[tokio::test]
    async fn ipc_host_origin_unlock_token_pause_and_unpair() {
        let (state, _) = test_state();
        state.store.set_pin("482913").unwrap();
        let ipc_app = build_ipc_router(IpcState::new(
            state.clone(),
            "secret-helper-token".to_string(),
            8443,
            8444,
            None,
        ));
        let api_app = build_router(state.clone());

        // 1. Missing Host rejected 403; evil Host rejected 403; Origin rejected 403
        assert_eq!(
            ipc_app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("GET")
                        .uri("/internal/state")
                        .header("x-helper-token", "secret-helper-token")
                        .body(Body::empty())
                        .unwrap()
                )
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            ipc_app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("GET")
                        .uri("/internal/state")
                        .header("host", "evil.com:8444")
                        .header("x-helper-token", "secret-helper-token")
                        .body(Body::empty())
                        .unwrap()
                )
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            ipc_app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("GET")
                        .uri("/internal/state")
                        .header("host", "127.0.0.1:8444")
                        .header("origin", "https://evil.com")
                        .header("x-helper-token", "secret-helper-token")
                        .body(Body::empty())
                        .unwrap()
                )
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );

        // 2. /internal/state without X-Unlock-Token redacts qr_payload
        let st_locked = ipc_app
            .clone()
            .oneshot(ipc_req("GET", "/internal/state", "secret-helper-token", None, vec![]))
            .await
            .unwrap();
        assert_eq!(st_locked.status(), StatusCode::OK);
        let st_json: serde_json::Value =
            serde_json::from_slice(&st_locked.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(st_json["qr_payload"], "");
        assert_eq!(st_json["unlocked"], false);

        // 3. Mutating IPC endpoints rejected without X-Unlock-Token
        assert_eq!(
            ipc_app
                .clone()
                .oneshot(ipc_req("POST", "/internal/pairing/refresh", "secret-helper-token", None, vec![]))
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
        // PIN overwrite blocked via /internal/setup/relay-and-pin (SEC-09)
        let overwrite_body = br#"{"relay_url":"https://r.example.workers.dev","relay_token":"abcdefghij","pin":"111111"}"#.to_vec();
        assert_eq!(
            ipc_app
                .clone()
                .oneshot(ipc_req("POST", "/internal/setup/relay-and-pin", "secret-helper-token", None, overwrite_body))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );

        // 4. Verify PIN returns X-Unlock-Token
        let v_resp = ipc_app
            .clone()
            .oneshot(ipc_req("POST", "/internal/pin/verify", "secret-helper-token", None, br#"{"pin":"482913"}"#.to_vec()))
            .await
            .unwrap();
        assert_eq!(v_resp.status(), StatusCode::OK);
        let v_json: serde_json::Value =
            serde_json::from_slice(&v_resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let unlock = v_json["unlock_token"].as_str().unwrap().to_string();

        // 5. Refresh QR succeeds with X-Unlock-Token and emits percent-encoded laptopcontrol://pair
        let refresh = ipc_app
            .clone()
            .oneshot(ipc_req("POST", "/internal/pairing/refresh", "secret-helper-token", Some(&unlock), vec![]))
            .await
            .unwrap();
        assert_eq!(refresh.status(), StatusCode::OK);
        let ref_json: serde_json::Value =
            serde_json::from_slice(&refresh.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let qr = ref_json["qr_payload"].as_str().unwrap();
        assert!(qr.starts_with("laptopcontrol://pair?"));
        assert!(qr.contains("&ek="));

        // 6. Pair a device, then pause -> /activity, /photos, /live, /power ALL return 503 (SEC-24)
        let (token, _) = state.store.active_pairing_token().unwrap().unwrap();
        let (signing, pub_b64) = make_keypair();
        let pair_body = serde_json::json!({
            "token": token,
            "device_id": "phone-ipc",
            "device_name": "RMX3710",
            "public_key_spki_b64": pub_b64
        })
        .to_string();
        assert_eq!(
            api_app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/pair")
                        .header("content-type", "application/json")
                        .body(Body::from(pair_body))
                        .unwrap(),
                )
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        let pause_resp = ipc_app
            .clone()
            .oneshot(ipc_req("POST", "/internal/settings", "secret-helper-token", Some(&unlock), br#"{"paused":true,"camera_enabled":false}"#.to_vec()))
            .await
            .unwrap();
        assert_eq!(pause_resp.status(), StatusCode::OK);

        let now = Utc::now().timestamp();
        for (i, (m, p)) in [("GET", "/activity"), ("GET", "/photos"), ("GET", "/live"), ("GET", "/photos/ph-1234"), ("DELETE", "/photos/ph-1234")].iter().enumerate() {
            assert_eq!(
                api_app
                    .clone()
                    .oneshot(sign_request(&signing, "phone-ipc", m, p, now, &format!("pause-{i}"), b""))
                    .await
                    .unwrap()
                    .status(),
                StatusCode::SERVICE_UNAVAILABLE,
                "expected 503 for {m} {p} while paused"
            );
        }

        // Pausing cleared unlock_token -> next mutating call requires re-unlock
        assert_eq!(
            ipc_app
                .clone()
                .oneshot(ipc_req("POST", "/internal/settings", "secret-helper-token", Some(&unlock), br#"{"paused":false}"#.to_vec()))
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );

        // Re-verify PIN, test /internal/unpair rotates telemetry_key & revokes device
        let old_tkey = state.e2ee.telemetry_key_b64url().to_string();
        let v_resp2 = ipc_app
            .clone()
            .oneshot(ipc_req("POST", "/internal/pin/verify", "secret-helper-token", None, br#"{"pin":"482913"}"#.to_vec()))
            .await
            .unwrap();
        let v_json2: serde_json::Value =
            serde_json::from_slice(&v_resp2.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let unlock2 = v_json2["unlock_token"].as_str().unwrap().to_string();
        let unpair_resp = ipc_app
            .clone()
            .oneshot(ipc_req("POST", "/internal/unpair", "secret-helper-token", Some(&unlock2), vec![]))
            .await
            .unwrap();
        assert_eq!(unpair_resp.status(), StatusCode::OK);
        assert_ne!(old_tkey, state.e2ee.telemetry_key_b64url().to_string());
        assert!(!state.store.has_active_device().unwrap());

        // Broken DB fails closed with 500 (never .unwrap_or(false))
        state.store.break_db_for_test();
        assert_eq!(
            ipc_app
                .oneshot(ipc_req("GET", "/internal/state", "secret-helper-token", None, vec![]))
                .await
                .unwrap()
                .status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn concurrent_pin_verify_serializes_lockout_and_rejects_non_digits() {
        let (state, _) = test_state();
        state.store.set_pin("482913").unwrap();
        assert!(state.store.verify_pin("abcdef").is_err());
        assert!(state.store.verify_pin("12345").is_err());

        // Fire 6 concurrent wrong attempts; lockout MUST engage reliably at attempt 5.
        let mut handles = Vec::new();
        for _ in 0..6 {
            let s = state.store.clone();
            handles.push(tokio::task::spawn_blocking(move || s.verify_pin("000000").unwrap()));
        }
        let mut results = Vec::new();
        for h in handles {
            results.push(h.await.unwrap());
        }
        assert!(results.iter().all(|r| !r.ok));
        assert!(results.iter().any(|r| r.retry_after_secs > 0));
        let (failed, locked_until) = state.store.pin_lockout_state();
        assert!(failed >= 5);
        assert!(locked_until > Utc::now().timestamp());
    }

    #[test]
    fn event_4625_xml_filters_interactive_logon_types() {
        let interactive = r#"<Event><System><EventID>4625</EventID><EventRecordID>101</EventRecordID></System><EventData><Data Name='LogonType'>2</Data></EventData></Event>"#;
        let unlock = r#"<Event><System><EventID>4625</EventID><EventRecordID>102</EventRecordID></System><EventData><Data Name="LogonType">7</Data></EventData></Event>"#;
        let cached = r#"<Event><System><EventID>4625</EventID><EventRecordID>103</EventRecordID></System><EventData><Data Name='LogonType'>11</Data></EventData></Event>"#;
        let smb = r#"<Event><System><EventID>4625</EventID><EventRecordID>104</EventRecordID></System><EventData><Data Name='LogonType'>3</Data></EventData></Event>"#;
        let rdp = r#"<Event><System><EventID>4625</EventID><EventRecordID>105</EventRecordID></System><EventData><Data Name='LogonType'>10</Data></EventData></Event>"#;

        assert_eq!(event_watcher::parse_event_record_id(interactive), Some(101));
        assert!(event_watcher::is_interactive_logon_type(event_watcher::parse_logon_type(interactive)));
        assert!(event_watcher::is_interactive_logon_type(event_watcher::parse_logon_type(unlock)));
        assert!(event_watcher::is_interactive_logon_type(event_watcher::parse_logon_type(cached)));
        assert!(!event_watcher::is_interactive_logon_type(event_watcher::parse_logon_type(smb)));
        assert!(!event_watcher::is_interactive_logon_type(event_watcher::parse_logon_type(rdp)));
        assert!(!event_watcher::is_interactive_logon_type(None));
    }

    #[test]
    fn auth_timestamp_i64_min_never_panics_and_qr_percent_encodes() {
        assert!(!auth::is_timestamp_fresh(1_700_000_000, i64::MIN));
        assert!(!auth::is_timestamp_fresh(i64::MIN, i64::MAX));
        assert!(auth::is_timestamp_fresh(1_700_000_000, 1_700_000_030));

        let qr = ipc::format_qr_payload(
            "192.168.1.10",
            8443,
            "AA:BB",
            "TOK&evil=1",
            "Laptop #1 & Co",
            Some("https://relay.example.workers.dev"),
            Some("0123456789abcdef0123456789abcdef"),
            "ek_test-123",
        );
        assert!(qr.starts_with("laptopcontrol://pair?"));
        assert!(qr.contains("fp=AA%3ABB"));
        assert!(qr.contains("token=TOK%26evil%3D1"));
        assert!(qr.contains("name=Laptop%20%231%20%26%20Co"));
        assert!(qr.contains("relay=https%3A%2F%2Frelay.example.workers.dev"));
        assert!(qr.contains("room=0123456789abcdef0123456789abcdef"));
        assert!(qr.contains("ek=ek_test-123"));
    }

    #[test]
    fn atomic_pairing_transaction_rolls_back_and_tls_cert_validity() {
        let store = Store::open_in_memory().unwrap();
        let (tok, _) = store.create_pairing_token().unwrap();
        assert_eq!(store.pair_single_device(&tok, "d1", "n1", "m1", "k1").unwrap(), Ok(()));
        // Second call fails with ALREADY_PAIRED without panicking.
        let (tok2, _) = store.create_pairing_token().unwrap();
        assert_eq!(
            store.pair_single_device(&tok2, "d2", "n2", "m2", "k2").unwrap(),
            Err("ALREADY_PAIRED")
        );

        let params = tls::build_cert_params("Test&Box", None).unwrap();
        let span = params.not_after - params.not_before;
        assert!(span.whole_days() >= 365 && span.whole_days() <= 730);
    }

    #[tokio::test]
    async fn camera_upload_checks_pending_jpeg_and_real_notice_shown() {
        let (state, _) = test_state();
        let ipc_app = build_ipc_router(IpcState::new(
            state.clone(),
            "tok".to_string(),
            8443,
            8444,
            None,
        ));

        // 1. Unsolicited upload (no pending request_id) rejected
        let b64_ok = base64::engine::general_purpose::STANDARD.encode(VALID_JPEG);
        let unsolicited = serde_json::json!({
            "source": "manual",
            "note": "Unsolicited",
            "notice_shown": false,
            "image_base64": b64_ok
        })
        .to_string();
        assert_eq!(
            ipc_app
                .clone()
                .oneshot(ipc_req("POST", "/internal/camera/upload", "tok", None, unsolicited.into_bytes()))
                .await
                .unwrap()
                .status(),
            StatusCode::BAD_REQUEST
        );

        // 2. Non-JPEG upload rejected
        let (job, rx) = state.camera_queue.enqueue(photos::PhotoSource::Manual, "Test capture");
        let b64_bad = base64::engine::general_purpose::STANDARD.encode(b"NOT_A_JPEG");
        let bad_upload = serde_json::json!({
            "request_id": job.request_id,
            "source": "manual",
            "note": "Bad",
            "notice_shown": true,
            "image_base64": b64_bad
        })
        .to_string();
        assert_eq!(
            ipc_app
                .clone()
                .oneshot(ipc_req("POST", "/internal/camera/upload", "tok", None, bad_upload.into_bytes()))
                .await
                .unwrap()
                .status(),
            StatusCode::BAD_REQUEST
        );

        // 3. Valid JPEG with notice_shown=false persists false (SEC-08)
        let good_upload = serde_json::json!({
            "request_id": job.request_id,
            "source": "manual",
            "note": "Test capture",
            "notice_shown": false,
            "image_base64": b64_ok
        })
        .to_string();
        assert_eq!(
            ipc_app
                .clone()
                .oneshot(ipc_req("POST", "/internal/camera/upload", "tok", None, good_upload.into_bytes()))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        match rx.await.unwrap() {
            camera_queue::CaptureOutcome::Uploaded {
                photo_id,
                notice_shown,
            } => {
                assert!(!notice_shown);
                let decrypted = state.photos.read_photo_bytes(&photo_id).unwrap().unwrap();
                assert_eq!(decrypted, VALID_JPEG);
            }
            camera_queue::CaptureOutcome::Failed { reason } => panic!("unexpected failure: {reason}"),
        }

        // 4. Lock ack endpoint works
        assert_eq!(
            ipc_app
                .oneshot(ipc_req("POST", "/internal/lock/ack", "tok", None, br#"{"locked":true}"#.to_vec()))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert!(state.power.last_lock_ack().unwrap().locked);
    }
}
