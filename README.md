<div align="center">
  <img src="design/leash-logo.svg" alt="Leash" width="200" />
  <br />
  <h3>Your laptop, always within reach.</h3>
  <p>Control your own Windows 11 laptop from your Android phone, nearby or far away.</p>

  <p>
    <img src="https://img.shields.io/badge/Rust-laptop-141413?style=flat-square" alt="Rust laptop" />
    <img src="https://img.shields.io/badge/Kotlin-Android-30302e?style=flat-square" alt="Kotlin Android" />
    <img src="https://img.shields.io/badge/Cloudflare-relay-5e5d59?style=flat-square" alt="Cloudflare relay" />
    <img src="https://img.shields.io/badge/status-hardening%20in%20progress-87867f?style=flat-square" alt="Status: hardening in progress" />
  </p>

  <p>
    <a href="#-features">Features</a> ·
    <a href="#-architecture">Architecture</a> ·
    <a href="#-project-structure">Structure</a> ·
    <a href="#-getting-started">Setup</a> ·
    <a href="#-security">Security</a>
  </p>
</div>

> **Note:** Leash uses a pure native Rust Windows desktop app (`agent/agent-helper/`, built with `eframe`/`egui` — the legacy Tauri `desktop/` prototype has been removed), a Rust background service (`agent/agent-service/`), a standalone installer (`agent/installer/`), a Kotlin/Compose Android app (`android/`), a Cloudflare Worker relay (`relay/`), and a static marketing/download site (`site/`).

---

## ✨ Features

| Area | What you can do |
| :--- | :--- |
| **Power** | Lock, sleep, restart, shut down, timed actions (strict allow-list) |
| **Performance** | Live CPU, RAM, battery, and temperature |
| **Camera** | Photo on tap, or after an interactive wrong Windows password (Event ID 4625, `LogonType` 2/7/11) |
| **Security** | QR pairing (plus manual URI/code fallback), pinned LAN TLS, E2EE v1 over relay, Android Keystore ECDSA P-256 |
| **Connection** | Local Wi-Fi or hotspot (pinned TLS + mDNS), or Cloudflare Worker WebSocket relay (`wss://` only) |

---

## 🏗 Architecture

```mermaid
flowchart LR
    subgraph Phone["Android app (Kotlin + Compose)"]
        UI[Compose UI] --> Key[Keystore + BiometricPrompt]
    end
    subgraph Cloud["Cloudflare Edge"]
        Relay[Worker + Durable Object]
    end
    subgraph Laptop["Windows 11 laptop"]
        Service["LeashService.exe (agent-service)"]
        Helper["Leash.exe (agent-helper · eframe UI + tray)"]
        Service <-->|"Loopback IPC 127.0.0.1:8444<br/>X-Helper-Token + X-Unlock-Token"| Helper
        Service --> OS[Power, sensors & Event 4625]
        Helper --> Cam[Camera, lock screen & toast notices]
    end
    Key <-- "internet (HTTPS / WSS + E2EE v1)" --> Relay
    Relay <-- "outbound WSS (E2EE v1)" --> Service
    Key <-. "local network (pinned TLS :8443 + mDNS)" .-> Service
```

The background service (`agent-service`) starts at boot as a Windows Service (Session 0). The native Rust session helper (`agent-helper`) runs after sign-in (Session 1) over loopback IPC (`127.0.0.1:8444`) and handles webcam capture, `LockWorkStation()`, and Windows toast notifications.

---

## 📁 Project structure

```text
Leash/
├── agent/                  # Rust workspace (Windows 11)
│   ├── agent-service/      # 24/7 SCM service: Axum TLS, E2EE v1, DPAPI/DACL, power, telemetry, photos, relay
│   ├── agent-helper/       # Native Rust (eframe) desktop app: Setup Wizard, Dashboard, tray, webcam, UIA
│   ├── installer/          # Standalone Windows 11 installer/uninstaller (UAC, de-elevation, SCM, firewall)
│   └── scripts/            # Hardened PowerShell service install/uninstall scripts
├── android/                # Kotlin + Jetpack Compose Android app
│   └── app/src/main/java/com/laptopcontrol/app/{data,network,security,ui}/
├── relay/                  # Cloudflare Worker + Durable Object WebSocket relay + Node tests
├── site/                   # React + TypeScript + Vite + Tailwind download website + _headers
├── design/                 # Shared design tokens (leash-tokens.json v2.1.0), logo & favicon
├── docs/                   # Architecture notes and complete project guide
└── README.md
```

---

## 🚀 Getting started

You need: **Windows 11**, **Rust (MSVC)**, **Visual Studio C++ Build Tools**, **Node.js**, **JDK 17 + Android Studio / SDK**, and a **Cloudflare** account.

### Build & test commands

```powershell
# 1. Rust workspace (agent-service, agent-helper, installer)
cd agent
cargo test --offline --workspace
cargo build --release -p agent-service -p agent-helper
cargo build --release -p installer

# 2. Android app (unit tests + debug APK)
cd ..\android
.\gradlew.bat testDebugUnitTest assembleDebug

# 3. Download website (TypeScript + Vite)
cd ..\site
npm ci
npm run build

# 4. Cloudflare Worker relay (unit tests + deploy)
cd ..\relay
npm ci
npm test
npx wrangler login
npx wrangler secret put RELAY_TOKEN
npx wrangler deploy
```

---

## 🔒 Security

- Use Leash only on devices you personally own.
- Commands are signed by the paired phone's Android Keystore ECDSA P-256 key (`AUTH_VALIDITY_SECONDS = 30`, fail-closed when no screen lock is enrolled) and verified with `abs_diff` timestamp checks and SQLite replay nonces.
- Remote relay traffic requires `RELAY_TOKEN` (`>= 32` chars, fail-closed `503`/`401`, SHA-256 `timingSafeEqual`), supports optional `X-Relay-Room` isolation, enforces `https://`/`wss://` only, and wraps tunneled HTTP and telemetry payloads in **application-layer E2EE v1** (ephemeral P-256 ECDH + HMAC-SHA256 HKDF + AES-256-GCM; plaintext `POST /pair` over relay is rejected with `403 E2EE_REQUIRED`).
- Windows secrets (`photo.key`, `key.pem`, `e2ee.key`, `relay.json`) are DPAPI-protected inside `C:\ProgramData\LaptopControl\` with a protected DACL (`SYSTEM` + `Administrators` only; `helper.token` read-only for interactive user).
- Loopback IPC requires `X-Helper-Token` plus an in-memory server-side `X-Unlock-Token` after PIN unlock for sensitive/mutating actions (including emergency `POST /internal/unpair`).
- Photos are encrypted at rest with `LCP2` AES-256-GCM (`*.bin`, photo ID bound as AAD) and pruned daily; `notice_shown` records the real toast delivery result (no longer hardcoded).
- Current local Windows binaries and APK still require Authenticode / Android release signing before public distribution; see `FULL_SECURITY_AND_A11Y_AUDIT_REPORT.md` and `UNCONFIRMED_SECURITY_AND_A11Y_ITEMS.md` for details.

---

## ⚠️ Limitations

- A sleeping or powered-off laptop cannot receive commands.
- Camera capture may not work while the Windows lock screen is active.
- Some laptops do not expose CPU temperature sensors to `sysinfo`.
- Terms & conditions text shown in the Windows setup wizard is a draft for legal review.

---

## 📄 License

No license has been chosen yet.
