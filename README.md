<div align="center">
  <img src="design/leash-logo.svg" alt="Leash: Laptop Control" width="220" />

  <h3>Your laptop, in your hand.</h3>
  <p>
    Control, monitor, and protect your Windows 11 laptop from Android over local Wi-Fi or a Cloudflare Worker relay — backed by hardware Keystore signing and a 24/7 Rust Windows service.
  </p>

  <p>
    <img src="https://img.shields.io/badge/Android-Kotlin%20%2B%20Compose-141413?style=flat-square" alt="Android Kotlin Compose" />
    <img src="https://img.shields.io/badge/Windows%2011-Rust%20%2B%20Tauri%20v2-141413?style=flat-square" alt="Windows 11 Rust Tauri" />
    <img src="https://img.shields.io/badge/Relay-Cloudflare%20Workers-141413?style=flat-square" alt="Cloudflare Workers" />
    <img src="https://img.shields.io/badge/Web-React%20%2B%20Vite%20%2B%20Tailwind-141413?style=flat-square" alt="React Vite Tailwind" />
  </p>
</div>

---

## Architecture Overview

Leash separates **unattended system control** (Session 0 Windows Service), **interactive user-session tasks** (Session 1 desktop UI, webcam capture, lock screen, toast notices), **remote NAT traversal** (Cloudflare Worker + Durable Object outbound tunnel), and **hardware-backed mobile authorization** (Android Keystore ECDSA P-256 + `BiometricPrompt`).

```mermaid
flowchart LR
    Phone["Android App (Kotlin + Compose)<br/>Keystore ECDSA P-256 · BiometricPrompt"]
    CF["Cloudflare Worker + Durable Object<br/>(/relay/agent, /live, HTTPS tunnel)"]
    Svc["Windows Service (agent-service.exe)<br/>Session 0 · Axum TLS :8443 · SQLite · AES-256-GCM"]
    UI["Desktop App (Tauri v2 / agent-helper)<br/>Session 1 · Setup Wizard · Dashboard · Webcam"]
    Sec["Windows Security Log<br/>Event ID 4625 Watcher"]

    Phone -- "Local Wi-Fi / Hotspot<br/>Pinned TLS + mDNS" --> Svc
    Phone -- "Remote (4G/5G/Away)<br/>HTTPS + WSS /live" --> CF
    Svc -- "Outbound WSS /relay/agent<br/>(X-Relay-Token)" --> CF
    Svc <-- "Loopback IPC 127.0.0.1:8444<br/>(Bearer helper.token)" --> UI
    Sec -- "Failed Logon (30s cooldown)" --> Svc
```

### How Requests Flow

1. **Endpoint Discovery ([ConnectionManager.kt](android/app/src/main/java/com/laptopcontrol/app/network/ConnectionManager.kt)):**
   - Probes saved local address + mDNS (`_laptopcontrol._tcp.local.`) using **SHA-256 pinned TLS** ([PinnedTlsClient.kt](android/app/src/main/java/com/laptopcontrol/app/network/PinnedTlsClient.kt)).
   - Automatically falls back to the **Cloudflare Worker Relay** over standard HTTPS/WSS when off the local network.
2. **Remote Tunnel ([relay/src/index.ts](relay/src/index.ts) & [relay.rs](agent/agent-service/src/relay.rs)):**
   - `agent-service` opens a persistent outbound WebSocket (`wss://<worker>/relay/agent`) with 20-second keep-alive pings — **zero router port forwarding** required.
   - HTTP requests from Android are forwarded as `http_request` envelopes into `agent-service`'s Axum router; 2-second telemetry ticks stream over `wss://<worker>/live`.
3. **Session 0 ↔ Session 1 Split ([ipc.rs](agent/agent-service/src/ipc.rs)):**
   - `agent-service` runs 24/7 as `LocalSystem` (`LaptopControlService`) managing TLS, SQLite, power timers, Event ID 4625 monitoring, and AES-256-GCM photo storage.
   - Because Session 0 cannot access the desktop webcam or `LockWorkStation`, the signed-in desktop helper polls `127.0.0.1:8444` with a local `helper.token` to execute workstation locks, show Windows toast notices, and capture webcam frames.

---

## Security Model

