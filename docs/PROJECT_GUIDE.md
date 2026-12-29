# Leash — Complete Project Guide

> **Tagline:** *Your laptop, in your hand.*  
> Control your own Windows 11 laptop from your Android phone — over local Wi-Fi/hotspot without internet, or remotely through a Cloudflare Worker WebSocket relay.

---

## 1. Quick Reference

| Item | Value |
| :--- | :--- |
| **Product name** | **Leash** *(formerly LaptopControl / Niyo)* |
| **Repository** | https://github.com/ayushkumarjha-dev/Leash |
| **Download website** | https://leash-app.pages.dev/ |
| **Current release tag** | `v2.1.0` |
| **Windows installer** | `Leash-Setup.exe` *(installs `Leash.exe` + `LeashService.exe` into `C:\Program Files\Leash\`)* |
| **Android APK** | `Leash-Android.apk` *(Android 8.0+ / API 26+, currently debug-signed)* |
| **Windows desktop stack** | Pure native Rust (`eframe`/`egui` + `windows-service` + `tokio` + `axum` + `rustls` + `rusqlite`) — *not Tauri* |
| **Android stack** | Kotlin, Jetpack Compose, Material 3, CameraX + ML Kit, Android Keystore, BiometricPrompt, OkHttp, DataStore |
| **Cloud relay stack** | Cloudflare Worker + Durable Object WebSocket Hibernation (`relay/src/index.ts`) |
| **Website stack** | React 19, TypeScript, Vite 6, Tailwind CSS 4 (Cloudflare Pages) |
| **AppUserModelID (Windows)** | `Leash.Desktop` |
| **Windows Service name** | `LaptopControlService` *(DisplayName: `Leash Background Service`)* |
| **Network ports** | TCP `8443` (HTTPS/WSS device API, Private firewall profile, `program=` + `localsubnet`), TCP `8444` (loopback IPC with `X-Helper-Token` + `X-Unlock-Token`), single-instance wake via Win32 `Local\LeashWakeEvent` |
| **Local data directory** | `C:\ProgramData\LaptopControl\` *(removed completely on Uninstall)* |

> **Security reminder:** Never commit `RELAY_TOKEN`, Cloudflare API tokens, `relay.json`, `helper.token`, `*.pem`, `*.key`, `*.db`, or Android keystores to Git. All are excluded in [.gitignore](../.gitignore).

---

## 2. System Architecture

```mermaid
flowchart LR
    subgraph Phone["Android App (Kotlin + Compose)"]
        UI[Dashboard / Performance / Camera / Settings]
        Bio[BiometricPrompt + Screen Lock]
        KS[Android Keystore ECDSA P-256]
        UI --> Bio --> KS
    end

    subgraph Cloud["Cloudflare Edge"]
        Worker[Worker: X-Relay-Token Gate]
        DO[Durable Object: RelayRoom<br/>WebSocket Hibernation + ping/pong Auto-Response]
        Worker --> DO
    end

    subgraph Laptop["Windows 11 Laptop"]
        subgraph S0["Session 0 · Windows Service"]
            Svc["LeashService.exe<br/>(agent-service)"]
            DB[(SQLite + AES-256-GCM Photos)]
            OS[Power / sysinfo / Event ID 4625 / mDNS]
            Svc --> DB
            Svc --> OS
        end
        subgraph S1["Session 1 · User Desktop"]
            Helper["Leash.exe<br/>(agent-helper · eframe UI + Tray)"]
            Cam[Webcam Capture / LockWorkStation / Toasts]
            Helper --> Cam
        end
        Svc <-->|"Loopback IPC 127.0.0.1:8444<br/>X-Helper-Token"| Helper
    end

    KS <-->|"HTTPS / WSS<br/>(relay /health verifies agent_online)"| DO
    DO <-->|"Outbound WSS /relay/agent<br/>text ping/pong"| Svc
    KS <-.->|"Direct LAN / Hotspot<br/>Pinned TLS :8443 + mDNS"| Svc
```

### Why two Windows processes exist

- **Session 0 (`LeashService.exe`):** Runs as `LocalSystem` at boot before user sign-in. Hosts the TLS server, relay WebSocket client, SQLite store, Argon2id PIN verification, single-phone enforcement, replay nonce tracking, `sysinfo` telemetry, Event ID 4625 monitoring, mDNS advertising, and power commands (`sleep`, `restart`, `shutdown`, timers).
- **Session 1 (`Leash.exe`):** Runs inside the signed-in user's desktop session. Provides the native setup wizard, PIN lock screen, single-device dashboard, system tray icon, webcam capture (`nokhwa`), workstation lock (`LockWorkStation`), and Windows toast notifications. Closing/hiding or re-locking the window **never** stops the relay connection, remote commands, or camera queue.

### Pairing sequence

```mermaid
sequenceDiagram
    participant L as Laptop (Leash.exe + LeashService.exe)
    participant R as Cloudflare Relay
    participant P as Android Phone
    L->>L: 1. Accept Terms & conditions (draft)
    L->>R: 2. Probe wss://.../relay/agent with X-Relay-Token
    R-->>L: 101 Switching Protocols (verified)
    L->>L: Hash & save 6-digit PIN (Argon2id)
    L->>L: 3. Display 60s rotating QR (host, token, SHA-256 cert fp, relay URL)
    P->>P: Confirm Device info checkbox & scan QR (CameraX + torch)
    P->>P: Prompt fingerprint / screen lock
    P->>R: POST /pair (token, device_id, device_name, device_model, P-256 SPKI)
    R->>L: Forward /pair over outbound WS
    L->>L: Enforce 1 phone max (409 ALREADY_PAIRED) & consume 60s token
    L-->>P: 200 OK (paired: true)
    L->>L: Show "Successfully connected to [device]" -> Dashboard
```

### Fast parallel connection sequence (Android launch)

```mermaid
sequenceDiagram
    participant App as Android App
    participant Bio as BiometricPrompt
    participant LAN as Laptop (Pinned TLS :8443)
    participant Relay as Cloudflare Relay
    App->>Bio: Launch -> show fingerprint prompt only
    par Unauthenticated pre-warm (ZERO protected data sent)
        App->>LAN: GET /health (saved local IP, pinned SHA-256 cert, no redirects)
        App->>LAN: mDNS _laptopcontrol._tcp. -> GET /health (pinned cert)
        App->>Relay: GET /health (wins ONLY if HTTP 200 & agent_online: true)
    end
    Bio-->>App: Fingerprint verified
    App->>App: Show Dashboard immediately with cached values + timestamp
    App->>LAN: Signed GET /status + WS /live (upgrades to Local if relay won first)
```

---

## 3. Repository Structure

```text
f:\Laptop\
├── agent/                          # Rust Cargo workspace (Windows 11)
│   ├── Cargo.toml
│   ├── assets/                     # Embedded Windows icons
│   │   ├── leash.ico               # Multi-res ICO (16, 24, 32, 48, 64, 256 px)
│   │   ├── leash-256.png           # 256x256 PNG
│   │   ├── leash-64.rgba           # Window/taskbar icon (eframe with_icon)
│   │   └── leash-32.rgba           # System tray icon (+ status dot)
│   ├── fonts/
│   │   ├── SourceSerif4.ttf
│   │   └── JetBrainsMono.ttf
│   ├── agent-service/              # Windows SCM background service (LeashService.exe)
│   │   ├── build.rs                # Embeds leash.ico + PE VERSIONINFO via rc.exe
│   │   └── src/
│   │       ├── main.rs             # Service/CLI entrypoint + unit tests (16 passed in agent-service)
│   │       ├── win_service.rs      # Windows Service Control Manager integration
│   │       ├── api.rs              # Axum HTTPS/WSS router (/health, /pair, /status, /live, /power, /camera, /photos)
│   │       ├── auth.rs             # ECDSA P-256 signature + timestamp + nonce verification
│   │       ├── store.rs            # SQLite DB, 60s tokens, 1-phone lock, Argon2id PIN + lockout, activity log
│   │       ├── ipc.rs              # Loopback 127.0.0.1:8444 IPC + LAN IP detection (skips VPN/WARP)
│   │       ├── relay.rs            # Outbound WSS relay client, [1,2,5,10]s backoff, ping/pong, sleep/IP watcher
│   │       ├── telemetry.rs        # sysinfo CPU/RAM/battery/temp broadcast every 2s
│   │       ├── power.rs            # Strict allow-list power actions + timed scheduling/cancel
│   │       ├── photos.rs           # AES-256-GCM encrypted photo storage, cooldown & retention pruning
│   │       ├── camera_queue.rs     # Pending manual & Event 4625 capture queue
│   │       ├── event_watcher.rs    # Windows Security Event ID 4625 failed-logon watcher
│   │       ├── mdns.rs             # _laptopcontrol._tcp.local. LAN advertisement
│   │       └── tls.rs              # Self-signed TLS identity & SHA-256 fingerprint
│   ├── agent-helper/               # Native desktop app & tray helper (Leash.exe)
│   │   ├── build.rs                # Embeds leash.ico + PE VERSIONINFO via rc.exe
│   │   └── src/
│   │       ├── main.rs             # Named mutex single-instance, Local\LeashWakeEvent wake, silent --background, re-lock
│   │       ├── ui.rs               # Terms, Cloud+PIN, 60s QR ring, Connected, PIN Lock, single-device Dashboard
│   │       ├── theme.rs            # Warm-ivory & ink design tokens + bundled fonts
│   │       ├── tray.rs             # Leash logo tray icon + status dot
│   │       ├── ipc_client.rs       # X-Helper-Token loopback HTTP client
│   │       ├── camera.rs           # nokhwa MSMF webcam JPEG capture
│   │       └── platform.rs         # Windows toast notifications & reduced-motion check
│   └── installer/                  # Unified standalone setup & uninstaller (Leash-Setup.exe)
│       ├── build.rs                # Embeds release agent-service.exe, agent-helper.exe, leash.ico & VERSIONINFO
│       └── src/
│           ├── main.rs             # Install, progress + 4 feature cards, Open Leash, Uninstall confirm UI
│           └── ops.rs              # C:\Program Files\Leash, shortcuts, App Paths, AUMID, startup cleanup, full wipe
├── android/                        # Kotlin + Jetpack Compose Android app
│   └── app/src/main/
│       ├── res/font/               # inter_{regular,medium,semibold,bold}.ttf, source_serif_4.ttf, jetbrains_mono.ttf
│       └── java/com/laptopcontrol/app/
│           ├── MainActivity.kt     # FragmentActivity + BiometricPrompt + 60s background re-lock
│           ├── data/               # PairingPreferences.kt (DataStore: pairing, cached telemetry, pending deletes)
│           ├── network/            # ConnectionManager.kt, PinnedTlsClient.kt, MdnsDiscovery.kt, LaptopApiClient.kt, QrPayloadParser.kt
│           ├── security/           # DeviceKeyManager.kt (Keystore ECDSA P-256), BiometricHelper.kt
│           └── ui/
│               ├── MainViewModel.kt
│               ├── navigation/     # LaptopControlNavHost.kt
│               ├── components/     # BottomNavBar, StatusChips, HoldToConfirmButton, LineChart, LeashComponents
│               ├── model/          # UiModels.kt (zero MockData)
│               ├── theme/          # Color.kt, Type.kt, Theme.kt, Spacing.kt, Motion.kt
│               └── screens/        # splash, welcome (DeviceInfo + Scanner + Fingerprint), unlock, home (Dashboard), performance, camera, settings
├── relay/                          # Cloudflare Worker + Durable Object
│   ├── wrangler.toml
│   └── src/index.ts                # RelayRoom hibernation, ping/pong auto-response, /health agent_online
├── site/                           # Download website (React + TS + Vite + Tailwind)
│   ├── public/
│   │   ├── favicon.svg
│   │   ├── _redirects              # SPA routing for Cloudflare Pages
│   │   └── releases/               # Real v2.1.0 Windows screenshots (win-installer, win-terms, win-cloud-pin)
│   └── src/
│       ├── App.tsx                 # View Transitions + scroll-reveal IntersectionObserver fallback
│       ├── styles.css              # Warm-ivory tokens, scroll-driven animations, accordion transitions
│       ├── components/             # Layout.tsx, ReleaseShowcase.tsx
│       └── pages/                  # HomePage, FeaturesPage, GuidePage, DownloadPage, FaqPage
├── design/                         # Shared brand source files
│   ├── leash-logo.svg
│   ├── leash-favicon.svg
│   └── leash-tokens.json
├── docs/
│   ├── architecture.md
│   ├── PROJECT_GUIDE.md            # This file
│   └── screenshots/                # Earlier reference screenshots
└── README.md
```

---

## 4. Windows 11 App Flows & Behavior

### Installer (`Leash-Setup.exe`)
- **Fresh install:** Welcome screen with a single **Install** button → real progress bar with 4 staggered feature cards (*Power control*, *Performance*, *Camera*, *Security*) → completion screen with **Open Leash**.
- **Installed layout (`C:\Program Files\Leash\`):**
  - `Leash.exe` (`agent-helper`)
  - `LeashService.exe` (`agent-service`)
  - `Leash-Uninstall.exe` (copy of installer)
  - `leash.ico`
- **Windows integration:**
  - Start Menu shortcut: `C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Leash.lnk` (makes Windows Search show **Leash · App**, not an `.exe`).
  - Public Desktop shortcut: `C:\Users\Public\Desktop\Leash.lnk`.
  - `HKLM\Software\Microsoft\Windows\CurrentVersion\App Paths\Leash.exe`
  - `HKCU\Software\Classes\AppUserModelId\Leash.Desktop` (`DisplayName = Leash`, `IconUri = C:\Program Files\Leash\leash.ico`)
  - `HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Leash` (`DisplayName`, `DisplayIcon`, `Publisher`, `DisplayVersion`, `EstimatedSize`, `UninstallString`)
  - Single startup entry: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Leash` → `"C:\Program Files\Leash\Leash.exe" --background`
- **Surgical startup cleanup:** On install and uninstall, removes only entries whose target path matches strict canonical install-directory prefixes (`\Program Files\Leash\`, `\Program Files\LaptopControl\`, `\Program Files\Niyo\`, exact known helper executables) — never broad bare names or substring matches — across:
  - `HKCU`/`HKLM` `Run` & `RunOnce`, `HKLM\WOW6432Node\Run`
  - `HKCU`/`HKLM` `Explorer\StartupApproved\Run`
  - User & Common Startup folders (`*.lnk`)
  - Windows Scheduled Tasks
- **Full uninstall:** Confirmation screen removes the Windows Service, shortcuts, registry keys, firewall rule (`Leash HTTPS (Private)`), installed binaries, legacy `C:\Program Files\LaptopControl\`, and all stored secrets/data in `C:\ProgramData\LaptopControl\`.

### Desktop App (`Leash.exe`)
- **First launch:**
  1. **Terms & conditions** *(draft legal text marked for review)* — scrollable; **Continue** disabled until accepted.
  2. **Cloudflare Relay & 6-digit PIN** — Relay URL, relay token, PIN, Confirm PIN, show/hide toggles, inline validation; **Continue** probes the relay live before hashing and saving the Argon2id PIN.
  3. **QR pairing** — 224 px QR on white tile with animated 60-second circular countdown ring; auto-rotates every 60s and invalidates old tokens immediately; shows waiting pulse and offline retry states.
  4. **Connected** — `"Successfully connected to [Android device name]"` + **Continue to Dashboard**.
  5. **Dashboard** — shows **only** the paired phone (name, model, status, last seen, connection type) + note that changing phones requires uninstalling and reinstalling. No sidebar, relay editor, QR page, Add device, or Revoke.
- **Later launches:** Opens **PIN screen only** (Argon2id verified via IPC). After 5 wrong tries, enforces increasing delays: **30s → 60s → 120s → 300s → 600s**. Resetting a forgotten PIN requires uninstalling and reinstalling.
- **Silent startup & single instance:**
  - `--background` starts hidden (`ShowWindow(SW_HIDE)` workaround for `eframe 0.29` on Windows) — zero visible window or taskbar button.
  - Named mutex (`Local\LeashDesktopSingleInstance`) prevents duplicates. A second `--background` exits silently; a second interactive launch wakes the existing window via Win32 `Local\LeashWakeEvent` straight to the **PIN screen**.
  - Closing the window hides it and re-locks to the **PIN screen** without stopping `LeashService.exe`, the relay, remote commands, or camera capture.
  - Tray menu (`Open Leash`, `Pause remote access`, `Quit Leash`) runs on a dedicated watcher thread so it works even while hidden. `Quit Leash` exits only `Leash.exe`, leaving `LeashService.exe` running.

### Runtime data directory (`C:\ProgramData\LaptopControl\`)

| File / Folder | Purpose |
| :--- | :--- |
| `laptopcontrol.db` | SQLite DB: paired device, 60s tokens, replay nonces, Argon2id PIN hash & lockout state, settings, activity log, photo metadata |
| `relay.json` | Saved Cloudflare Worker relay URL and token *(never commit)* |
| `helper.token` | Per-run 256-bit random IPC token required in `X-Helper-Token` header *(never commit)* |
| `cert.pem` / `key.pem` | Laptop self-signed TLS certificate & private key *(never commit)* |
| `photo.key` | 256-bit AES-GCM key encrypting captured photos *(never commit)* |
| `photos/` | Encrypted JPEG files (`*.bin`, `LCP2` AES-256-GCM with photo ID AAD), pruned daily after configured retention days (default 14) |

---

## 5. Android App Flows & Behavior

- **First launch:**
  1. **Device info** — explains power/camera/one-phone rules, shows real `Build.MANUFACTURER` + `Build.MODEL` + Android version; **Continue** disabled until checkbox is checked.
  2. **Scanner** — full-screen live CameraX + ML Kit QR viewfinder with framed target and torch toggle; distinct states for permission denied, expired/invalid code (`401 PAIR_TOKEN_INVALID`), and laptop already paired (`409 ALREADY_PAIRED`).
  3. **Fingerprint** — system `BiometricPrompt` with `DEVICE_CREDENTIAL` fallback; runs `POST /pair` **only after auth succeeds**.
- **Later launches:** Shows **only** the fingerprint/screen-lock prompt (no laptop name or telemetry visible beforehand). Pre-warms unauthenticated `/health` race while the prompt is open; opens Dashboard immediately on unlock with cached values labelled with their timestamp, then swaps to live data.
- **No permanent notification / no background service:** Connects only while the app is open.
- **Tabs (`Dashboard`, `Performance`, `Camera`, `Settings`):**
  - **Dashboard:** Laptop name, `Live` / `Connecting` / `Laptop offline` chip, connection type (`Local Wi-Fi` / `Cloud relay`), 2×2 cards (CPU, RAM, Battery, Temperature with `Unavailable` when missing), Lock / Sleep / Restart / Shutdown / Timer buttons (`Restart` & `Shutdown` press-and-hold; fingerprint before sensitive actions), Sending/Done/Failed + Retry states, disabled when offline.
  - **Performance:** Ink line charts on flat oat cards (`1 min`, `5 min`, `15 min` pills), zero mock fallback data.
  - **Camera:** **Take photo** with progress & error/retry, newest photo large + date-grouped 2-column grid (`Today`, `Yesterday`, date), `All` / `Manual` / `Wrong password` filters, full-screen `HorizontalPager` swipe + pinch-zoom viewer, single & multi-select permanent delete with confirmation dialog, offline **`Pending delete`** DataStore queue auto-flushed on reconnect.
  - **Settings:** Hairline rows for paired laptop, command notifications, wrong-password alerts, photo retention (7 / 14 / 30 days), and one-phone uninstall note.

---

## 6. Design System & Brand Assets

Warm-ivory & ink editorial design system (no heavy shadows, gradients, or blur):

| Token | Hex | Usage |
| :--- | :--- | :--- |
| Canvas | `#faf9f5` | Page and app background |
| Card | `#f5f4ed` | Flat oat cards (`16 px` radius) |
| Strong surface | `#e8e6dc` | Active pills, subtle highlights, disabled buttons |
| Ink | `#141413` | Primary buttons (`10 px` radius), headings, borders |
| Charcoal | `#30302e` | Hover state / strong secondary text |
| Muted | `#5e5d59` | Captions, secondary labels |
| Hairline | `#dedcd1` | Dividers, flat card borders |
| Status | `#1f6e43` / `#8a5a00` / `#b3261e` | Online / Warning / Danger (always paired with icon + text) |

- **Typography:** `Inter` (UI), `Source Serif 4` (second sentence of headings), `JetBrains Mono` (uppercase codes & timers).

| Asset | Location |
| :--- | :--- |
| Full logo (SVG) | [design/leash-logo.svg](../design/leash-logo.svg) |
| Favicon / icon (SVG) | [design/leash-favicon.svg](../design/leash-favicon.svg), [site/public/favicon.svg](../site/public/favicon.svg) |
| Design tokens (JSON) | [design/leash-tokens.json](../design/leash-tokens.json) |
| Windows multi-res ICO | [agent/assets/leash.ico](../agent/assets/leash.ico) |
| 256×256 PNG icon | [agent/assets/leash-256.png](../agent/assets/leash-256.png) |
| Runtime RGBA icons | [agent/assets/leash-64.rgba](../agent/assets/leash-64.rgba), [agent/assets/leash-32.rgba](../agent/assets/leash-32.rgba) |

---

## 7. API & IPC Contract

### Device API (`https://<laptop>:8443` or `https://<relay-worker>`)

All endpoints except `/health` and `/pair` require ECDSA P-256 request signing headers:
- `X-Device-Id`, `X-Timestamp` (Unix seconds), `X-Nonce` (unique UUID per request), `X-Signature` (Base64 DER signature over canonical payload `METHOD\nPATH\nTIMESTAMP\nNONCE\nBODY_SHA256`).

| Method & Path | Auth | Notes |
| :--- | :--- | :--- |
| `GET /health` | None | On laptop: `200 {"status":"ok"}` (pinned TLS required). On relay: `200 {"status":"ok","agent_online":true}` only if laptop WS is active; otherwise `503 {"status":"offline","agent_online":false}`. |
| `POST /pair` | 60s token | Stores single P-256 public key + `device_model`. Returns `409 ALREADY_PAIRED` if a phone is already bound, `401 PAIR_TOKEN_INVALID` if expired/used/invalid. |
| `GET /status` | Signed | Laptop name, state (`online`/`paused`), uptime, scheduled power, sensor availability, latest telemetry. |
| `GET /activity` | Signed | Recent activity log entries. |
| `GET /live` (WSS) | Signed | Streams telemetry JSON every 2 seconds (via relay, gated on active client presence). Supports text `"ping"` → `"pong"` edge auto-response on DO. |
| `POST /power` | Signed | Strict allow-list: `lock`, `sleep`, `restart`, `shutdown` with optional `delay_seconds` (restart/shutdown only). |
| `DELETE /power` | Signed | Cancels scheduled timed power action. |
| `POST /camera` | Signed | Queues manual webcam photo for Session 1 helper (`403 CAMERA_DISABLED` when disabled, `503` when paused). |
| `GET /photos` | Signed | Lists encrypted photo metadata. |
| `GET /photos/:id` | Signed | Decrypts and returns JPEG bytes. |
| `DELETE /photos/:id` | Signed | Permanently deletes photo from DB and disk. |

### Loopback IPC (`http://127.0.0.1:8444`)

Requires `X-Helper-Token: <contents of C:\ProgramData\LaptopControl\helper.token>`.

| Method & Path | Purpose |
| :--- | :--- |
| `GET /internal/state` | State snapshot: setup flags, relay status/error, connection type, PIN lockout, 60s QR payload (only while unpaired), paired phone, activity, telemetry |
| `POST /internal/setup/terms` | Saves Terms acceptance |
| `POST /internal/setup/relay-and-pin` | Probes relay URL & token live before hashing & saving Argon2id PIN (`409` if already paired) |
| `POST /internal/pin/verify` | Verifies 6-digit PIN with Argon2id; returns `429` with lockout timer after 5 wrong tries |
| `POST /internal/pairing/refresh` | Rotates 60s QR token (`409 ALREADY_PAIRED` once paired) |
| `POST /internal/devices/:id/revoke` | Always blocked (`403 ONE_PHONE_ONLY`) |
| `POST /internal/settings` | Updates `paused` / `camera_enabled` |
| `POST /internal/relay` | Blocked once paired (`409 ALREADY_PAIRED`) |
| `GET /internal/camera/pending` | Polled by `Leash.exe` for pending webcam capture jobs & `lock_screen` requests |
| `POST /internal/camera/upload` | Uploads base64 JPEG from helper for AES-256-GCM encryption |
| `POST /internal/camera/failed` | Records webcam failure reason & completes waiting phone request |

---

## 8. Security Summary

- **Owner-only use:** Intended strictly for devices you personally own.
- **One phone only:** Enforced atomically in SQLite (`pair_single_device`), returning `409 ALREADY_PAIRED` / `403 ONE_PHONE_ONLY`.
- **Security note (HEAD hardening):** On current `HEAD`, `agent-service` enforces protected DACLs on `C:\ProgramData\LaptopControl\` (`SYSTEM` + `Administrators` only; `helper.token` read-only for interactive user), DPAPI-wraps `photo.key`, `key.pem`, `e2ee.key`, and `relay.json`, uses non-evicting `GET /relay/probe`, enforces E2EE v1 (`X-Leash-E2EE: v1` + encrypted telemetry) over the relay (`403 E2EE_REQUIRED` on plaintext `POST /pair`), requires `X-Unlock-Token` on sensitive IPC routes (incl. emergency `POST /internal/unpair`), and records real `notice_shown` toast delivery outcomes. See [FULL_SECURITY_AND_A11Y_AUDIT_REPORT.md](../FULL_SECURITY_AND_A11Y_AUDIT_REPORT.md) for the pre-fix baseline.
- **Local TLS pinning:** Android strictly checks the laptop's self-signed SHA-256 cert fingerprint before sending any request, with redirects disabled.
- **Replay protection:** Timestamp window + SQLite-persisted unique nonces reject replayed signed requests.
- **PIN protection:** Argon2id hash with escalating lockout delays (`30s / 60s / 120s / 300s / 600s` starting at the 5th wrong attempt).
- **Camera transparency & privacy:** Windows toast notification for every capture; AES-256-GCM encryption at rest; 30-second cooldown for Event ID 4625; retention auto-pruning.
- **Clean wipe on uninstall:** Removes `C:\ProgramData\LaptopControl\` completely.

---

## 9. Build, Test & Deploy Commands

### 1. Windows Rust workspace (`agent/`)
```powershell
cd f:\Laptop\agent
cargo test --workspace
cargo build --release -p agent-service -p agent-helper
cargo build --release -p installer
```
Outputs:
- `agent\target\release\agent-service.exe`
- `agent\target\release\agent-helper.exe`
- `agent\target\release\laptopcontrol-installer.exe` *(stage/publish as `Leash-Setup.exe`)*

### 2. Android app (`android/`)
```powershell
cd f:\Laptop\android
.\gradlew.bat testDebugUnitTest assembleDebug
```
Output:
- `android\app\build\outputs\apk\debug\app-debug.apk` *(stage/publish as `Leash-Android.apk`)*

### 3. Cloudflare Worker relay (`relay/`)
```powershell
cd f:\Laptop\relay
$env:NODE_OPTIONS = "--no-network-family-autoselection --dns-result-order=ipv4first"
.\node_modules\.bin\wrangler.cmd login
.\node_modules\.bin\wrangler.cmd secret put RELAY_TOKEN
.\node_modules\.bin\wrangler.cmd deploy
```

### 4. Download website (`site/`)
```powershell
cd f:\Laptop\site
npm ci
npm run build
# Deploy to Cloudflare Pages:
$env:NODE_OPTIONS = "--no-network-family-autoselection --dns-result-order=ipv4first"
..\relay\node_modules\.bin\wrangler.cmd pages deploy dist --project-name leash-app --branch main
```

### 5. GitHub Release checklist
1. Stage fresh `Leash-Setup.exe` and `Leash-Android.apk` (do **not** upload `agent-service.exe`, `agent-helper.exe`, or `output-metadata.json`).
2. Compute checksums:
   ```powershell
   Get-FileHash .\Leash-Setup.exe, .\Leash-Android.apk -Algorithm SHA256
   ```
3. Create GitHub Release tag (e.g. `v2.1.0`), attach both binaries, and paste notes with sizes and SHA-256 hashes.
4. Update `RELEASE_VERSION`, URLs, and SHA-256 constants in `site/src/components/Layout.tsx`, rebuild `site/`, commit/push, and redeploy Cloudflare Pages.

---

## 10. Debugging & Verification

| Check | Command |
| :--- | :--- |
| Check Windows service | `sc.exe query LaptopControlService` |
| Check running processes | `Get-Process Leash, LeashService -ErrorAction SilentlyContinue` |
| Check relay online status | `Invoke-RestMethod https://<worker>.workers.dev/health` |
| Check local IPC state | `$t=(Get-Content -Raw C:\ProgramData\LaptopControl\helper.token).Trim(); Invoke-RestMethod http://127.0.0.1:8444/internal/state -Headers @{'X-Helper-Token'=$t}` |
| Audit startup entry | `Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -Name Leash` |
| Measure Android connection timings | `adb logcat -s LeashTiming` |
| Check connected Android device | `adb devices` |

### Common issues & fixes
- **Stuck on `Connecting` on Android:** Check relay `/health` returns `agent_online: true`; confirm `LeashService` is running; ensure your phone and laptop are on the latest build (earlier builds probed local VPN IP `172.16.0.2` sequentially before trying relay).
- **Duplicate `Leash.exe` or visible window on boot:** Reinstall using the latest `Leash-Setup.exe` containing the named-mutex lock and Win32 `SW_HIDE` fix.
- **Wrong `e` taskbar icon:** Reinstall using the latest `Leash-Setup.exe` containing the embedded `leash-64.rgba` and `leash-32.rgba` icons.
- **Windows Settings → Startup apps "Open" button:** Windows owns the classic Win32 `Run` row controls in Settings; launch Leash from Start Menu, Windows Search, Desktop, or the system tray to open the PIN screen.
- **Forgotten 6-digit PIN or need to switch phones:** Run `Leash-Setup.exe` (or Settings → Apps → Installed apps → Leash) → **Uninstall**, then reinstall.

---

## 11. Known Limitations & Pending Verification

- **Hardware limitations:** A sleeping or powered-off laptop cannot receive commands; Windows may block webcam capture while the lock screen is active; some laptops do not expose CPU temperature sensors; the Terms text is currently a draft for review.
- **Debug-signed APK:** `Leash-Android.apk` is currently signed with the Android debug keystore (add release signing config in `android/keystore.properties` before public distribution).
- **Verified automatically:** 10/10 Rust `agent-service` tests, Android `testDebugUnitTest assembleDebug`, Cloudflare Worker deploy & live `/health` `agent_online` check, silent `--background` (`vis=False`), single-instance mutex + wake (`vis=True`), real LAN IP detection skipping `CloudflareWARP`, website build & live HTTP `200` checks, and `Leash` icon caption verification.
- **Pending real-device verification:** Measuring the **2-second phone connection target** on a physical Android phone over both Wi-Fi and mobile data (`adb logcat -s LeashTiming`), triggering a live phone command/photo while the desktop window is locked on `PinLock`, full reboot sign-in test, sleep/wake/network-switch reconnect test, and clean reinstall test.

---

## 12. Evolution / Migration Note

- Originally named **LaptopControl** (briefly **Niyo** during UI exploration), finalized as **Leash**.
- Earlier `web/` and Tauri `desktop/` (WebView2) prototypes were removed in favor of the pure native Rust `agent-helper` (`eframe`/`egui`) desktop app and the separate `site/` download website.
- Earlier Tailscale remote-access code was replaced completely with the Cloudflare Worker + Durable Object WebSocket relay (`relay/`).
