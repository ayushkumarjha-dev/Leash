mod api;
mod auth;
mod camera_queue;
mod event_watcher;
mod ipc;
mod mdns;
mod photos;
mod power;
mod relay;
mod store;
mod telemetry;
mod tls;
mod win_service;

use anyhow::Result;
use api::{build_router, AppState, ServiceFlags};
use camera_queue::CameraQueue;
use ipc::{build_ipc_router, create_helper_token, format_qr_payload, IpcState, DEFAULT_IPC_PORT};
use photos::{PhotoStore, DEFAULT_RETENTION_DAYS};
use power::PowerManager;
use relay::RelayManager;
use std::net::SocketAddr;
use std::path::PathBuf;
use store::Store;
use telemetry::TelemetryHub;
use tls::TlsIdentity;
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
    runtime.block_on(run_server())
}

pub(crate) async fn run_server() -> Result<()> {
    // Ensure rustls uses the configured ring crypto provider.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let name = laptop_name();
    let data_dir = default_data_dir();
    let tls_identity = TlsIdentity::load_or_create(&data_dir, &name)?;
    let db_path = data_dir.join("laptopcontrol.db");
    let store = Store::open(&db_path)?;
    let saved_settings = store.load_settings().unwrap_or_default();
    let photos = PhotoStore::open(&data_dir, &db_path)?;
    if let Ok(pruned) = photos.prune_older_than_days(DEFAULT_RETENTION_DAYS) {
        if pruned > 0 {
            info!("Pruned {pruned} expired encrypted photos");
        }
    }
    let (pairing_token, expires_at) = store.create_pairing_token()?;
    let helper_token = create_helper_token(&data_dir)?;

    let port: u16 = std::env::var("LAPTOPCONTROL_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8443);
    let ipc_port: u16 = std::env::var("LAPTOPCONTROL_IPC_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_IPC_PORT);

    let qr_payload = format_qr_payload(&name, &pairing_token, &tls_identity.fingerprint_sha256, None);
    info!("LaptopControl service starting for {name}");
    info!("Data directory: {}", data_dir.display());
    info!("TLS certificate SHA-256: {}", tls_identity.fingerprint_sha256);
    info!("One-time pairing QR payload (expires {expires_at}): {qr_payload}");

    let dry_run = std::env::var("LAPTOPCONTROL_DRY_RUN")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let telemetry = TelemetryHub::start();
    let camera_queue = CameraQueue::new();
    let flags = ServiceFlags::new(saved_settings.paused, saved_settings.camera_enabled);
    event_watcher::spawn_failed_logon_watcher(
        store.clone(),
        camera_queue.clone(),
        flags.camera_enabled.clone(),
        flags.paused.clone(),
    );
    let rustls_config = tls_identity.to_rustls_config().await?;
    let state = AppState {
        laptop_name: name.clone(),
        cert_fingerprint: tls_identity.fingerprint_sha256.clone(),
        store,
        power: PowerManager::new(dry_run),
        telemetry: telemetry.clone(),
        photos,
        camera_queue,
        flags,
        last_connection_type: std::sync::Arc::new(std::sync::Mutex::new("unknown".to_string())),
    };
    let _mdns = mdns::start_advertising(&name, port, &tls_identity.fingerprint_sha256);
    let app = build_router(state.clone());
    let relay_mgr = RelayManager::new(data_dir, app.clone(), telemetry);

    // Spawn authenticated loopback-only IPC server for agent-helper.
    let ipc_app = build_ipc_router(IpcState {
        app: state,
        helper_token,
        https_port: port,
        relay: Some(relay_mgr),
    });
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

    axum_server::bind_rustls(addr, rustls_config)
        .serve(app.into_make_service())
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use base64::Engine;
    use chrono::Utc;
    use p256::ecdsa::{signature::Signer, DerSignature, SigningKey};
    use p256::pkcs8::EncodePublicKey;
    use tower::ServiceExt;

    fn test_state() -> (AppState, String) {
        let store = Store::open_in_memory().unwrap();
        let (token, _) = store.create_pairing_token().unwrap();
        let tmp_dir = std::env::temp_dir().join(format!("lc-test-{}", rand::random::<u64>()));
        let photos = PhotoStore::open_temp(&tmp_dir).unwrap();
        let state = AppState {
            laptop_name: "TestLaptop".to_string(),
            cert_fingerprint: "AA:BB:CC".to_string(),
            store,
            power: PowerManager::new(true),
            telemetry: TelemetryHub::start(),
            photos,
            camera_queue: CameraQueue::new(),
            flags: ServiceFlags::new(false, true),
            last_connection_type: std::sync::Arc::new(std::sync::Mutex::new("unknown".to_string())),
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

    #[tokio::test]
    async fn unpaired_phone_is_rejected() {
        let (state, _) = test_state();
        let app = build_router(state);
        let (signing, _) = make_keypair();
        let req = sign_request(&signing, "unknown-phone", "GET", "/status", Utc::now().timestamp(), "n1", b"");
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn pair_once_sign_status_block_replay_and_revoked() {
        let (state, token) = test_state();
        let store = state.store.clone();
        let app = build_router(state);
        let (signing, pub_b64) = make_keypair();

        // 1. Pair with valid one-time token
        let pair_body = serde_json::json!({
            "token": token,
            "device_id": "phone-1",
            "device_name": "RMX3710",
            "public_key_spki_b64": pub_b64
        })
        .to_string();

        let pair_req = Request::builder()
            .method("POST")
            .uri("/pair")
            .header("content-type", "application/json")
            .body(Body::from(pair_body.clone()))
            .unwrap();
        let resp = app.clone().oneshot(pair_req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // 2. Second pairing attempt fails with 409 ALREADY_PAIRED (even with a fresh token)
        let (fresh_token, _) = store.create_pairing_token().unwrap();
        let second_body = serde_json::json!({
            "token": fresh_token,
            "device_id": "phone-2",
            "device_name": "Pixel 9",
            "device_model": "Google Pixel 9",
            "public_key_spki_b64": pub_b64
        })
        .to_string();
        let pair_req2 = Request::builder()
            .method("POST")
            .uri("/pair")
            .header("content-type", "application/json")
            .body(Body::from(second_body))
            .unwrap();
        let resp2 = app.clone().oneshot(pair_req2).await.unwrap();
        assert_eq!(resp2.status(), StatusCode::CONFLICT);

        // 2b. Reusing the original token also fails with 409 ALREADY_PAIRED
        let pair_req_reuse = Request::builder()
            .method("POST")
            .uri("/pair")
            .header("content-type", "application/json")
            .body(Body::from(pair_body))
            .unwrap();
        let resp_reuse = app.clone().oneshot(pair_req_reuse).await.unwrap();
        assert_eq!(resp_reuse.status(), StatusCode::CONFLICT);

        // 3. Valid signed GET /status succeeds
        let now = Utc::now().timestamp();
        let req_ok = sign_request(&signing, "phone-1", "GET", "/status", now, "nonce-abc", b"");
        let resp_ok = app.clone().oneshot(req_ok).await.unwrap();
        assert_eq!(resp_ok.status(), StatusCode::OK);

        // 4. Replaying same nonce is rejected
        let req_replay = sign_request(&signing, "phone-1", "GET", "/status", now, "nonce-abc", b"");
        let resp_replay = app.clone().oneshot(req_replay).await.unwrap();
        assert_eq!(resp_replay.status(), StatusCode::UNAUTHORIZED);

        // 5. Expired timestamp is rejected
        let req_old = sign_request(&signing, "phone-1", "GET", "/status", now - 120, "nonce-old", b"");
        let resp_old = app.clone().oneshot(req_old).await.unwrap();
        assert_eq!(resp_old.status(), StatusCode::UNAUTHORIZED);

        // 6. Revoked phone is rejected
        assert!(store.revoke_device("phone-1").unwrap());
        let req_revoked = sign_request(&signing, "phone-1", "GET", "/status", now, "nonce-revoked", b"");
        let resp_revoked = app.clone().oneshot(req_revoked).await.unwrap();
        assert_eq!(resp_revoked.status(), StatusCode::UNAUTHORIZED);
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
        let pair_resp = app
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
            .unwrap();
        assert_eq!(pair_resp.status(), StatusCode::OK);

        // Immediate lock (dry run)
        let lock_body = br#"{"action":"lock","delay_seconds":0}"#;
        let mut req = sign_request(&signing, "phone-pwr", "POST", "/power", now, "p1", lock_body);
        req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::OK);

        // Timed lock rejected (only restart/shutdown allow delay)
        let bad_delay = br#"{"action":"lock","delay_seconds":60}"#;
        let mut req = sign_request(&signing, "phone-pwr", "POST", "/power", now, "p2", bad_delay);
        req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::BAD_REQUEST);

        // Arbitrary command rejected
        let arb = br#"{"action":"exec","delay_seconds":0}"#;
        let mut req = sign_request(&signing, "phone-pwr", "POST", "/power", now, "p3", arb);
        req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Schedule timed shutdown, then cancel via DELETE /power
        let sched = br#"{"action":"shutdown","delay_seconds":1800}"#;
        let mut req = sign_request(&signing, "phone-pwr", "POST", "/power", now, "p4", sched);
        req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::OK);

        let cancel_req = sign_request(&signing, "phone-pwr", "DELETE", "/power", now, "p5", b"");
        assert_eq!(app.clone().oneshot(cancel_req).await.unwrap().status(), StatusCode::OK);

        // Cancelling again returns 404
        let cancel_again = sign_request(&signing, "phone-pwr", "DELETE", "/power", now, "p6", b"");
        assert_eq!(app.clone().oneshot(cancel_again).await.unwrap().status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn photos_encrypt_at_rest_cooldown_and_prune() {
        let tmp_dir = std::env::temp_dir().join(format!("lc-photo-test-{}", rand::random::<u64>()));
        let store = PhotoStore::open_temp(&tmp_dir).unwrap();
        let raw_jpeg = b"FAKE_JPEG_HEADER_SECRET_IMAGE_BYTES";

        // 1. First wrong-password capture succeeds and is encrypted on disk
        let meta1 = store
            .save_photo(photos::PhotoSource::WrongPassword, raw_jpeg, "Event ID 4625", true)
            .unwrap()
            .expect("first wrong password photo saved");
        let on_disk = std::fs::read(store.encrypted_file_path(&meta1.id)).unwrap();
        assert_ne!(on_disk, raw_jpeg);
        assert!(!on_disk.windows(6).any(|w| w == b"SECRET"));

        // 2. Decrypt matches original bytes exactly
        let decrypted = store.read_photo_bytes(&meta1.id).unwrap().unwrap();
        assert_eq!(decrypted, raw_jpeg);

        // 3. Second wrong-password capture inside 30 s cooldown is skipped
        let meta2 = store
            .save_photo(photos::PhotoSource::WrongPassword, raw_jpeg, "Event ID 4625", true)
            .unwrap();
        assert!(meta2.is_none());

        // 4. Manual photo bypasses wrong-password cooldown
        let manual = store
            .save_photo(photos::PhotoSource::Manual, raw_jpeg, "Manual", true)
            .unwrap()
            .expect("manual photo saved");

        // 5. Retention pruning deletes backdated photo from DB and disk
        store
            .backdate_photo(&meta1.id, Utc::now().timestamp() - 20 * 86_400)
            .unwrap();
        let pruned = store.prune_older_than_days(14).unwrap();
        assert_eq!(pruned, 1);
        assert!(store.read_photo_bytes(&meta1.id).unwrap().is_none());

        // 6. Delete removes manual photo
        assert!(store.delete_photo(&manual.id).unwrap());
        assert!(!store.delete_photo(&manual.id).unwrap());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[tokio::test]
    async fn ipc_auth_pause_camera_and_revoke_flow() {
        let (state, _) = test_state();
        let ipc_state = IpcState {
            app: state.clone(),
            helper_token: "secret-helper-token".to_string(),
            https_port: 8443,
            relay: None,
        };
        let ipc_app = build_ipc_router(ipc_state);
        let api_app = build_router(state.clone());

        // 1. IPC rejects missing/invalid token
        let unauth = Request::builder()
            .method("GET")
            .uri("/internal/state")
            .body(Body::empty())
            .unwrap();
        assert_eq!(ipc_app.clone().oneshot(unauth).await.unwrap().status(), StatusCode::UNAUTHORIZED);

        // 2. Refresh pairing QR via IPC
        let refresh = Request::builder()
            .method("POST")
            .uri("/internal/pairing/refresh")
            .header("x-helper-token", "secret-helper-token")
            .body(Body::empty())
            .unwrap();
        let refresh_resp = ipc_app.clone().oneshot(refresh).await.unwrap();
        assert_eq!(refresh_resp.status(), StatusCode::OK);

        // 3. Pair a device using active token from store
        let (token, _) = state.store.active_pairing_token().unwrap().unwrap();
        let (signing, pub_b64) = make_keypair();
        let pair_body = serde_json::json!({
            "token": token,
            "device_id": "phone-ipc",
            "device_name": "RMX3710",
            "public_key_spki_b64": pub_b64
        })
        .to_string();
        let pair_req = Request::builder()
            .method("POST")
            .uri("/pair")
            .header("content-type", "application/json")
            .body(Body::from(pair_body))
            .unwrap();
        assert_eq!(api_app.clone().oneshot(pair_req).await.unwrap().status(), StatusCode::OK);

        // 4. Pause remote access & disable camera via IPC
        let settings_body = br#"{"paused":true,"camera_enabled":false}"#;
        let settings_req = Request::builder()
            .method("POST")
            .uri("/internal/settings")
            .header("x-helper-token", "secret-helper-token")
            .header("content-type", "application/json")
            .body(Body::from(settings_body.to_vec()))
            .unwrap();
        assert_eq!(ipc_app.clone().oneshot(settings_req).await.unwrap().status(), StatusCode::OK);

        // Power command must be rejected while paused (503)
        let now = Utc::now().timestamp();
        let lock_body = br#"{"action":"lock","delay_seconds":0}"#;
        let mut pwr_req = sign_request(&signing, "phone-ipc", "POST", "/power", now, "ipc-p1", lock_body);
        pwr_req.headers_mut().insert("content-type", "application/json".parse().unwrap());
        assert_eq!(
            api_app.clone().oneshot(pwr_req).await.unwrap().status(),
            StatusCode::SERVICE_UNAVAILABLE
        );

        // Resume access, keep camera disabled -> POST /camera returns 403 CAMERA_DISABLED
        let resume_body = br#"{"paused":false}"#;
        let resume_req = Request::builder()
            .method("POST")
            .uri("/internal/settings")
            .header("x-helper-token", "secret-helper-token")
            .header("content-type", "application/json")
            .body(Body::from(resume_body.to_vec()))
            .unwrap();
        assert_eq!(ipc_app.clone().oneshot(resume_req).await.unwrap().status(), StatusCode::OK);

        let cam_req = sign_request(&signing, "phone-ipc", "POST", "/camera", now, "ipc-c1", b"");
        assert_eq!(
            api_app.clone().oneshot(cam_req).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );

        // 5. Revoke device via IPC is blocked (403 ONE_PHONE_ONLY); device stays paired.
        let rev_req = Request::builder()
            .method("POST")
            .uri("/internal/devices/phone-ipc/revoke")
            .header("x-helper-token", "secret-helper-token")
            .body(Body::empty())
            .unwrap();
        assert_eq!(ipc_app.clone().oneshot(rev_req).await.unwrap().status(), StatusCode::FORBIDDEN);

        // Refreshing QR and updating relay are also blocked once paired (409 ALREADY_PAIRED).
        let refresh_after = Request::builder()
            .method("POST")
            .uri("/internal/pairing/refresh")
            .header("x-helper-token", "secret-helper-token")
            .body(Body::empty())
            .unwrap();
        assert_eq!(ipc_app.clone().oneshot(refresh_after).await.unwrap().status(), StatusCode::CONFLICT);

        let status_after = sign_request(&signing, "phone-ipc", "GET", "/status", now, "ipc-s1", b"");
        assert_eq!(
            api_app.clone().oneshot(status_after).await.unwrap().status(),
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn qr_rotation_60s_invalidates_old_token() {
        let (state, old_token) = test_state();
        let (new_token, expires_at) = state.store.create_pairing_token().unwrap();
        assert_ne!(old_token, new_token);
        let ttl = expires_at - Utc::now().timestamp();
        assert!(ttl > 0 && ttl <= 60, "QR TTL should be <= 60s, got {ttl}");

        let app = build_router(state);
        let (_, pub_b64) = make_keypair();
        let stale_body = serde_json::json!({
            "token": old_token,
            "device_id": "phone-old",
            "device_name": "TestPhone",
            "device_model": "Test Model",
            "public_key_spki_b64": pub_b64
        })
        .to_string();
        let stale_req = Request::builder()
            .method("POST")
            .uri("/pair")
            .header("content-type", "application/json")
            .body(Body::from(stale_body))
            .unwrap();
        assert_eq!(app.clone().oneshot(stale_req).await.unwrap().status(), StatusCode::UNAUTHORIZED);

        let valid_body = serde_json::json!({
            "token": new_token,
            "device_id": "phone-new",
            "device_name": "TestPhone",
            "device_model": "Test Model",
            "public_key_spki_b64": pub_b64
        })
        .to_string();
        let valid_req = Request::builder()
            .method("POST")
            .uri("/pair")
            .header("content-type", "application/json")
            .body(Body::from(valid_body))
            .unwrap();
        assert_eq!(app.oneshot(valid_req).await.unwrap().status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn pin_argon2id_and_lockout_after_five_wrong_tries() {
        let (state, _) = test_state();
        state.store.set_pin("482913").unwrap();
        assert!(state.store.has_pin());
        let stored_hash = state.store.get_setting_str("pin_hash").unwrap().unwrap();
        assert!(stored_hash.starts_with("$argon2"), "PIN must be Argon2 hashed");
        assert!(!stored_hash.contains("482913"), "plaintext PIN must not be stored");

        // Wrong attempts 1..=4 have no lockout delay
        for attempt in 1..=4 {
            let res = state.store.verify_pin("000000").unwrap();
            assert!(!res.ok);
            assert_eq!(res.failed_attempts, attempt);
            assert_eq!(res.retry_after_secs, 0);
        }

        // 5th wrong attempt triggers 30s lockout
        let fifth = state.store.verify_pin("000000").unwrap();
        assert!(!fifth.ok);
        assert_eq!(fifth.failed_attempts, 5);
        assert!(fifth.retry_after_secs >= 29 && fifth.retry_after_secs <= 30);

        // Even the right PIN is blocked while locked out; IPC returns 429
        let ipc_app = build_ipc_router(IpcState {
            app: state.clone(),
            helper_token: "tok".to_string(),
            https_port: 8443,
            relay: None,
        });
        let resp = ipc_app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/internal/pin/verify")
                    .header("x-helper-token", "tok")
                    .header("content-type", "application/json")
                    .body(Body::from(br#"{"pin":"482913"}"#.to_vec()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);

        // Reset lockout clock to verify correct PIN succeeds and clears counter
        state.store.set_setting_str("pin_locked_until", "0").unwrap();
        let ok = state.store.verify_pin("482913").unwrap();
        assert!(ok.ok);
        assert_eq!(ok.failed_attempts, 0);
        assert_eq!(ok.retry_after_secs, 0);
    }

    #[test]
    fn event_4625_xml_parser_extracts_record_id() {
        let sample = r#"<Event><System><EventID>4625</EventID><EventRecordID>987654</EventRecordID></System></Event>"#;
        assert_eq!(event_watcher::parse_event_record_id(sample), Some(987654));
        assert_eq!(event_watcher::parse_event_record_id("<Event></Event>"), None);
    }

    #[tokio::test]
    async fn camera_upload_ipc_fulfills_pending_phone_request() {
        let (state, _) = test_state();
        let ipc_app = build_ipc_router(IpcState {
            app: state.clone(),
            helper_token: "tok".to_string(),
            https_port: 8443,
            relay: None,
        });

        let (job, rx) = state.camera_queue.enqueue(photos::PhotoSource::Manual, "Test capture");
        let b64 = base64::engine::general_purpose::STANDARD.encode(b"MOCK_JPEG_DATA");
        let upload_body = serde_json::json!({
            "request_id": job.request_id,
            "source": "manual",
            "note": "Test capture",
            "notice_shown": true,
            "image_base64": b64
        })
        .to_string();

        let resp = ipc_app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/internal/camera/upload")
                    .header("x-helper-token", "tok")
                    .header("content-type", "application/json")
                    .body(Body::from(upload_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        match rx.await.unwrap() {
            camera_queue::CaptureOutcome::Uploaded { photo_id } => {
                let decrypted = state.photos.read_photo_bytes(&photo_id).unwrap().unwrap();
                assert_eq!(decrypted, b"MOCK_JPEG_DATA");
            }
            camera_queue::CaptureOutcome::Failed { reason } => panic!("unexpected failure: {reason}"),
        }
    }
}
