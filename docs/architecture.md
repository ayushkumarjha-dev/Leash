# Leash Architecture

## Overview

Leash consists of three cooperating components (the legacy Tauri `desktop/` prototype has been removed):

1. **Windows Agent (`/agent`)**
   - **Windows Service (`agent-service` / `LeashService.exe`):** `tokio`, `axum`, `axum-server` (`rustls`), `rusqlite`, `p256`, `aes-gcm`, `argon2`, `hmac`, `subtle`, `zeroize`, `sysinfo`, `mdns-sd`, `tokio-tungstenite`, `tokio-rustls`, `windows-service`. Hosts the local pinned TLS API (`:8443`), outbound `wss://` relay tunnel, loopback IPC (`127.0.0.1:8444`), and Event ID 4625 interactive-logon watcher.
   - **Session Helper (`agent-helper` / `Leash.exe`):** Native `eframe`/`egui`, `tray-icon`, `qrcode`, `nokhwa`, Win32 `LockWorkStation()`, verified Windows toast notifications, AccessKit UIA semantics, and `Local\LeashWakeEvent` single-instance wake.
   - **Installer (`installer` / `Leash-Setup.exe`):** Standalone elevated setup/uninstaller applying protected DACLs, scoped firewall rules, strict path-prefix startup cleanup, and de-elevated `Leash.exe` launch.
2. **Cloudflare Relay (`/relay`)**
   - Cloudflare Worker + Durable Object WebSocket Hibernation (`relay/src/index.ts`). Enforces mandatory `RELAY_TOKEN` (`>= 32` chars, fail-closed `503`/`401`, SHA-256 `timingSafeEqual`), optional per-device `X-Relay-Room` isolation, non-evicting `GET /relay/probe`, strict route/method/header allow-listing, streaming body caps, `pending`/WS limits, and `nosniff`/`no-store` headers.
3. **Android App (`/android`)**
   - Kotlin, Jetpack Compose, Material 3, Navigation Compose, Coroutines/StateFlow, OkHttp, CameraX + ML Kit barcode scanner, BiometricPrompt, Android Keystore (ECDSA P-256 signing + AES-256-GCM preferences wrapping), DataStore, and NsdManager. *(Does not use Hilt, Room, Vico, or Coil.)*

## Communication Contract

- **Direct LAN / Hotspot:** Pinned self-signed TLS (`:8443`, `398`-day cert with SANs, constant-time full 32-byte SHA-256 `fp` match, `checkValidity()`, `ConnectionSpec.RESTRICTED_TLS`) + optional mDNS (`_laptopcontrol._tcp.local.`).
- **Remote Relay (`https://` / `wss://` only):** Public Cloudflare Worker tunnel forwarding **application-layer E2EE v1** envelopes (`X-Leash-E2EE: v1`, ephemeral P-256 ECDH + HMAC-SHA256 HKDF + AES-256-GCM with method/path/status AAD; relay telemetry encrypted with a per-pairing 32-byte `telemetry_key`). Plaintext `POST /pair` over relay is rejected with `403 E2EE_REQUIRED`.

| Request | Auth | Purpose |
| :--- | :--- | :--- |
| `GET /health` | None | Laptop: `200 {"status":"ok"}`; Relay: `agent_online` boolean (no client count) |
| `POST /pair` | 60 s token (+ E2EE over relay) | Exchange one-time QR token for phone's P-256 public key; returns `telemetry_key` |
| `GET /status` | Signed | Laptop name, state, uptime, telemetry, sensor availability, read-only retention/alert flags |
| `GET /activity` | Signed | Recent activity log entries (gated on `!paused`) |
| `POST /power` | Signed | Strict allow-list (`lock`, `sleep`, `restart`, `shutdown`) + optional delay |
| `DELETE /power` | Signed | Cancel scheduled timed power action |
| `GET /live` (WSS) | Signed | Telemetry stream every 2 s + events (encrypted over relay) |
| `POST /camera` | Signed | Queue one manual photo capture (returns real `notice_shown` outcome) |
| `GET /photos`, `GET /photos/{id}` | Signed | List and download AES-256-GCM (`LCP2` AAD) encrypted photos |
| `DELETE /photos/{id}` | Signed | Permanently delete a photo |

Every protected request carries `X-Device-Id`, `X-Timestamp` (checked via `abs_diff`), `X-Nonce` (SQLite replay protection), and `X-Signature` (ECDSA P-256 DER over canonical payload including exact wire body bytes). Unexpected query strings on protected routes are rejected.

## Security Model

- One-time 60 s pairing token, laptop TLS cert fingerprint (`fp`), optional room ID (`room`), and laptop P-256 ECDH key (`ek`) embedded in the percent-encoded QR code (with manual URI paste fallback on Android and copyable code fallback on Windows).
- Android Keystore protects the phone's `PURPOSE_SIGN` P-256 signing key with biometric/device-credential authentication (`AUTH_VALIDITY_SECONDS = 30`, fail-closed when no screen lock is enrolled, `FLAG_SECURE`, encrypted DataStore, `network_security_config.xml`, `data_extraction_rules.xml`, R8 release hardening).
- Windows `C:\ProgramData\LaptopControl\` uses a protected DACL (`SYSTEM` + `Administrators` only; `helper.token` read-only for interactive user) and DPAPI-protects `photo.key`, `key.pem`, `e2ee.key`, and `relay.json`.
- Loopback IPC (`127.0.0.1:8444`) requires `X-Helper-Token`, validates `Host`/rejects `Origin`, and enforces an in-memory server-side `X-Unlock-Token` after PIN unlock for sensitive/mutating actions (including emergency `POST /internal/unpair`).
- Fixed command allow-list, absolute `System32` executable paths, `LOAD_LIBRARY_SEARCH_SYSTEM32`, and de-elevated `Leash.exe` launch from the installer.
- Stored photos use `LCP2` AES-256-GCM (`*.bin`) with photo ID bound as AAD and daily retention/quota pruning.
