<div align="center">
  <img src="design/leash-logo.svg" alt="Leash" width="200" />
  <br />
  <h3>Your laptop, always within reach.</h3>
  <p>Control your own Windows 11 laptop from your Android phone, nearby or far away.</p>

  <p>
    <img src="https://img.shields.io/badge/Rust-laptop-141413?style=flat-square" alt="Rust laptop" />
    <img src="https://img.shields.io/badge/Kotlin-Android-30302e?style=flat-square" alt="Kotlin Android" />
    <img src="https://img.shields.io/badge/Cloudflare-relay-5e5d59?style=flat-square" alt="Cloudflare relay" />
    <img src="https://img.shields.io/badge/status-in%20development-87867f?style=flat-square" alt="Status: in development" />
  </p>

  <p>
    <a href="#-features">Features</a> ·
    <a href="#-architecture">Architecture</a> ·
    <a href="#-project-structure">Structure</a> ·
    <a href="#-getting-started">Setup</a> ·
    <a href="#-security">Security</a>
  </p>
</div>

> **Note:** Leash is in active development. The Tauri desktop UI (`desktop/`) and download site (`site/`) currently run on mock data while the Rust background service (`agent/`), Cloudflare Worker (`relay/`), and Android app (`android/`) are implemented and unit-tested.

---

## ✨ Features

| Area | What you can do |
| :--- | :--- |
| **Power** | Lock, sleep, restart, shut down, timed actions |
| **Performance** | Live CPU, RAM, battery and temperature |
| **Camera** | Photo on tap, or after a wrong Windows password (Event ID 4625) |
| **Security** | QR pairing and fingerprint verification (Android Keystore ECDSA P-256) |
| **Connection** | Local Wi-Fi or hotspot (pinned TLS + mDNS), or a Cloudflare Worker relay |

---

## 🏗 Architecture

```mermaid
flowchart LR
    subgraph Phone["Android app (Kotlin)"]
        UI[Compose UI] --> Key[Keystore + fingerprint]
    end
    subgraph Cloud["Cloudflare"]
        Relay[Worker + Durable Object]
    end
    subgraph Laptop["Windows 11 laptop"]
        Service[Rust service: agent-service]
        Helper[Session helper & Tauri UI]
        Service <--> Helper
        Service --> OS[Power, sensors & Event 4625]
        Helper --> Cam[Camera and screen lock]
    end
    Key <-- "internet (HTTPS / WSS)" --> Relay
    Relay <-- "outbound WSS" --> Service
    Key <-. "local network (pinned TLS + mDNS)" .-> Service
```

The background service (`agent-service`) starts at boot as a Windows Service (Session 0). The session helper (`agent-helper` / `desktop` Tauri UI) runs after sign-in (Session 1) over loopback IPC (`127.0.0.1:8444`) and handles desktop-session tasks such as webcam capture, workstation lock, and toast notices.

### Pairing

```mermaid
sequenceDiagram
    participant L as Laptop
    participant R as Relay
    participant P as Phone
    L->>R: Connect with relay URL and X-Relay-Token
    R-->>L: WebSocket connected
    L->>L: Show QR with one-time secret & cert fingerprint
    P->>L: Scan QR code
    P->>R: POST /pair with device ID & ECDSA public key
    R->>L: Forward pairing request
    L-->>P: Paired (public key pinned in SQLite)
```

---

## 📁 Project structure

```text
Leash/
├── agent/                  # Rust workspace (Windows 11)
│   ├── agent-service/      # 24/7 SCM service: Axum TLS, auth, power, telemetry, photos, relay
│   ├── agent-helper/       # Session-1 tray helper: webcam capture, lock, notices
│   └── installer/          # Standalone Windows 11 installer (UAC + SCM + firewall)
├── desktop/                # Tauri v2 + React + TypeScript + Tailwind UI (mock stage)
├── android/                # Kotlin + Jetpack Compose Android app
│   └── app/src/main/java/com/laptopcontrol/app/{data,network,security,ui}/
├── relay/                  # Cloudflare Worker + Durable Object WebSocket relay
├── site/                   # React + TypeScript + Vite + Tailwind download website
├── design/                 # Shared design tokens (leash-tokens.json), logo & favicon
├── docs/                   # Architecture notes and UI screenshots
└── README.md
```

---

## 🚀 Getting started

You need: **Windows 11**, **Rust (MSVC)**, **Visual Studio C++ Build Tools**, **Node.js**, **Android Studio / SDK**, and a **Cloudflare** account.

### Verified build & test commands

```powershell
# 1. Rust service, helper & installer (7 unit tests)
cd agent
cargo test --workspace
cargo build --release -p agent-service -p agent-helper
cargo build --release -p installer

# 2. Android app (unit tests + debug APK)
cd ..\android
.\gradlew.bat testDebugUnitTest assembleDebug

# 3. Desktop UI (TypeScript + Vite)
cd ..\desktop
npm install
npm run build

# 4. Download website (TypeScript + Vite)
cd ..\site
npm install
npm run build

# 5. Cloudflare Worker relay
cd ..\relay
npm install
npx wrangler login
npx wrangler secret put RELAY_TOKEN
npx wrangler deploy
```

---

## 🔒 Security

- Use Leash only on devices you own.
- Commands are signed by the paired phone's Android Keystore ECDSA P-256 key, checked against replay nonces, and encrypted in transit.
- The Cloudflare `RELAY_TOKEN` alone cannot control the laptop.
- Photos are encrypted at rest with AES-256-GCM (`photo.key`), and the laptop shows a Windows toast notice for every photo and remote command.

---

## ⚠️ Limitations

- A sleeping or powered-off laptop cannot receive commands.
- Camera capture may not work while the Windows lock screen is active.
- Some laptops do not expose CPU temperature sensors to `sysinfo`.

---

## 🗺 Roadmap

- [x] UI design and mock screens (`android/`, `desktop/`, `site/` built & visually verified)
- [x] Pairing and relay (`agent-service` pairing/replay tests + Cloudflare Worker relay)
- [x] Power controls (`power_allowlist_schedule_and_cancel` unit test)
- [x] Performance monitoring (`sysinfo` telemetry & WebSocket stream)
- [x] Camera (`photos_encrypt_at_rest_cooldown_and_prune`, IPC upload tests & `nokhwa` capture)
- [ ] Tauri desktop backend integration & unified final installer/APK release

---

## 📄 License

No license has been chosen yet.