| Layer | Mechanism | File(s) |
| :--- | :--- | :--- |
| **Pairing** | One-time QR secret (`lc://pair?...`) with short TTL & fingerprint pinning | [store.rs](agent/agent-service/src/store.rs), [QrPayloadParser.kt](android/app/src/main/java/com/laptopcontrol/app/network/QrPayloadParser.kt) |
| **Command Auth** | Per-request ECDSA P-256 signature (`METHOD \| PATH \| TS \| NONCE \| SHA256(BODY)`) | [auth.rs](agent/agent-service/src/auth.rs), [DeviceKeyManager.kt](android/app/src/main/java/com/laptopcontrol/app/security/DeviceKeyManager.kt) |
| **Replay Protection** | Timestamp window check + SQLite nonce deduplication | [auth.rs](agent/agent-service/src/auth.rs) |
| **Biometric Gate** | Android Keystore key requires `BiometricPrompt` before signing sensitive commands | [BiometricHelper.kt](android/app/src/main/java/com/laptopcontrol/app/security/BiometricHelper.kt) |
| **Relay Isolation** | `RELAY_TOKEN` only authenticates the Worker tunnel — it **cannot** issue commands | [relay/src/index.ts](relay/src/index.ts) |
| **Photo Privacy** | Encrypted at rest with **AES-256-GCM** (`photo.key`); always displays a Windows notice | [photos.rs](agent/agent-service/src/photos.rs) |
| **Power Allowlist** | Strict enum (`lock`, `sleep`, `restart`, `shutdown`) — no arbitrary shell execution | [power.rs](agent/agent-service/src/power.rs) |

---

## API & WebSocket Surface

| Endpoint | Auth | Purpose |
| :--- | :--- | :--- |
| `GET /health` | Public | Liveness probe (`{"status":"ok"}`) |
| `POST /pair` | One-time token | Registers phone device ID & SPKI public key |
| `GET /status` | Signed | Snapshot of telemetry, uptime, and scheduled power timer |
| `GET /live` | Signed (WS) | Real-time 2-second telemetry stream |
| `POST /power` / `DELETE /power` | Signed | Immediate or timed power action / cancel timer |
| `POST /camera` | Signed | Queues webcam capture in Session 1 and stores encrypted JPEG |
| `GET /photos` / `GET\|DELETE /photos/:id` | Signed | Lists, decrypts, or deletes stored snapshots |
| `GET /activity` | Signed | Recent command and security event log |

---

## Design System

Leash uses a unified editorial palette across Android, Desktop, and Web ([design/leash-tokens.json](design/leash-tokens.json)):

- **Surfaces:** Canvas `#faf9f5`, Oat Card `#f5f4ed` (`16px` radius, flat — no shadows, gradients, or blur), Strong Surface `#e8e6dc`, Hairline `#dedcd1` / `#c2c0b6`
- **Ink & Text:** Ink `#141413`, Charcoal `#30302e`, Muted `#5e5d59`
- **Typography:** `Inter` (UI & bold heading lead), `Source Serif 4` (editorial statements), `JetBrains Mono` (uppercase codes & timers)

---

## Repository Structure

```text
Leash/
├── android/      # Kotlin + Jetpack Compose Android app
├── agent/        # Rust workspace: agent-service, agent-helper, and Windows installer
├── desktop/      # Tauri v2 + React + TypeScript + Tailwind desktop app
├── relay/        # Cloudflare Worker + Durable Object WebSocket relay
├── site/         # React + TypeScript + Vite + Tailwind download website
├── design/       # Shared design tokens, SVG logo, and favicon
└── docs/         # Architecture notes and UI screenshots
```

---

## Quick Start & Build Commands

### 1. Cloudflare Worker Relay (`relay/`)
```powershell
cd relay
npm install
npx wrangler login
npx wrangler secret put RELAY_TOKEN
npx wrangler deploy
```

### 2. Rust Service & Installer (`agent/`)
```powershell
cd agent
cargo test --workspace
cargo build --release -p agent-service -p agent-helper
cargo build --release -p installer
```

### 3. Desktop UI (`desktop/`)
```powershell
cd desktop
npm install
npm run build
```

### 4. Android App (`android/`)
```powershell
cd android
.\gradlew.bat testDebugUnitTest assembleDebug
```

### 5. Download Website (`site/`)
```powershell
cd site
npm install
npm run build
```
