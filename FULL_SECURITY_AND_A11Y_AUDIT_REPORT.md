# Leash — Comprehensive Security & Accessibility Audit Report

- **Audit Date:** 28 December 2026
- **Repository:** `f:\Laptop` (`HEAD`: `6fbf899` — *refactor: structure security audit reports and agent ipc client implementation*, 2026-12-28 16:59:34 +0530; tag `v2.1.0`: `d083196`; working tree clean)
- **Companion Report (`NOT FOUND`, `FIXED`, `CANNOT VERIFY`):** [UNCONFIRMED_SECURITY_AND_A11Y_ITEMS.md](file:///f:/Laptop/UNCONFIRMED_SECURITY_AND_A11Y_ITEMS.md)
- **Prior Reports Reconciled (Preserved Unchanged):** [SECURITY_AUDIT_REPORT.md](file:///f:/Laptop/SECURITY_AUDIT_REPORT.md) and [UNCONFIRMED_FINDINGS_REPORT.md](file:///f:/Laptop/UNCONFIRMED_FINDINGS_REPORT.md)
- **Standards Applied:** OWASP Top 10:2021, OWASP MASVS v2 (L2), CWE, WCAG 2.2 Level AA, Windows UI Automation / AccessKit, Android Accessibility Guidelines, ISO/IEC 18004 (QR quiet zone)

> **Constraints Observed:** Strictly read-only & offline audit — no project source files edited, no builds/installers/uninstallers executed, no live servers or remote secrets queried, no actual secret values copied or printed, and no weaponized exploit scripts or attack payloads included.

---

## 1. Executive Summary & Production-Readiness Verdict

### Verdict

> [!CAUTION]
> **DO NOT DISTRIBUTE AS PRODUCTION SOFTWARE.**
>
> - **Security Posture: CRITICAL / HIGH RISK** — 1 Critical (`SEC-01`) and 15 High confirmed/partly-confirmed security findings expose the relay tunnel, single-phone pairing slot, local secrets/encryption keys, elevated installer execution boundary, Android lock-screen gates, and release-artifact integrity.
> - **Accessibility Posture: NON-CONFORMANT (WCAG 2.2 AA & Platform A11Y)** — 2 Critical and 13 High confirmed/partly-confirmed accessibility blockers render core flows unusable or unsafe for screen-reader, keyboard-only, Switch Access, low-vision, and High Contrast users across Android (`HoldToConfirmButton`), Windows desktop (`TextEdit` names/focus/QR fallback), and the website (invisible footer focus ring, incomplete ARIA tabs, route announcements, and misdescribed screenshots).

### Separate Severity Matrices (`CONFIRMED` & `PARTLY CONFIRMED`)

#### Security Findings (`SEC-01` – `SEC-54`)

| Severity | Count | Finding IDs |
| :--- | :---: | :--- |
| **Critical** | **1** | `SEC-01` *(combined relay chain; live `RELAY_TOKEN` state `CANNOT VERIFY`)* |
| **High** | **15** | `SEC-02`, `SEC-03`*, `SEC-04`, `SEC-05`, `SEC-06`, `SEC-07`*, `SEC-08`, `SEC-09`, `SEC-10`, `SEC-11`, `SEC-12`, `SEC-13`, `SEC-14`, `SEC-15`, `SEC-16` |
| **Medium** | **22** | `SEC-17` – `SEC-38` |
| **Low** | **11** | `SEC-39` – `SEC-49` |
| **Informational** | **5** | `SEC-50` – `SEC-54` |
| **Total Security** | **54** | *(plus `NOT FOUND` / `CANNOT VERIFY` items in [UNCONFIRMED_SECURITY_AND_A11Y_ITEMS.md](file:///f:/Laptop/UNCONFIRMED_SECURITY_AND_A11Y_ITEMS.md))* |

*\*`SEC-03` (`F-02`) and `SEC-07` (`F-06`) are confirmed locally; remote GitHub Release `v2.1.0` binaries were not downloaded offline.*

#### Accessibility Findings (`A11Y-AND-*`, `A11Y-DSK-*`, `A11Y-SIT-*`)

| Component | Critical | High | Medium | Low | Informational | Total |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Android (`android/`)** | 1 | 5 | 6 | 3 | 1 | **16** |
| **Windows Desktop (`agent/agent-helper/`)** | 1 | 4 | 6 | 2 | 1 | **14** |
| **Website & Brand (`site/`, `design/`)** | 0 | 4 | 7 | 6 | 1 | **18** |
| **Total Accessibility** | **2** | **13** | **19** | **11** | **3** | **48** |

> [!IMPORTANT]
> **Cross-Platform Systemic Design-Token Defect:** All three UI platforms independently fail **WCAG 2.2 SC 1.4.11 (Non-text Contrast ≥ 3:1)** because shared tokens `#DEDCD1` (`hairline`, `1.10–1.38:1`), `#C2C0B6` (`strongHairline`, `1.46–1.82:1`), `#E8E6DC` (`strongSurface` tracks, `1.13–1.19:1`), and `#F5F4ED` on `#FAF9F5` (`1.05:1`) are used for interactive borders, tracks, and control boundaries (`A11Y-AND-02`, `A11Y-DSK-06`, `A11Y-SIT-09`). Meanwhile, `design/leash-tokens.json` drifts from implementation across all three platforms (`A11Y-AND-16`, `A11Y-DSK-14`, `A11Y-SIT-18`). All active **text** contrast pairs on all three platforms **PASS** WCAG 2.2 SC 1.4.3 (lowest enabled text: `#8A5A00` on `#E8E6DC` = `4.74:1`).

---

## 2. Scope, Methodology & Repository State

### Multi-Agent Independent Audit Coverage
Seven independent, non-anchored read-only specialists audited disjoint shards without reading prior audit reports, followed by a cross-component challenge round (`#19`–`#23`) and synthesis reconciliation:
1. **`sec-agent-svc`**: `agent/agent-service/` (`Cargo.toml`, `build.rs`, all 14 `src/*.rs`).
2. **`sec-helper-inst`**: `agent/agent-helper/`, `agent/installer/`, `agent/scripts/`, plus read-only local Windows host inspection (`icacls`, `Get-AuthenticodeSignature`, `sc.exe qc/sdshow`, `Get-NetFirewallRule`).
3. **`sec-android`**: `android/` (OWASP MASVS v2 L2: manifest, Gradle, Keystore, biometrics, TLS pinning, mDNS, QR parsing, DataStore, UI auth/lock flows).
4. **`sec-relay-site`**: `relay/` (`src/index.ts`, `wrangler.toml`, `dist/`), `site/` (headers, links, build, `public/releases/*.png` visual + PNG chunk inspection, `favicon.svg`).
5. **`a11y-android`**: `android/` + `design/leash-tokens.json` (WCAG 2.2 AA, Android TalkBack/Switch Access, computed relative-luminance contrast table).
6. **`a11y-desktop`**: `agent/agent-helper/`, `agent/assets/`, `agent/fonts/`, `design/leash-tokens.json` (WCAG 2.2 AA, `egui 0.29.1` AccessKit/UIA inspection, `tray-icon 0.19.3`, computed contrast table).
7. **`a11y-site`**: `site/`, `design/` (WCAG 2.2 AA, WAI-ARIA Tabs, keyboard/focus, reduced motion, reflow, computed contrast table).
8. **`auditor-synth`**: Repo state, offline supply-chain audit, local artifact integrity/hashing/signatures, docs accuracy audit, prior-report reconciliation, cross-boundary challenge, and synthesis.

### Repository State & Notable Recent Changes
- **`git status --short`:** Clean working tree (zero uncommitted changes).
- **`HEAD` vs `v2.1.0`:** Prior report cited `HEAD=fe73e69`. Commit **`6fbf899`** (`2026-12-28 16:59:34 +0530`) subsequently committed:
  - `SECURITY_AUDIT_REPORT.md`, `UNCONFIRMED_FINDINGS_REPORT.md`, `docs/PROJECT_GUIDE.md`
  - `agent/installer/src/ops.rs` (`cleanup_app_startup_entries` — **no longer uncommitted**, though still absent from tag `v2.1.0` / `d083196`)
  - `agent/assets/leash-32.rgba`, `leash-64.rgba` and `ViewportBuilder::with_icon(...)` in `agent-helper/src/main.rs:754` and `installer/src/main.rs:696-700`
  - `WAKE_PORT` `48445`, `FindWindowW`, `acquire_single_instance_mutex`, relay hibernation updates, and Android UI refactor (`46 files, +2169/-1181`)
- **Offline Limitations:** No live Cloudflare Worker/Pages inspection, no remote GitHub Release downloads, and no live CVE database queries (`cargo audit`, `npm audit`, OSV/GHSA). Full list and manual verification commands are in [UNCONFIRMED_SECURITY_AND_A11Y_ITEMS.md](file:///f:/Laptop/UNCONFIRMED_SECURITY_AND_A11Y_ITEMS.md).

---

## 3. Prior-Report Reconciliation (`F-01`–`F-11` & `N-01`–`N-08`)

Every single finding ID from [SECURITY_AUDIT_REPORT.md](file:///f:/Laptop/SECURITY_AUDIT_REPORT.md) and [UNCONFIRMED_FINDINGS_REPORT.md](file:///f:/Laptop/UNCONFIRMED_FINDINGS_REPORT.md) is reconciled below:

| Prior ID | Prior Audit Status | Prior Sev. | Reconciled Status | Reconciled Sev. | Mapped ID(s) | Key Change / Reconciliation Note |
| :--- | :---: | :---: | :---: | :---: | :--- | :--- |
| **`F-01`** | CONFIRMED | Critical | **CONFIRMED** *(live `RELAY_TOKEN`: `CANNOT VERIFY`)* | **Critical** | `SEC-01` (`REL-SEC-01`, `REL-SEC-02`) | Cross-review also found `probe_relay()` connects to `/relay/agent` and evicts live agents! Standalone `REL-SEC-01` = High; combined end-to-end chain = **Critical**. |
| **`F-02`** | PARTLY CONFIRMED | High | **PARTLY CONFIRMED** *(remote GH bytes: `CANNOT VERIFY`)* | **High** | `SEC-03` (`HLP-SEC-10`) | **State change:** `cleanup_app_startup_entries` (`ops.rs:263,333,377`) is now **committed** in `HEAD` (`6fbf899`), no longer uncommitted — still absent from tag `v2.1.0` (`d083196`). Runs on **both** install & uninstall. |
| **`F-03`** | CONFIRMED | High | **CONFIRMED** | **High** | `SEC-04` (`SVC-SEC-01`, `HLP-SEC-01`) | Re-verified live `icacls` on `C:\ProgramData\LaptopControl`: inherits `BUILTIN\Users:(RX/WD/AD/WEA/WA)` and `CREATOR OWNER:(F)` across secrets & DB. |
| **`F-04`** | CONFIRMED | High | **CONFIRMED** | **High** | `SEC-05` (`SVC-SEC-03`, `AND-SEC-06`) | Expanded: `save_and_connect`, `load_relay_config`, `probe_relay`, `run_once`, `POST /internal/relay`, and `LaptopApiClient.openLiveWebSocket` lack strict URL parsing / HTTPS-only checks (empty token & SSRF exposure). |
| **`F-05`** | CONFIRMED | High | **CONFIRMED** | **High** | `SEC-06` (`REL-SEC-05`) | Expanded: `toBase64()` quadratic expansion, uncapped `fromBase64()`/`atob()`, unbounded `client` WS count, leaked `pending` timers on synchronous `agent.send()` throw, un-drained `pending` on agent close/replace. |
| **`F-06`** | CONFIRMED | High | **CONFIRMED** *(remote GH bytes: `CANNOT VERIFY`)* | **High** | `SEC-07` (`HLP-SEC-04`, `SIT-SEC-04`) | Re-verified all local EXEs `NotSigned`, APKs debug-signed, SHA-256 mismatches vs `Layout.tsx`. Added: missing `RT_MANIFEST`/DLL hardening, silent `installer/build.rs` icon skip, stale Dec 24 `LaptopControl-Setup.exe`. |
| **`F-07`** | CONFIRMED | High | **CONFIRMED** | **High** | `SEC-08` (`HLP-SEC-08`, `SVC-SEC-11`) | Updated line ref `api.rs:440` (shifted from `435` in `6fbf899`). Added XML-invalid control-char bypass in `xml_escape`, unbounded toast threads, and helper ignoring `paused`. |
| **`F-08`** | CONFIRMED | Medium | **CONFIRMED** | **Medium** | `SEC-18` (`AND-SEC-09`, `AND-SEC-13`) | Expanded: missing `android:dataExtractionRules` (Android 12+ D2D transfer), `clearPairing()` leaves `DEVICE_ID`/names/IPs/cached metrics, `DeviceKeyManager` uses `PURPOSE_VERIFY` & lacks StrongBox/invalidation recovery. |
| **`F-09`** | NOT FOUND | Info | **NOT FOUND** | Info | *Unconfirmed Report §1* | Re-verified `rand 0.8.8` `ThreadRng` is `ReseedingRng<ChaCha12Core, OsRng>` implementing `CryptoRng`; Argon2id salt uses `OsRng`. |
| **`F-10`** | CONFIRMED | Medium | **CONFIRMED** | **Medium** | `SEC-19` (`AND-SEC-10`, `SVC-SEC-15`) | Expanded: missing `leaf.checkValidity()`, non-CT digest comparison, no explicit `ConnectionSpec.RESTRICTED_TLS`, default ~1975–4096 cert lifetime, `pem_to_der` concatenates all blocks, static mDNS `fp` tracking ID. |
| **`F-11`** | PARTLY CONFIRMED | Low | **PARTLY CONFIRMED** *(wildcard CORS: `NOT FOUND`; live headers: `CANNOT VERIFY`)* | **Medium** *(headers)* / **Low** *(config/docs)* | `SEC-38`, `SEC-48`, `SEC-49`, `SEC-52` | Split headers (`SEC-38` **Medium**, clickjacking on download/SHA-256 page) from docs/metadata/supply-chain (`SEC-48`, `SEC-49` **Low**). Wildcard CORS remains `NOT FOUND`. |
| **`N-01`** | CONFIRMED | High | **CONFIRMED** | **High** | `SEC-14` (`AND-SEC-03`) | Expanded: UI-only biometric callback (no `CryptoObject`), `PowerAction.Lock` skips re-auth (mismatching `PowerConfirmSheet.kt:142`), `UserNotAuthenticatedException` unhandled outside `connectLive()`. |
| **`N-02`** | CONFIRMED | High | **CONFIRMED** | **High** | `SEC-16` (`SVC-SEC-06`) | Updated line ref `main.rs:96` (also generates token on startup even when already paired at `main.rs:80`). Kept **High** (over `SVC-SEC-06` Medium) because log disclosure enables permanent single-phone slot seizure. |
| **`N-03`** | CONFIRMED | High | **CONFIRMED** | **High** | `SEC-12` (`AND-SEC-01`) | Expanded: invalid `start_screen` string throws `IllegalArgumentException` (local DoS); `"welcome"` can force re-pairing flow on paired phone. |
| **`N-04`** | CONFIRMED | High | **CONFIRMED** | **High** | `SEC-06` (`REL-SEC-05`) | Merged into `SEC-06` with exact `relay/src/index.ts:190` unbounded buffering & missing edge auth/rate-limiting. |
| **`N-05`** | CONFIRMED | Medium | **CONFIRMED** | **High** | `SEC-02` (`REL-SEC-03`, `SVC-SEC-04`, `AND-SEC-06`) | **Upgraded Medium → High** in cross-review: compromised relay sees decrypted JPEGs/logs **and** plaintext `POST /pair` `token`, enabling permanent single-phone slot hijack (`409 ALREADY_PAIRED`). |
| **`N-06`** | CONFIRMED | Medium | **CONFIRMED** | **High** *(via `SEC-04`)* | `SEC-04`, `SEC-09`, `SEC-20` | Amplified by `SEC-09` (no server-side PIN enforcement) and `SEC-20` (TOCTOU lockout race bypassing 5-try limit). |
| **`N-07`** | CONFIRMED | Medium | **CONFIRMED** | **Medium** | `SEC-17` (`REL-SEC-04`, `SVC-SEC-16`) | Cross-review verified `api.rs:318` `x-relay-auth-only` runs **after** `require_signed_request` (no auth bypass); `REL-SEC-04` calibrated High → **Medium**. |
| **`N-08`** | CONFIRMED | Low | **CONFIRMED** | **Medium** *(uploads/pruning)* / **Low** *(retention/AUMID/headers)* | `SEC-25`, `SEC-43`, `SEC-47`, `SEC-49` | `SVC-SEC-11` uncovered unsolicited uploads, `photo.key` silent overwrite, missing GCM AAD, and one-shot startup-only pruning. |

**Fixed Prior Findings:** **0** of 19 prior items (`F-01`–`F-11`, `N-01`–`N-08`) have been remediated as of `HEAD` `6fbf899`. *(Minor partial mitigation: `6fbf899` added `with_icon()` fixing the `e` titlebar icon on newly built binaries, though `site/public/releases/*.png` still show the older `e` icon.)*

---

## 4. Cross-Component Trust Model & Boundary Analysis

```mermaid
flowchart LR
    subgraph Phone["Android App (Kotlin / Compose)"]
        UI["UI + BiometricPrompt\n(SEC-12,13,14,32,36)"]
        KS["AndroidKeyStore ECDSA P-256\n(30s window; SEC-14,18)"]
        DS["Plaintext DataStore\n(SEC-18)"]
        QR["QrPayloadParser\n(SEC-15)"]
        UI --> KS
        UI --> DS
        QR --> UI
    end

    subgraph Edge["Cloudflare Worker / DO (PUBLIC)"]
        W["Worker: Optional RELAY_TOKEN\n(SEC-01,06,17,39,40)"]
        DO["Global RelayRoom 'default'\nNo E2EE / Unbounded pending\n(SEC-01,02,06)"]
        W --> DO
    end

    subgraph LAN["Local Wi-Fi / Hotspot (UNTRUSTED LAN)"]
        MDNS["mDNS _laptopcontrol._tcp\n(SEC-19,34)"]
        TLS["Pinned TLS :8443\n0.0.0.0, no hostname check\n(SEC-19,22,26)"]
    end

    subgraph S0["Windows Session 0 · LocalSystem"]
        SVC["LeashService.exe\n(SEC-05,09,10,16,20-25,41-43)"]
        PD["C:\\ProgramData\\LaptopControl\nBUILTIN\\Users RX/WD + Plaintext\n(SEC-04)"]
        EV["Event 4625 / wevtutil\n(SEC-21)"]
        SVC --> PD
        EV --> SVC
    end

    subgraph S1["Windows Session 1 · User (or High if Installer-Launched!)"]
        HLP["Leash.exe (eframe + nokhwa)\nWake TCP :48445 (SEC-11,28,29,44,45)"]
        INST["Leash-Setup.exe (Elevated)\n(SEC-03,07,10,11,26,27,30,31)"]
        INST -. "spawns un-de-elevated" .-> HLP
    end

    subgraph Site["Download Site / GitHub Releases"]
        WEB["Cloudflare Pages site/\nNo _headers, stale hashes (SEC-07,38,49)"]
    end

    KS <-->|"Hop-by-hop TLS only\n(NO E2EE; SEC-02)"| W
    DO <-->|"WSS /relay/agent\n(probe evicts live!; SEC-01,05,23)"| SVC
    KS <-.->|"Direct LAN HTTPS/WSS"| TLS
    MDNS -.->|"Discovery"| Phone
    TLS <--> SVC
    HLP <-->|"Plain HTTP 127.0.0.1:8444\nX-Helper-Token (no PIN gate!)\n(SEC-04,09,28)"| SVC
    WEB -. "Downloads (unsigned / mismatch)" .-> INST
    WEB -. "Debug-signed APK" .-> Phone
```

### Critical Cross-Boundary Findings Discovered in Phase 2 Challenge
1. **`x-relay-auth-only: 1` Verification (`relay/src/index.ts:132,189` ↔ `agent-service/src/api.rs:138-156,318-320`):**
   - `ws_live` is mounted strictly inside the `protected` router behind `require_signed_request`. A spoofed `x-relay-auth-only: 1` **cannot** bypass ECDSA signature auth or leak state. It only downgrades an already-validly-signed `/live` WebSocket upgrade to `200 {"ok": true}` (consuming the replay nonce). `REL-SEC-04` is therefore calibrated to **Medium** (`SEC-17`).
2. **`probe_relay()` Evicts Active Relay Agents (`agent-service/src/relay.rs:131-175` ↔ `relay/src/index.ts:26,95-115`):**
   - During setup Step 2, `probe_relay()` connects directly to `{ws_base}/relay/agent` (not `/health`) and immediately calls `ws.close(None)`. Because `RelayRoom` uses `idFromName("default")` and closes all existing `"agent"` sockets (`1000 "Replaced by newer agent session"`), probing the relay kicks any live agent (or another user's agent on a shared Worker) offline! (`ipc.rs:278-286` handles `probe_relay()` failure cleanly before persisting PIN/relay/token, except `has_active_device().unwrap_or(false)` fails open on DB error.)
3. **Permanent Single-Phone Hijack via Relay E2EE Gap (`SEC-02`):**
   - Combining `POST /pair` plaintext `token` (`api.rs:104-112,152`), absence of app-layer E2EE (`relay/src/index.ts:190-221`, `relay.rs:518-524`, `ConnectionManager.kt:38`), and `409 ALREADY_PAIRED` single-phone lock means a compromised relay (or attacker exploiting `SEC-01`) can front-run pairing and **permanently seize** the laptop's single-phone slot until full uninstall/reinstall.
4. **Local Privilege & PIN-Bypass Chain (`SEC-04` → `SEC-09` → `SEC-20` → `SEC-24`/`SEC-28`/`SEC-42`):**
   - Any standard local user can read `helper.token`, `laptopcontrol.db`, `photo.key`, `key.pem`, and `relay.json` from `C:\ProgramData\LaptopControl` (`SEC-04`). Using `helper.token`, they bypass `PinLock` completely (service never tracks PIN unlock state, `SEC-09`), suppress `lock_screen` (`SEC-42`), downgrade relay URL to `ws://` (`SEC-05`), upload arbitrary non-JPEG blobs (`SEC-25`), or crack the 6-digit PIN offline (or online via `SEC-20` TOCTOU lockout race).
5. **Android Safety Hold × Reduced-Motion Interaction (`A11Y-AND-01` × `SEC-14`):**
   - Nothing in `android/` overrides `MotionDurationScale`, so `HoldToConfirmButton`'s `tween(1400)` collapses when `ANIMATOR_DURATION_SCALE == 0` ("Remove animations"), turning press-and-hold into an instant trigger (partially mitigated by `BiometricPrompt` at `LaptopControlNavHost.kt:113` unless `SEC-14` fail-open applies).

### Cross-Component `site/` Claims Fact-Check
- **Native Rust / zero WebView:** **Verified** (`eframe`/`egui`).
- **Embedded Leash icon:** **Partially outdated** — `build.rs` embeds `leash.ico` as PE `1 ICON` (`installer/build.rs:71` silently skips if `rc.exe` absent), and `6fbf899` added `ViewportBuilder::with_icon(...)`, but `site/public/releases/*.png` were taken pre-`6fbf899` and show the default `e` icon.
- **Placeholder values in `win-cloud-pin.png`:** `https://laptopcontrol-relay.workers.dev` and `000000` are UI `hint_text` placeholders (`agent/agent-helper/src/ui.rs:274,312`), **not** hardcoded defaults.
- **30-second Keystore auth validity window (`docs/architecture.md:27`):** **Verified** (`DeviceKeyManager.kt:23,41-47`: `AUTH_VALIDITY_SECONDS = 30`).
- **Truncated `fp` in `QrPayloadParserTest.kt:29`:** **Fails closed at TLS handshake** (`PinnedTlsClient.kt:27-30,55-58` enforces full 32-byte SHA-256 exact equality), though parser should still reject truncated `fp` upfront.

---

## 5. Confirmed & Partly Confirmed Security Findings (`SEC-01` – `SEC-54`)

### Critical (1)

#### `SEC-01` — Insecure Global Relay Architecture, Fail-Open `RELAY_TOKEN` & Session Eviction Chain
- **Severity:** **Critical** *(combined chain; standalone `REL-SEC-01` = High, `REL-SEC-02` = Medium / High multi-user)* | **Status:** `CONFIRMED` *(live `env.RELAY_TOKEN` presence: `CANNOT VERIFY`)* | **Refs:** `F-01`, `REL-SEC-01`, `REL-SEC-02`, `relay.rs:131-175`
- **Locations:** [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L1-L40), [L58-L61](file:///f:/Laptop/relay/src/index.ts#L58-L61), [L97-L116](file:///f:/Laptop/relay/src/index.ts#L97-L116), [L250-L261](file:///f:/Laptop/relay/src/index.ts#L250-L261); [agent/agent-service/src/relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L131-L158)
- **Excerpt:**
  ```ts
  const id = env.RELAY_ROOM.idFromName("default");
  if (url.pathname === "/relay/agent") {
    if (env.RELAY_TOKEN) {
      const supplied = request.headers.get("X-Relay-Token") || "";
      if (supplied !== env.RELAY_TOKEN) { ... 401 }
    }
  }
  for (const old of this.state.getWebSockets("agent")) {
    old.close(1000, "Replaced by newer agent session");
  }
  ```
- **Impact (CWE-306, CWE-636, CWE-208, CWE-284, CWE-653 | OWASP A01/A07:2021):** Fail-open `RELAY_TOKEN` (unset/empty) lets any internet caller hijack `/relay/agent`, evict the real laptop, intercept all plaintext proxied HTTP payloads (`SEC-02`), spoof responses (incl. `/live` auth `200`), and push forged telemetry. Non-constant-time `!==` leaks timing/length; auth runs only in `default.fetch` (not `RelayRoom.fetch`). Single global `"default"` DO provides zero tenant isolation; `getAgentSocket()` returns `agents[0]` (potentially a closing socket). Cross-boundary: `probe_relay()` connects to `/relay/agent` and immediately closes, evicting live agents during setup.
- **Fix:** Fail closed (`503`) if `!env.RELAY_TOKEN || env.RELAY_TOKEN.length < 32`; compare SHA-256 digests with `crypto.subtle.timingSafeEqual`; isolate DOs via `idFromName(roomId)` with per-device token/signed challenge; select newest `OPEN` socket; add a non-evicting `/relay/probe` or `/health` check for `probe_relay()`.
- **Test:** Tests asserting unset/empty/wrong `RELAY_TOKEN` return `503`/`401`, two distinct `roomId`s never evict each other, and `probe_relay()` does not drop an active agent.

### High (15)

#### `SEC-02` — No Application-Layer End-to-End Encryption Over Relay (Photo/Telemetry Exposure & Permanent Pairing Hijack)
- **Severity:** **High** *(upgraded from prior `N-05`/`SVC-SEC-04`/`AND-SEC-06` Medium)* | **Status:** `CONFIRMED` | **Refs:** `N-05`, `REL-SEC-03`, `SVC-SEC-04`, `AND-SEC-06`
- **Locations:** [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L154-L159), [L190-L221](file:///f:/Laptop/relay/src/index.ts#L190-L221); [agent/agent-service/src/relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L481-L525); [ConnectionManager.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/ConnectionManager.kt#L38-L47)
- **Excerpt:** `headers, body_b64: toBase64(bodyBytes)` / `TunnelResponse { kind: "http_response", ..., body_b64: ... encode(bytes) }`
- **Impact (CWE-319, CWE-311, CWE-345, CWE-295 | OWASP A02:2021):** TLS terminates at the Cloudflare Worker; base64 is encoding, not encryption. A compromised relay (or attacker exploiting `SEC-01`) reads decrypted `GET /photos/:id` JPEGs, `GET /activity`, telemetry, and plaintext `POST /pair` `token`, allowing response/telemetry forgery and **permanent single-phone slot seizure** (`409 ALREADY_PAIRED`) until reinstall. (Post-pairing commands remain unforgeable without the phone's ECDSA P-256 private key.)
- **Fix:** Implement application-layer E2EE (e.g., HPKE / Noise / ephemeral X25519 + AES-256-GCM authenticated against the laptop's pinned cert fingerprint `fp` and phone's P-256 key), or restrict initial pairing to direct pinned LAN TLS only and E2EE all tunneled responses/telemetry.
- **Test:** Capture relay JSON frames and verify payloads are opaque ciphertext and relay-substituted pairing keys are rejected.

#### `SEC-03` — Binary-to-Tag Discrepancy & Undocumented Install/Uninstall Startup Cleanup
- **Severity:** **High** | **Status:** `PARTLY CONFIRMED` *(remote GH `v2.1.0` bytes `CANNOT VERIFY`)* | **Refs:** `F-02`, `HLP-SEC-10`
- **Locations:** [agent/installer/src/ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L263), [L333](file:///f:/Laptop/agent/installer/src/ops.rs#L333), [L377-L478](file:///f:/Laptop/agent/installer/src/ops.rs#L377-L478)
- **Excerpt:** `$exactNames = @('LaptopControlHelper','LaptopControl','Niyo','NiyoHelper','NiyoDesktop','LeashHelper')` / `if ($includeLeash) { $exactNames += 'Leash' }` / `$pathMarkers = @('\Program Files\Leash\','\Program Files\LaptopControl\','\Program Files\Niyo\','\agent-helper.exe','\niyo.exe')`
- **Impact (CWE-494, CWE-459 | OWASP A08:2021):** Absent from tag `v2.1.0` (`d083196`), now **committed** in `HEAD` (`6fbf899`), and present in local `Desktop\Leash-v2.0.0\Leash-Setup.exe` / `C:\Program Files\Leash\Leash-Uninstall.exe` (`6B1FA4F7...`). Invoked with `true` on **both** install (`ops.rs:263`) and uninstall (`ops.rs:333`), removing matching Run/RunOnce/StartupApproved/Startup `.lnk`/Scheduled Tasks by exact generic name (`Leash`, `Niyo`) or `IndexOf` substring — risking deletion of unrelated apps and creating an undisclosed binary-to-tag provenance gap.
- **Fix:** Match strictly by verified canonical install path prefixes under `C:\Program Files\Leash\`, prompt before removing legacy entries, rebuild cleanly from a tagged commit in CI, and publish signed provenance.
- **Test:** Verify cleanup ignores unrelated `C:\Other\Leash.exe` and tag-built binary hashes match published checksums.

#### `SEC-04` — Insecure `C:\ProgramData\LaptopControl` ACLs, Plaintext Secrets & Local PIN/IPC Chain
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `F-03`, `N-06`, `SVC-SEC-01`, `HLP-SEC-01`
- **Locations:** [main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L29-L37), [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L139-L149), [tls.rs](file:///f:/Laptop/agent/agent-service/src/tls.rs#L41), [photos.rs](file:///f:/Laptop/agent/agent-service/src/photos.rs#L287-L300), [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L102), [store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L66-L74), [ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L12)
- **Evidence:** Zero DACL/DPAPI code in `agent/`. Live `icacls C:\ProgramData\LaptopControl`: inherits `BUILTIN\Users:(OI)(CI)(RX)`, `BUILTIN\Users:(CI)(WD,AD,WEA,WA)`, and `CREATOR OWNER:(OI)(CI)(IO)(F)`. Every secret file (`helper.token`, `key.pem`, `photo.key`, `relay.json`, `laptopcontrol.db`, `photos\*.bin`) inherits `BUILTIN\Users:(I)(RX)`.
- **Impact (CWE-732, CWE-312, CWE-522, CWE-276 | OWASP A01/A02/A05:2021):** Any standard local user can steal `relay_token`, decrypt all webcam photos (`photo.key` + `photos\*.bin`), bypass TLS pinning (`key.pem`), impersonate `agent-helper` over loopback IPC (`helper.token`), copy `pin_hash` for offline cracking of the 10^6 6-digit PIN space (`N-06`), and create files/subdirs/junctions inside `DATA_DIR`.
- **Fix:** Create `DATA_DIR` with explicit protected DACL (`SYSTEM` + `Administrators` Full Control only; remove `BUILTIN\Users`/`CREATOR OWNER`); wrap `photo.key`, `key.pem`, and `relay.json` with DPAPI (machine/service scope); migrate helper IPC to a Windows Named Pipe with per-user SID DACL.
- **Test:** Assert `icacls` on `DATA_DIR` and all children excludes `BUILTIN\Users` and `CREATOR OWNER` on fresh install and upgrade; confirm secrets are not plaintext on disk.

#### `SEC-05` — HTTP/WebSocket Transport Downgrade & Unvalidated Relay URLs
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `F-04`, `SVC-SEC-03`, `AND-SEC-06` *(sub-item)*
- **Locations:** [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L80-L104), [L131-L139](file:///f:/Laptop/agent/agent-service/src/relay.rs#L131-L139), [L204-L224](file:///f:/Laptop/agent/agent-service/src/relay.rs#L204-L224), [L339-L354](file:///f:/Laptop/agent/agent-service/src/relay.rs#L339-L354); [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L645-L680); [LaptopApiClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/LaptopApiClient.kt#L89-L91)
- **Excerpt:** `let ws_base = base.replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);` / `.replaceFirst("http://", "ws://")`
- **Impact (CWE-319, CWE-918, CWE-20 | OWASP A02/A10:2021):** Only `setup_relay_and_pin` validates `https://`. `POST /internal/relay`, `save_and_connect`, `load_relay_config` (`relay.json`/env var), `probe_relay`, `run_once`, and `LaptopApiClient.openLiveWebSocket` silently downgrade `http://` to cleartext `ws://` (exposing `X-Relay-Token`, telemetry, pairing tokens, and decrypted photos), accept empty `relay_token`, skip `probe_relay` on update, and perform case-sensitive string replacement without URL parsing or SSRF checks.
- **Fix:** Centralize strict URL parsing rejecting non-`https://` schemes (case-insensitive), userinfo, fragments, loopback/private/link-local targets (unless explicit dev flag), and empty tokens in all entrypoints and `openLiveWebSocket`.
- **Test:** Reject `http://`, `ws://`, `HTTP://`, empty tokens, and fragment URLs across all relay config paths and `openLiveWebSocket`.

#### `SEC-06` — Public Relay Endpoints Lack Auth Gate, Rate Limits & Resource Bounds (DoS / Unbounded `pending`)
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `F-05`, `N-04`, `REL-SEC-05`
- **Locations:** [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L31), [L47-L50](file:///f:/Laptop/relay/src/index.ts#L47-L50), [L120-L175](file:///f:/Laptop/relay/src/index.ts#L120-L175), [L189-L214](file:///f:/Laptop/relay/src/index.ts#L189-L214), [L264-L298](file:///f:/Laptop/relay/src/index.ts#L264-L298)
- **Excerpt:** `const bodyBytes = new Uint8Array(await request.arrayBuffer());` / `this.pending.set(reqId, { resolve, timer });`
- **Impact (CWE-400, CWE-770, CWE-755 | OWASP A05:2021):** Phone-facing routes (`/pair`, `/status`, `/live`, `/health`, `/power`, `/camera`, `/photos`) have zero edge auth/rate limit. Attackers can trigger Worker/DO OOM/CPU exhaustion via unbounded `request.arrayBuffer()` + 3–4× quadratic `toBase64()` expansion, uncapped `fromBase64()`/`atob()`, unbounded `this.pending` map/timers, unbounded `client` WebSockets (with no session expiry/re-auth after initial `/live` upgrade), and uncapped `agent` frame size. If `agent.send()` throws synchronously (`L152, L212`), timers leak for 8–15 s; agent close/replace doesn't drain `pending`.
- **Fix:** Enforce streaming request/response body cap (e.g., 256 KB API, 4 MB photo), chunked base64, `try/catch` around `atob()`, max `pending` (e.g., 32) and `client` WS cap (e.g., 4) with short-lived WS session expiry/re-auth, cleanup on `agent.send()` throw and close/replace, and Cloudflare rate-limiting rules.
- **Test:** Oversized body returns `413` without buffering; flood `> cap` returns `429`/`503`; forced `agent.send()` throw leaves `pending.size === 0`.

#### `SEC-07` — Unsigned Binaries, Missing `RT_MANIFEST`/DLL Hardening, Debug-Signed APK & SHA-256 Mismatches
- **Severity:** **High** | **Status:** `CONFIRMED` *(remote GH `v2.1.0` bytes `CANNOT VERIFY`)* | **Refs:** `F-06`, `HLP-SEC-04`, `SIT-SEC-04`
- **Locations:** [Layout.tsx](file:///f:/Laptop/site/src/components/Layout.tsx#L6-L11), [DownloadPage.tsx](file:///f:/Laptop/site/src/pages/DownloadPage.tsx#L49-L157), [installer/build.rs](file:///f:/Laptop/agent/installer/build.rs#L11-L79), [agent-helper/build.rs](file:///f:/Laptop/agent/agent-helper/build.rs#L27-L60), [ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L40-L42)
- **Local Artifact Verification (Read-Only):**

  | Artifact | Size (B) | Mtime (UTC) | SHA-256 | Signature / Signing |
  | :--- | :---: | :---: | :--- | :--- |
  | `agent/target/release/agent-helper.exe` | 8,227,840 | 2026-12-27 04:37 | `DA98F6AAE08E67195CDB00E9230D121340A476B7DCEE8C6AE0B5500FB2927D0E` | `NotSigned` |
  | `agent/target/release/agent-service.exe` | 10,892,800 | 2026-12-27 04:30 | `1B82BA62D36E5F3D16C9F8543CBE6130D7CB1E95872D8E70D5F21A487FCAD52C` | `NotSigned` |
  | `agent/target/release/laptopcontrol-installer.exe` | 25,635,328 | 2026-12-27 04:37 | `6B1FA4F7EC1A6CBC3945EB25E504FBF1C7A68E98862FFEF9CF93994D24687AF3` | `NotSigned` |
  | `agent/installer/target/release/LaptopControl-Setup.exe` *(stale)* | 16,224,256 | 2026-12-24 14:17 | `015EC2A7E4A49AEA75BDD3C3FE47B9F41938E1E5CD12AF34AB5C1CFA28364353` | `NotSigned` |
  | `Desktop\Leash-v2.0.0\Leash-Setup.exe` | 25,635,328 | 2026-12-27 04:37 | `6B1FA4F7EC1A6CBC3945EB25E504FBF1C7A68E98862FFEF9CF93994D24687AF3` | `NotSigned` *(matches installer)* |
  | `C:\Program Files\Leash\{Leash,LeashService,Leash-Uninstall}.exe` | same | 2026-12-27 05:19–24 | match above 3 EXEs byte-for-byte | all `NotSigned` |
  | `Desktop\Leash-v2.0.0\Leash-Android.apk` | 43,749,694 | 2026-12-27 04:29 | `8BF19DCC14406E5D7ED790B4F09B2A1FC8A4E9E86FEB63BF12B2736B0E026043` | `CN=Android Debug`, `debuggable=true` |
  | `android/app/build/outputs/apk/debug/app-debug.apk` | 43,749,469 | 2026-12-28 04:59 | `231E062407F47D6C8EA055FC83AA1F4ECF6EBB6170DD8537250D0C90F9CA9AE7` | `CN=Android Debug`, `debuggable=true` |
  | **Website `Layout.tsx:10` (Windows listed)** | `24.48 MB` | — | `1CB188DF0AC08040956D6F94328B979393B6818AED683B9D8F130995454CC4A0` | **MISMATCH vs all local** |
  | **Website `Layout.tsx:11` (Android listed)** | `41.72 MB` | — | `7CDF6FD434FF406DDB11E4D65566AFEEE49890ED9925C3F7AE0321397C0211EA` | **MISMATCH vs all local** |

- **Impact (CWE-494, CWE-347, CWE-427 | OWASP A08:2021):** Unsigned EXEs/PS1 scripts and debug-signed APK prevent trust verification and seamless key upgrade (wiping Android Keystore keys on switch). `installer/build.rs` writes empty placeholders when missing, accepts any non-empty corrupt/tampered file (`!SERVICE_BYTES.is_empty()`), silently skips resource linking if `rc.exe` is absent (`L71`), and omits `RT_MANIFEST` (`requestedExecutionLevel`/`supportedOS`) and `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`. `DownloadPage.tsx` uses a mutable tag URL with no detached signature/Sigstore attestation and omits Android SHA-256 verification command.
- **Fix:** Authenticode-sign Windows binaries/scripts; fail release builds on missing/unverified embedded binaries or missing `rc.exe`/release keystore; embed `RT_MANIFEST` + `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`; publish release-signed `debuggable=false` APK + automated `SHA256SUMS`/attestations + Android hash verify command. Remove stale `agent/installer/target/release/LaptopControl-Setup.exe`.
- **Test:** CI gate asserting valid Authenticode/APK release signatures, `RT_MANIFEST`, `debuggable=false`, and exact SHA-256 match between built assets and website constants.

#### `SEC-08` — Unverified Security Notifications, Hardcoded `notice_shown: true` & Unbounded Toast Spawning
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `F-07`, `HLP-SEC-08`, `SVC-SEC-11` *(notice subset)*
- **Locations:** [api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L365), [L440](file:///f:/Laptop/agent/agent-service/src/api.rs#L440); [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L565-L573); [agent-helper/src/main.rs](file:///f:/Laptop/agent/agent-helper/src/main.rs#L282-L289), [L417-L458](file:///f:/Laptop/agent/agent-helper/src/main.rs#L417-L458); [platform.rs](file:///f:/Laptop/agent/agent-helper/src/platform.rs#L5-L31), [L57-L63](file:///f:/Laptop/agent/agent-helper/src/platform.rs#L57-L63)
- **Excerpt:** `let _ = std::process::Command::new("powershell.exe")...output();` / `"notice_shown": true` (`api.rs:440`) / `client.upload_photo(..., true, &jpeg)`
- **Impact (CWE-359, CWE-778, CWE-400, CWE-391 | OWASP A04/A09:2021):** Toast delivery runs on a detached `powershell.exe` thread whose exit code/errors are discarded; `xml_escape` omits XML-invalid control chars (`\x00-\x08`, `\x0B`, `\x0C`, `\x0E-\x1F`), silently breaking `LoadXml`. Both helper and `api.rs:440` hardcode `notice_shown: true`, falsifying audit logs promised in Terms §4. Power events only display toasts if `Leash.exe` is running and only check `recent_activity.first()`, missing bursts. Unbounded toast thread spawning risks resource exhaustion.
- **Fix:** Use native WinRT toast APIs synchronously with checked `Result`; strip XML-invalid control chars; propagate real `notice_shown` outcome; fail closed on capture if notice fails; rate-limit toasts; iterate all activity IDs `> last_seen_activity_id`.
- **Test:** Simulate toast failure asserting `notice_shown == false` in DB and API response, and test control-char stripping + multi-event activity burst notifications.

#### `SEC-09` — Service-Side IPC Authorization Bypass (No Server-Side PIN Enforcement & Fail-Open DB Checks)
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `SVC-SEC-02`
- **Locations:** [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L163-L182), [L230-L339](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L230-L339), [L424](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L424), [L481-L680](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L481-L680); [store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L406-L407)
- **Excerpt:** `if state.app.store.has_active_device().unwrap_or(false) {` (`ipc.rs:234,343,424,649`)
- **Impact (CWE-862, CWE-306, CWE-636 | OWASP A01/A07:2021):** PIN unlock is enforced only in the `agent-helper` UI; `/internal/state`, `/internal/settings`, `/internal/pairing/refresh`, `/internal/relay`, and `/internal/camera/*` require only `X-Helper-Token` (`SEC-04`). While unpaired, `POST /internal/setup/relay-and-pin` overwrites an existing `pin_hash` and resets lockout counters without checking the old PIN. SQLite errors fail open via `.unwrap_or(false)`, permitting relay/token changes even when paired.
- **Fix:** Issue a short-lived in-memory unlock session token on `verify_pin` and require it on sensitive/mutating IPC routes; require old-PIN verification before overwriting `pin_hash`; return `500` (fail closed) on `has_active_device()` DB errors.
- **Test:** Assert un-unlocked callers receive `401` on sensitive IPC routes, PIN overwrite fails without old PIN, and mocked DB error returns `500`.

#### `SEC-10` — Bare Executable Invocations / Search-Order Hijacking Across Installer, Helper & Service
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `HLP-SEC-02`, `SVC-SEC-13`
- **Locations:** [ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L63-L65), [L149-L189](file:///f:/Laptop/agent/installer/src/ops.rs#L149-L189), [L199-L286](file:///f:/Laptop/agent/installer/src/ops.rs#L199-L286), [L308-L361](file:///f:/Laptop/agent/installer/src/ops.rs#L308-L361), [L465-L542](file:///f:/Laptop/agent/installer/src/ops.rs#L465-L542); [platform.rs](file:///f:/Laptop/agent/agent-helper/src/platform.rs#L21); [agent-helper/src/main.rs](file:///f:/Laptop/agent/agent-helper/src/main.rs#L426); [power.rs](file:///f:/Laptop/agent/agent-service/src/power.rs#L145-L169); [event_watcher.rs](file:///f:/Laptop/agent/agent-service/src/event_watcher.rs#L95); [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L721)
- **Excerpt:** `Command::new("net").args(["session"])` / `Command::new("powershell.exe")` / `Command::new("rundll32.exe")` / `run_cmd("sc.exe"|"netsh"|"reg"|"auditpol"|"taskkill", ...)` / `Command::new("wevtutil")`
- **Impact (CWE-426, CWE-427 | OWASP A08:2021):** On Windows, `CreateProcessW` searches the executable's directory before `System32`/`PATH`. Launching elevated `Leash-Setup.exe` from `Downloads\` (or another writable folder) containing a planted `net.exe`/`powershell.exe`/`sc.exe`/`reg.exe` executes attacker code with **High-Integrity Administrator privileges**. Same risk applies to `Leash.exe` and `LeashService.exe` (via `PATH` or writable launch dir), and startup lacks `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`.
- **Fix:** Resolve `%SystemRoot%\System32` via `GetSystemDirectoryW` for all system tool paths (prefer direct Win32 APIs: `OpenProcessToken`, SCM/Registry APIs, `LockWorkStation()`, WinRT toasts) and call `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`.
- **Test:** CI/grep check rejecting bare `Command::new` names across `agent/`; unit test asserting resolved absolute `System32` paths.

#### `SEC-11` — Elevated Installer Launches `Leash.exe` Without De-Elevation
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `HLP-SEC-03`
- **Locations:** [agent/installer/src/ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L94-L100); [agent/installer/src/main.rs](file:///f:/Laptop/agent/installer/src/main.rs#L447)
- **Excerpt:** `pub fn open_leash() -> Result<(), String> { ... Command::new(&app_exe).spawn()`
- **Impact (CWE-250, CWE-269 | OWASP A04:2021):** Clicking **Open Leash** from elevated `Leash-Setup.exe` spawns `Leash.exe` inheriting the High-Integrity Administrator token — running `eframe`/GPU drivers, `nokhwa` MSMF COM/codecs, `ureq`, `powershell.exe`, `rundll32.exe`, and `127.0.0.1:48445` as Admin until quit.
- **Fix:** De-elevate via `CreateProcessWithTokenW` using the interactive `explorer.exe` medium-integrity token (or Shell `IShellDispatch2::ShellExecute`).
- **Test:** Launch via **Open Leash** and verify `Leash.exe` token integrity level is `Medium`, not `High`.

#### `SEC-12` — Android `start_screen` Intent Extra Bypasses `UnlockScreen` & Crashes Exported `MainActivity`
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `N-03`, `AND-SEC-01`
- **Locations:** [AndroidManifest.xml](file:///f:/Laptop/android/app/src/main/AndroidManifest.xml#L18-L19); [MainActivity.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/MainActivity.kt#L27-L32); [LaptopControlNavHost.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/navigation/LaptopControlNavHost.kt#L95), [L180-L182](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/navigation/LaptopControlNavHost.kt#L180-L182)
- **Excerpt:** `val startScreen = intent.getStringExtra("start_screen")` → `NavHost(..., startDestination = explicitStartScreen ?: Routes.Splash)`
- **Impact (CWE-287, CWE-926 | MASVS-AUTH-1, MASVS-PLATFORM-1):** `MainActivity` is `exported="true"`. Any local app or ADB caller can launch `"home"`, `"camera"`, `"performance"`, or `"settings"` directly (bypassing `Routes.Unlock`, exposing cached telemetry/laptop name, and executing signed commands if the 30s Keystore window is warm), pass `"welcome"` to force re-pairing, or pass an invalid string throwing `IllegalArgumentException` (local DoS).
- **Fix:** Remove `start_screen` in non-debug builds (or gate on `BuildConfig.DEBUG` + allowlist) and force paired launches through `Routes.Unlock`.
- **Test:** Instrumented test launching with `start_screen="home"` and `"invalid"` while paired must land on `Routes.Unlock` without crashing.

#### `SEC-13` — Android Background Re-Lock Back-Stack Bypass & In-Memory Wall-Clock Timer
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `AND-SEC-02`
- **Locations:** [LaptopControlNavHost.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/navigation/LaptopControlNavHost.kt#L135-L139); [MainActivity.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/MainActivity.kt#L20), [L61-L73](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/MainActivity.kt#L61-L73)
- **Excerpt:** `navController.navigate(Routes.Unlock) { launchSingleTop = true }` / `lastStoppedAtMs = System.currentTimeMillis()`
- **Impact (CWE-287, CWE-613 | MASVS-AUTH-1/2):** Re-lock pushes `Unlock` without `popUpTo` or `BackHandler`, so pressing Android **Back** pops `Unlock` straight back to unlocked `Home`/`Camera`. `lastStoppedAtMs` resets on rotation/process recreation and can be bypassed by clock rollback.
- **Fix:** Navigate with `popUpTo(navController.graph.id) { inclusive = true }` (plus `BackHandler`), persist lock timestamp via monotonic `SystemClock.elapsedRealtime()` in `SavedStateHandle`/encrypted prefs, and close WS/clear bitmaps on `onStop()`.
- **Test:** UI test simulating 61 s background + resume + Back press verifies user stays locked.

#### `SEC-14` — Android Silent Biometric Fail-Open & Missing `CryptoObject` / Re-Auth Routing
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `N-01`, `AND-SEC-03`
- **Locations:** [MainActivity.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/MainActivity.kt#L35-L52); [BiometricHelper.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/security/BiometricHelper.kt#L22-L72); [LaptopControlNavHost.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/navigation/LaptopControlNavHost.kt#L113); [MainViewModel.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/MainViewModel.kt#L277-L278), [L547](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/MainViewModel.kt#L547)
- **Excerpt:** `else { // No biometric/PIN enrolled yet — allow demo preview cleanly. onResult(UnlockState.Success) }` / `if (trigger != null && action != PowerAction.Lock)`
- **Impact (CWE-287, CWE-636 | MASVS-AUTH-2/3):** Fails open when no screen lock is enrolled, bypassing app unlock entirely. `BiometricPrompt` uses a UI-only callback (no `CryptoObject`), `PowerAction.Lock` skips re-auth (contradicting `PowerConfirmSheet.kt:142`), and `UserNotAuthenticatedException` triggers re-auth only inside `connectLive()`, leaving `postPower`/`takePhoto`/`deletePhoto`/`downloadPhoto` failing.
- **Fix:** Fail closed when `!canAuthenticate()` with enrollment instructions; bind destructive ops (`Restart`/`Shutdown`/`Delete`) with `CryptoObject(Signature)`; route `UserNotAuthenticatedException` from all API calls to re-auth.
- **Test:** Assert `!canAuthenticate()` blocks entry and `UserNotAuthenticatedException` on `postPower`/`takePhoto`/`deletePhoto` sets `needsBiometricReauth = true`.

#### `SEC-15` — Android Unvalidated QR Payload (Client-Side SSRF, Token Exfiltration & Scanner Crash)
- **Severity:** **High** | **Status:** `CONFIRMED` | **Refs:** `AND-SEC-04`
- **Locations:** [QrPayloadParser.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/QrPayloadParser.kt#L18-L47); [QrCameraView.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/screens/welcome/QrCameraView.kt#L111); [ConnectionManager.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/ConnectionManager.kt#L38), [L211-L212](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/ConnectionManager.kt#L211-L212); [MainViewModel.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/MainViewModel.kt#L367-L405)
- **Excerpt:** `val relay = params["relay"]?.takeIf { it.isNotBlank() }` / uncaught `URLDecoder.decode(...)` / `.toMap()`
- **Impact (CWE-20, CWE-918, CWE-755 | MASVS-NETWORK-1, MASVS-CODE-4):** No length cap, `fp` format check, `token` hex/entropy check, `host` charset check, or `relay` URL scheme/IP validation. A crafted QR directs pairing `token`, `device_id`, model, and SPKI pubkey to an attacker HTTPS relay (or loopback/RFC1918 host) via unpinned `publicTlsClient`. Duplicate keys cause parameter pollution; malformed `%ZZ` crashes camera scanner; `+` decodes as space.
- **Fix:** Cap QR length (1 KB), reject duplicate keys/whitespace, use safe percent-decoding (`Uri`) wrapped in `runCatching`, enforce 32-byte hex `fp`, hex `token`, bounded `host`, and `https://`-only `relay` without userinfo/path/query/fragment or private/loopback/link-local IPs.
- **Test:** Expand `QrPayloadParserTest.kt` to cover `%ZZ`, `http://`, private IPs, userinfo, duplicate keys, oversized payloads, `+`, and truncated `fp`.

#### `SEC-16` — Plaintext One-Time Pairing Token Logged at `INFO` & Unnecessarily Generated When Paired
- **Severity:** **High** *(prior `N-02` High; `SVC-SEC-06` Medium — kept High due to permanent single-phone seizure impact)* | **Status:** `CONFIRMED` | **Refs:** `N-02`, `SVC-SEC-06`
- **Locations:** [agent/agent-service/src/main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L80), [L96](file:///f:/Laptop/agent/agent-service/src/main.rs#L96)
- **Excerpt:** `info!("One-time pairing QR payload (expires {expires_at}): {qr_payload}");`
- **Impact (CWE-532 | OWASP A09:2021):** Logs the live 60s pairing token in plaintext at `INFO` level on startup (and generates a fresh token even when already paired). Anyone reading startup logs during that window can race to pair first and permanently lock out the owner under `409 ALREADY_PAIRED`.
- **Fix:** Redact `token=` / `qr_payload` from logs (log expiry/status only) and skip `create_pairing_token()` when `has_active_device()` is true.
- **Test:** Assert startup logs never contain `token=` and paired restarts insert no row into `pairing_tokens`.

### Medium (22)

| ID | Component | Issue & Impact (CWE) | Key Location(s) | Minimal Fix |
| :--- | :--- | :--- | :--- | :--- |
| **`SEC-17`** | `relay` ↔ `agent-service` | Arbitrary path/method proxy forwarding, unstripped caller headers (`x-relay-auth-only`, `x-relay-token`, `x-via-relay` spoofing `"cloud"` in `api.rs:54`, `host`, `cf-*`, hop-by-hop), unvalidated `tunnelResp.status`/`headers`. *Phase 2 verified `api.rs:318` runs after `require_signed_request` — no auth bypass, downgrades signed `/live` WS to `200`.* (CWE-290, CWE-444, CWE-113) | [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L78-L221); [api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L53-L56), [L318-L320](file:///f:/Laptop/agent/agent-service/src/api.rs#L318-L320); [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L487-L497) (`N-07`, `REL-SEC-04`, `SVC-SEC-16`) | Allowlist normalized `(method, path)`, block `/relay/*` & `/health`, strip/allowlist forwarded headers, validate response status `200–599`, track relay origin via Axum extension. |
| **`SEC-18`** | `agent-service` & `android` | Revocation permanently blocked (`403 ONE_PHONE_ONLY`; `revoke_device()` `#[cfg(test)]` only). Plaintext DataStore (`laptopcontrol_prefs`), missing `dataExtractionRules` (Android 12+ D2D transfer), incomplete `clearPairing()`, uncalled `deleteKey()`/`clearPairing()`, `PURPOSE_VERIFY` excess, no StrongBox/`KeyPermanentlyInvalidatedException` recovery. (CWE-312, CWE-530, CWE-320, CWE-613) | [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L467-L478); [store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L268); [PairingPreferences.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/data/PairingPreferences.kt#L18), [L170-L177](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/data/PairingPreferences.kt#L170-L177); [DeviceKeyManager.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/security/DeviceKeyManager.kt#L29-L94); [AndroidManifest.xml](file:///f:/Laptop/android/app/src/main/AndroidManifest.xml#L9-L16) (`F-08`, `AND-SEC-09`, `AND-SEC-13`) | Add PIN-auth emergency revoke/unpair calling `clearPairing()` + `deleteKey()`; encrypt DataStore with Tink AEAD; add `data_extraction_rules.xml`; wipe all keys; use `PURPOSE_SIGN` only + StrongBox fallback + invalidation recovery. |
| **`SEC-19`** | `android` & `agent-service` | `.hostnameVerifier { _, _ -> true }`, no `leaf.checkValidity()`, non-CT digest compare, no `ConnectionSpec.RESTRICTED_TLS`; `0.0.0.0:8443` wildcard bind; `rcgen` ~1975–4096 cert lifetime & no IP SANs; `pem_to_der` concatenates all blocks; mDNS broadcasts static `fp` tracking ID & unsanitized `laptop_name`. (CWE-295, CWE-297, CWE-298, CWE-200) | [PinnedTlsClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/PinnedTlsClient.kt#L19-L60); [agent-service/src/main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L146); [tls.rs](file:///f:/Laptop/agent/agent-service/src/tls.rs#L30-L84); [mdns.rs](file:///f:/Laptop/agent/agent-service/src/mdns.rs#L23-L36) (`F-10`, `AND-SEC-10`, `SVC-SEC-15`) | Use `MessageDigest.isEqual`, `checkValidity()`, `ConnectionSpec.RESTRICTED_TLS`, 32-byte `fp` check; add IP SANs / scoped bind / 1–2 yr cert validity; parse leaf cert via `rustls-pemfile`; allow disabling mDNS on public networks. |
| **`SEC-20`** | `agent-service` | `verify_pin` drops SQLite mutex before Argon2id hashing and re-locks to increment `failed`, creating a TOCTOU race & lost lockout update; no 6-digit check before allocating 19 MiB RAM/call. (CWE-362, CWE-307, CWE-770) | [store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L413-L467) (`SVC-SEC-05`) | Serialize `verify_pin` / reserve attempt atomically before hashing; validate exact 6 ASCII digits upfront; consider DPAPI pepper or passphrase. |
| **`SEC-21`** | `agent-service` | Event 4625 `wevtutil` query omits `LogonType` (`2`/`7`/`11`), letting LAN SMB/RDP probes (`3`/`10`) spoof wrong-password alerts & camera triggers; 30s cooldown checked only on upload, not enqueue; no queue TTL; >8 burst evicts manual jobs. (CWE-290, CWE-770, CWE-400) | [event_watcher.rs](file:///f:/Laptop/agent/agent-service/src/event_watcher.rs#L64-L104); [camera_queue.rs](file:///f:/Laptop/agent/agent-service/src/camera_queue.rs#L58-L66) (`SVC-SEC-07`) | Filter XML for interactive `LogonType` (`2`/`7`/`11`); apply 30s cooldown pre-log/enqueue; expire `WrongPassword` jobs after 30–60 s; isolate manual vs auto queue slots. |
| **`SEC-22`** | `agent-service` | `require_signed_request` buffers 256 KiB pre-auth; no rate limiting, concurrency caps, timeouts, or WS max count on `:8443` / `:8444`; `POST /pair` uses 2 MiB default; IPC applies 8 MB body limit globally. (CWE-770, CWE-400) | [api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L138-L156), [L263-L347](file:///f:/Laptop/agent/agent-service/src/api.rs#L263-L347); [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L163-L182) (`SVC-SEC-08`) | Check header presence pre-body; add `TimeoutLayer`, `ConcurrencyLimitLayer`, per-IP rate limits, WS cap, and route-scoped limits (16 KiB JSON, 8 MB upload only). |
| **`SEC-23`** | `agent-service` | Sequential `dispatch_local` in `select!` causes head-of-line blocking (12 s `/camera` stalls pings & `/power`); `connect_async` 64 MiB default WS frame cap; detached sleep watcher leaks task + UDP socket on reconfigure; bad method/base64 coerce to `GET`/empty. (CWE-400, CWE-770, CWE-636) | [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L246-L269), [L354](file:///f:/Laptop/agent/agent-service/src/relay.rs#L354), [L445](file:///f:/Laptop/agent/agent-service/src/relay.rs#L445), [L482-L485](file:///f:/Laptop/agent/agent-service/src/relay.rs#L482-L485) (`SVC-SEC-09`) | Spawn bounded concurrent dispatch tasks; set `WebSocketConfig` max frame ~512 KiB; track/abort watcher `JoinHandle`; return `400` on invalid method/base64. |
| **`SEC-24`** | `agent-service` & `agent-helper` | Pause bypass: `/activity`, `/live` (existing + new), `/photos`, `GET`/`DELETE /photos/:id` omit `is_paused()`; power timers keep running un-cancellably; `pending_helper_lock` stays armed; helper runs capture/lock without checking `!paused`. (CWE-863, CWE-285) | [api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L290-L347), [L384-L410](file:///f:/Laptop/agent/agent-service/src/api.rs#L384-L410), [L458-L515](file:///f:/Laptop/agent/agent-service/src/api.rs#L458-L515); [power.rs](file:///f:/Laptop/agent/agent-service/src/power.rs#L108-L119); [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L526-L542) (`SVC-SEC-10`, `HLP-SEC-08`) | Enforce `is_paused()` across all data/WS endpoints and close active `/live` sockets on pause; cancel/warn timers & clear `pending_helper_lock`; re-check pause in helper. |
| **`SEC-25`** | `agent-service` | Unsolicited `/internal/camera/upload` bypasses `camera_enabled`/`paused`, skips JPEG magic-byte check, unbounded `note`/`reason`; pruning runs once at startup only (no disk/log quota); `.bin` written before DB insert & `remove_file` errors ignored; corrupted `photo.key` silently overwritten; no GCM AAD binding `id`. (CWE-400, CWE-434, CWE-459, CWE-345) | [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L544-L643); [photos.rs](file:///f:/Laptop/agent/agent-service/src/photos.rs#L134-L160), [L241-L300](file:///f:/Laptop/agent/agent-service/src/photos.rs#L241-L300); [agent-service/src/main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L75) (`SVC-SEC-11`, `N-08`) | Require pending `request_id` (or check flags), verify `FF D8 FF`, cap text lengths, run daily pruning + quotas, bind `id` as GCM AAD, fail closed on bad `photo.key`, handle orphans/delete errors. |
| **`SEC-26`** | `installer` & `scripts` | Live firewall rule `Leash HTTPS (Private)` has `RemoteAddress: Any`, `Program: Any` (allows any process/host on Private-classified LANs). `ops.rs` swallows `netsh` errors; `install-service.ps1` omits `-RemoteAddress LocalSubnet` & `-Program` and creates duplicates; `uninstall-service.ps1` leaves `Leash HTTPS (Private)` stale. (CWE-284, CWE-1327) | [ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L188-L221); [install-service.ps1](file:///f:/Laptop/agent/scripts/install-service.ps1#L22-L23); [uninstall-service.ps1](file:///f:/Laptop/agent/scripts/uninstall-service.ps1#L7) (`HLP-SEC-05`) | Scope rules to `program=<abs>\LeashService.exe` and `remoteip=localsubnet`; delete old rule first; remove both rule names on uninstall; surface errors. |
| **`SEC-27`** | `agent/scripts` | `install-service.ps1` registers `LocalSystem` at default dev/build path (privesc if writable), ignores `$LASTEXITCODE` on `sc.exe`, lacks `[ValidateRange(1,65535)]`/reparse check, legacy names; `uninstall-service.ps1` leaves helper, `Run` key, shortcuts, and `%ProgramData%\LaptopControl`. (CWE-250, CWE-276, CWE-391) | [install-service.ps1](file:///f:/Laptop/agent/scripts/install-service.ps1#L2-L26); [uninstall-service.ps1](file:///f:/Laptop/agent/scripts/uninstall-service.ps1#L1-L9) (`HLP-SEC-06`) | Copy to admin-only dir with ACL/sig check; check `$LASTEXITCODE`; validate port; align names; add `-PurgeData` option. |
| **`SEC-28`** | `agent-helper` | `ureq 2.12.1` follows up to 5 redirects and **does not strip `X-Helper-Token`**; `into_json()` has no byte cap; `LAPTOPCONTROL_IPC_PORT`, `PROGRAMDATA`, and relative `data\helper.token` allow hijack; raw error strings leaked; token re-read unvalidated without peer PID check. (CWE-601, CWE-427, CWE-770, CWE-209, CWE-319) | [ipc_client.rs](file:///f:/Laptop/agent/agent-helper/src/ipc_client.rs#L123-L174), [L190-L322](file:///f:/Laptop/agent/agent-helper/src/ipc_client.rs#L190-L322) (`HLP-SEC-07`) | Set `.redirects(0)`, bound `.into_reader().take(MAX_IPC_BYTES)`, gate env/relative fallbacks to debug, use `SHGetKnownFolderPath`, sanitize errors, migrate to DACL'd Named Pipe. |
| **`SEC-29`** | `agent-helper` | `127.0.0.1:48445` wake TCP listener is machine-global and unauthenticated (multi-user pre-bind DoS or forced `PinLock` focus spam; 500 ms single-threaded stall). `FindWindowW(NULL, "Leash")` lacks class/PID check. (CWE-306, CWE-400) | [agent-helper/src/main.rs](file:///f:/Laptop/agent/agent-helper/src/main.rs#L19), [L580-L598](file:///f:/Laptop/agent/agent-helper/src/main.rs#L580-L598), [L630-L715](file:///f:/Laptop/agent/agent-helper/src/main.rs#L630-L715) (`HLP-SEC-09`) | Replace with per-session Win32 auto-reset event (`Local\LeashWakeEvent` + user SID DACL); store own HWND / check `GetWindowThreadProcessId`. |
| **`SEC-30`** | `installer` | No install rollback; `sc.exe delete` race; swallowed copy/reg/`auditpol` errors; `remove_dir_all(DATA_DIR)` lacks root reparse-point check; over-the-shoulder UAC targets admin `HKCU`/Startup; image-name-only `taskkill /F`; `auditpol` never restored; `ping -n 3` self-delete race; **live leftovers confirmed:** `C:\Program Files\LaptopControl\uninstall.exe` (16.2 MB unsigned) & `AppData\Local\com.leash.laptopcontrol`. (CWE-59, CWE-391, CWE-755, CWE-459) | [ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L124-L150), [L185-L292](file:///f:/Laptop/agent/installer/src/ops.rs#L185-L292), [L315-L365](file:///f:/Laptop/agent/installer/src/ops.rs#L315-L365), [L481-L558](file:///f:/Laptop/agent/installer/src/ops.rs#L481-L558) (`HLP-SEC-10`) | Check `FILE_ATTRIBUTE_REPARSE_POINT` on `DATA_DIR`; add staging/rollback; clean legacy `uninstall.exe` & Tauri AppData dir; stop by full path; use `MoveFileExW`; restore `auditpol`; check exit codes. |
| **`SEC-31`** | `installer` | `is_elevated()` runs `net session`, which fails when `LanmanServer` is stopped — causing infinite UAC relaunch loop on `--install` / `--uninstall-now`. (CWE-703, CWE-835) | [ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L62-L66); [installer/src/main.rs](file:///f:/Laptop/agent/installer/src/main.rs#L115-L174) (`HLP-SEC-11`) | Use Win32 `OpenProcessToken` + `GetTokenInformation(TokenElevation)` and a one-shot `--elevated-attempt` guard. |
| **`SEC-32`** | `android` | Decrypted photos load in hero/grid before `onVerifyBeforeView`; `HorizontalPager` swipe skips per-photo check; `Save` skips biometric & exports unencrypted JPEGs with unsanitized `photo.id` (no failure cleanup); `_photoBitmaps` stays in RAM while locked. (CWE-287, CWE-312, CWE-22) | [CameraScreen.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/screens/camera/CameraScreen.kt#L421-L458), [L731-L772](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/screens/camera/CameraScreen.kt#L731-L772); [MainViewModel.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/MainViewModel.kt#L59), [L736-L770](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/MainViewModel.kt#L736-L770) (`AND-SEC-05`) | Gate thumbnail/pager/save on session auth; sanitize `photo.id` (`^[A-Za-z0-9_-]+$`); delete pending `MediaStore` URI on error; clear `_photoBitmaps` on lock/stop. |
| **`SEC-33`** | `android` | Unvalidated server `photoId` concatenated into `/photos/$photoId` and newline-delimited ECDSA canonical string (`../`, `?`, `#`, `\n` injection if server/relay compromised). (CWE-22, CWE-116, CWE-347) | [LaptopApiClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/LaptopApiClient.kt#L72-L76); [DeviceKeyManager.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/security/DeviceKeyManager.kt#L76) (`AND-SEC-07`) | Enforce `^[A-Za-z0-9_-]{1,64}$` allowlist, percent-encode path segments, and reject control/whitespace chars in `signRequest()`. |
| **`SEC-34`** | `android` | Blank/omitted mDNS `fp` TXT record bypasses filter and stops `discoverFirst()` (discovery DoS); unvalidated host/port/unbracketed IPv6; deprecated `resolveService()`. (CWE-290, CWE-918, CWE-400) | [MdnsDiscovery.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/MdnsDiscovery.kt#L52-L63) (`AND-SEC-08`) | Require matching non-blank `fp` when expected; validate port `1..65535` & IP; bracket IPv6; continue discovery on mismatch; migrate to `registerServiceInfoCallback` on API 34+. |
| **`SEC-35`** | `android` | Missing `keystore.properties` silently falls back to `debug` signing on `release`; `isMinifyEnabled = false`; empty `proguard-rules.pro`; missing null/blank property checks. (CWE-347, CWE-215, CWE-489) | [android/app/build.gradle.kts](file:///f:/Laptop/android/app/build.gradle.kts#L32-L54); [proguard-rules.pro](file:///f:/Laptop/android/app/proguard-rules.pro#L1-L2) (`AND-SEC-11`) | Fail `release` task when signing config is missing/incomplete; enable R8 minification & resource shrinking; add keep rules + strip `android.util.Log`. |
| **`SEC-36`** | `android` | Missing `FLAG_SECURE` allows Recents thumbnails, screenshots, and screen recordings of telemetry, laptop name, and captured webcam photos. (CWE-200) | [MainActivity.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/MainActivity.kt#L23-L56) (`AND-SEC-12`) | Set `WindowManager.LayoutParams.FLAG_SECURE` in `MainActivity.onCreate()` (at least on non-debug builds / sensitive screens). |
| **`SEC-37`** | `android` | Unbounded `resp.body?.string()`/`.bytes()`, `BitmapFactory.decodeByteArray` (decompression bomb OOM), and uncaught `JSONObject` parsing. (CWE-400, CWE-770, CWE-755) | [ConnectionManager.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/ConnectionManager.kt#L222), [L241](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/ConnectionManager.kt#L241); [LaptopApiClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/LaptopApiClient.kt#L48-L124); [MainViewModel.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/MainViewModel.kt#L569-L879) (`AND-SEC-14`) | Enforce byte caps (64–256 KB JSON, 10 MB photo), `inJustDecodeBounds` + `inSampleSize`, array length caps, and `runCatching` around `JSONObject`. |
| **`SEC-38`** | `site` | Missing `site/public/_headers` (no CSP, `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff`, `Referrer-Policy`, `Permissions-Policy`, HSTS) — clickjacking risk on download/SHA-256 verification page. *Live edge headers: `CANNOT VERIFY`.* (CWE-693, CWE-1021) | `site/public/_headers` *(absent)* (`F-11`, `SIT-SEC-01`) | Add version-controlled `site/public/_headers` with strict CSP (with self-hosted fonts), `DENY`, `nosniff`, `Referrer-Policy`, `Permissions-Policy`, and HSTS. |

### Low (11)

- **`SEC-39` (`REL-SEC-06`) — Relay WebSocket Hygiene:** Case-sensitive `Upgrade` check, missing `Connection: Upgrade` & `Origin` checks (CSWSH/eviction on `/relay/agent` if token unset), orphaned `client` WS on agent disconnect, uncapped/unvalidated `telemetry` payload, non-`"ping"` client frames wake DO ([relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L55-L279)). Fix: normalize header, check `Origin`, close/notify clients on disconnect, cap/validate telemetry.
- **`SEC-40` (`REL-SEC-07`) — Relay `/health` Oracle & Error/Header Hardening:** Unauthenticated `/health` leaks `agent_online` + `live_clients`; catch returns raw `err.message` mislabeled `504`; proxied/error responses omit `nosniff`/`no-store` ([relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L78-L94), [L220-L228](file:///f:/Laptop/relay/src/index.ts#L220-L228)). Fix: drop `live_clients` (or gate auth), return generic errors, set `nosniff` + `no-store`.
- **`SEC-41` (`SVC-SEC-12`) — Agent Auth Edge Cases & Non-Atomic Pairing:** `(now - ts).abs()` overflows on `i64::MIN` (debug panic; release wraps); canonical payload omits query string/domain tag; `409`/`AUTH_UNKNOWN_DEVICE` state oracles; `pair_single_device` lacks SQL transaction so `INSERT` failure burns token ([auth.rs](file:///f:/Laptop/agent/agent-service/src/auth.rs#L60-L95); [store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L167-L210)). Fix: use `now.abs_diff(ts)`, domain prefix + query string, wrap pairing in `BEGIN IMMEDIATE ... COMMIT`.
- **`SEC-42` (`SVC-SEC-14`) — Unacknowledged `POST /power` `lock`, Lock Suppression & Blocking `shutdown.exe`:** Returns `200` before helper locks; stolen `helper.token` consumes `take_pending_helper_lock()` suppressing lock; post-sleep race clears timer before `execute_now`; sync `shutdown.exe` inside async handler ([power.rs](file:///f:/Laptop/agent/agent-service/src/power.rs#L108-L169); [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L526-L542)). Fix: add lock-ack endpoint with timeout, expire stale flag, use `spawn_blocking`.
- **`SEC-43` (`SVC-SEC-16`, `N-08`) — API/IPC Minor Hardening:** `format_qr_payload` skips percent-encoding (`&`/`=`/`#` injection); IPC lacks `Host`/`Origin` validation; `constant_time_eq` returns early on length mismatch (prefer `subtle::ConstantTimeEq`); API omits `X-Content-Type-Options: nosniff` & `Cache-Control: no-store`; `PairRequest` lacks field length caps ([ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L151-L193); [api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L163-L249), [L469-L476](file:///f:/Laptop/agent/agent-service/src/api.rs#L469-L476)).
- **`SEC-44` (`HLP-SEC-12`) — Tray Pause/Quit Without PIN & Sticky Reveal Toggles:** Tray menu pauses access or quits `Leash.exe` without PIN; `show_*` flags persist across `go_to()`/`lock_to_pin_if_ready()`; `qr_payload`/`qr_matrix` stay in memory post-pairing ([agent-helper/src/main.rs](file:///f:/Laptop/agent/agent-helper/src/main.rs#L294-L374); [ui.rs](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L288-L343), [L552-L566](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L552-L566)).
- **`SEC-45` (`HLP-SEC-13`, `SVC-SEC-17`) — Secret Zeroization & Capture Exclusion:** `pin`, `relay_token`, `helper.token`, `photo.key`, `key_pem`, RGB/JPEG/base64 buffers drop without zeroizing; `SetupResult(Err)` retains secrets in UI state; no `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` on QR/PIN screens ([agent-helper/src/main.rs](file:///f:/Laptop/agent/agent-helper/src/main.rs#L323-L336); [camera.rs](file:///f:/Laptop/agent/agent-helper/src/camera.rs#L37-L46)).
- **`SEC-46` (`AND-SEC-15`) — Android Release Logging & Raw Error Passthrough:** `LeashTiming`, LAN IPs, URLs, exception strings, and WS close reasons logged unconditionally in release builds; `parseHttpError` passes raw server bodies to UI ([MainViewModel.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/MainViewModel.kt#L178-L827); [ConnectionManager.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/ConnectionManager.kt#L75-L246); [LaptopApiClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/LaptopApiClient.kt#L130-L136)).
- **`SEC-47` (`AND-SEC-16`, `N-08`) — Android Network Config, Pre-Unlock Probes, Background Polling & Unsynced Settings:** No `network_security_config.xml` (`cleartextTrafficPermitted="false"`); unauthenticated `/health` probes leak launch timing pre-unlock; 10 s polling runs while locked/backgrounded; Android's 7/14/30-day retention & wrong-password alert toggles are local-only (service hardcodes `DEFAULT_RETENTION_DAYS = 14`) ([AndroidManifest.xml](file:///f:/Laptop/android/app/src/main/AndroidManifest.xml#L9-L16); [MainViewModel.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/MainViewModel.kt#L91-L182), [L786-L796](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/MainViewModel.kt#L786-L796); [agent-service/src/main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L71)).
- **`SEC-48` (`AND-SEC-17`, `REL-SEC-08`, `SIT-SEC-02`, Supply Chain) — Offline Supply-Chain Hygiene:** *(Live CVE lookups `CANNOT VERIFY` — see Unconfirmed Report §4.)*
  - `agent/Cargo.lock` (v4, 600 pkgs, all crates.io except 3 workspace members): 40 duplicate crates (e.g., `windows` `0.52.0/0.57.0/0.58.0/0.62.2`, `windows-sys` `0.52.0/0.59.0/0.61.2/0.101.0`, `getrandom` `0.2.17/0.4.4`, `webpki-roots` `0.26.11/1.0.12`, `socket2` `0.5.10/0.6.7`, `quick-xml` `0.30.0/0.41.0`); legacy/maintenance crates: `winapi 0.3.9` (via `eframe`, `ntapi`, `wgpu-hal`, etc.), `rustls-pemfile 2.2.0` (via `axum-server 0.7.3`), `ureq 2.12.1`, `mozjpeg-sys 2.2.3` (native C build). Key crypto pins: `rustls 0.23.49`, `rustls-webpki 0.103.17`, `ring 0.17.14`, `p256 0.13.2`, `aes-gcm 0.10.3`, `argon2 0.5.3`, `rand 0.8.8`, `subtle 2.6.1`, `zeroize 1.9.2`.
  - Orphan stale lockfile: [agent/installer/Cargo.lock](file:///f:/Laptop/agent/installer/Cargo.lock) (167 B, only `laptopcontrol-installer 0.1.0`).
  - Android: `agp 8.7.3`, `kotlin 2.0.21`, `okhttp 4.12.0`, `biometric 1.1.0`, `datastore 1.1.1`, `camerax 1.4.1`, `mlkitBarcode 17.3.0`; **no** `gradle.lockfile`, **no** `verification-metadata.xml`, **no** repository `content` group filtering ([settings.gradle.kts](file:///f:/Laptop/android/settings.gradle.kts#L15-L21)).
  - `relay/package-lock.json` (106 entries, all npmjs with integrity): `wrangler 3.114.17`, `miniflare 3.20250718.3`, `workerd 1.20250718.0`, `esbuild 0.17.19` (drift vs `site` `0.25.12`), `undici 5.29.0`, `semver 7.8.6` (drift vs `site` `6.3.2`), `sharp 0.33.5`, `zod 3.22.3`; `hasInstallScript` on `esbuild`, `fsevents`, `sharp`, `workerd`. `wrangler.toml` `compatibility_date = "2024-12-01"` (~2 yrs old), `workers_dev` default `true`, no `[[ratelimits]]`/`[observability]`.
  - `site/package-lock.json` (161 entries): stale `"name": "niyo-website"` (vs `"leash-website"`), `vite 6.4.6`, `react`/`react-dom 19.3.1`, `tailwindcss 4.3.5`, `esbuild 0.25.12`, `lucide-react 0.468.0`, `typescript 5.9.3`; `hasInstallScript` on `esbuild`, `fsevents`; 6 optional `inBundle: true` entries under `@tailwindcss/oxide-wasm32-wasi/node_modules/*` lack `integrity`/`resolved` (normal for bundled deps). Both `package.json` use `^` ranges (docs say `npm install`, not `npm ci`).
  - Third-party Google Fonts in [site/index.html](file:///f:/Laptop/site/index.html#L8-L13) loaded without SRI (leaks visitor IP/UA/`Referer` & third-party CSS risk — self-host `.woff2`).
- **`SEC-49` (`F-11`, `SIT-SEC-06`, Docs Audit) — Documentation Inaccuracies, Build Paths, Legacy Names & Draft Legal Copy:**
  - Developer build paths in `Leash-Setup.exe` (`C:\Users\sanat`, `F:\Laptop\agent\target\release\build\...`, `*.pdb` — apply `--remap-path-prefix`).
  - Legacy identifiers: `LaptopControlService`, `C:\ProgramData\LaptopControl`, `laptopcontrol.db`, `com.laptopcontrol.app`, `laptopcontrol-relay`, `TAILSCALE_ADDRESS`, `HKCU` AUMID (`ops.rs:228`).
  - **Docs accuracy matrix:**
    - [README.md](file:///f:/Laptop/README.md#L23-L161): references deleted `desktop/` Tauri app & mock data; says `7 unit tests` (actual `agent/` count: `9` in `agent-service/src/main.rs` + `1` in `relay.rs` + `1` in `agent-helper/src/camera.rs` = **`11`**); overstates toast guarantee (`SEC-08`) & omits relay no-E2EE caveat (`SEC-02`); instructs `npm install` instead of `npm ci`.
    - [agent/README.md](file:///f:/Laptop/agent/README.md#L1-L7): stale Phase 1 placeholder ("Will be implemented starting in Phase 2...").
    - [relay/README.md](file:///f:/Laptop/relay/README.md#L3-L35): mentions Tailscale; recommends plaintext `relay.json` without ACL/DPAPI warning; omits no-E2EE & global-DO limits.
    - [docs/architecture.md](file:///f:/Laptop/docs/architecture.md#L5-L32): falsely claims **"mutual/pinned TLS (never exposed to the public internet)"** (not mTLS, and Cloudflare relay IS public); lists unused Android libs (`Hilt`, `Room`, `Vico`, `Coil`); omits `/health`, `/activity`, and relay. *(Note: `30 s auth validity window` at L27 IS accurate.)*
    - [docs/PROJECT_GUIDE.md](file:///f:/Laptop/docs/PROJECT_GUIDE.md#L133-L359): says `10 unit tests` in `main.rs` (actual: `9` in `main.rs`, `10` in `agent-service`); says `*.enc` instead of actual `*.bin` ([photos.rs](file:///f:/Laptop/agent/agent-service/src/photos.rs#L130)); omits `SEC-04`/`08`/`12`/`14`/`19` caveats & install-time `cleanup_app_startup_entries`.
    - [site/src/pages/](file:///f:/Laptop/site/src/pages/FeaturesPage.tsx#L83): `"Encrypted relay"` / `"WS"` (hop-by-hop TLS, not E2EE; should be `WSS`); toast-on-every-capture; old `e` icon in `win-*.png` captures (pre-`6fbf899`); draft Terms (`DRAFT FOR REVIEW` disclosed in `FaqPage.tsx:35`); checksum/size mismatch vs local artifacts (`SEC-07`).

### Informational (5)
- **`SEC-50` (`SVC-SEC-17`) — Service Reliability/Hygiene:** `win_service.rs` skips `StopPending` & leaves stale `helper.token` on stop; `detect_physical_lan_ipv4()` runs blocking `powershell.exe` in async IPC every 15 s; `.lock().expect(...)` mutex poisoning cascades; in-memory wall-clock cooldown; `wevtutil` exits permanently on single transient error; `build.rs` `where.exe` & unescaped quotes.
- **`SEC-51` (`HLP-SEC-14`) — Helper/Installer FFI Hygiene:** `acquire_single_instance_mutex()` leaks handle on `ERROR_ALREADY_EXISTS` (no RAII `CloseHandle`); `SystemParametersInfoW` missing `#[link(name = "user32")]`; ignored `SetCurrentProcessExplicitAppUserModelID` HRESULT; build-time `where.exe`; draft Terms copy (`ui.rs:140,165`).
- **`SEC-52` (`SIT-SEC-03`, `SIT-SEC-05`, `SIT-SEC-07`) — Website Link/Routing Hygiene & Clean PNG Inspection:** Add explicit `noopener` to `rel="noreferrer"` links (`Layout.tsx:128`, `DownloadPage.tsx:128`); SPA catch-all returns `200` on unknown paths & lacks `/.well-known/security.txt`. Visual + binary chunk check of `site/public/releases/win-{terms,cloud-pin,installer}.png` & `favicon.svg` confirmed clean (strictly `IHDR, sRGB, gAMA, pHYs, IDAT, IEND`; zero PII/metadata/scripts; `win-cloud-pin.png` URL/PIN are `hint_text` placeholders).
- **`SEC-53` (`REL-SEC-09`) — Untracked Stale Local `relay/dist/` Build:** Gitignored (`!! relay/dist/`), stale Dec 24 non-hibernating bundle + sourcemap; clean/regenerate in CI to prevent accidental deploy.
- **`SEC-54` (`AND-SEC-18`) — Android Security Test Gaps:** `QrPayloadParserTest.kt` has only 4 tests (L29 asserts truncated `fp=09:C6:B1` passes); zero tests for `PinnedTlsClient`, `DeviceKeyManager`, `BiometricHelper`, `ConnectionManager`, `MdnsDiscovery`, `LaptopApiClient`, `PairingPreferences`, or `MainViewModel` lock/auth/deletion flows.

---

## 6. Confirmed & Partly Confirmed Accessibility Findings (`A11Y-01` – `A11Y-48`)

### A. Android App (`android/` — 16 Findings)

| ID | Sev. | Status | Location | WCAG / Standard & Defect Summary | Minimal Fix |
| :--- | :---: | :---: | :--- | :--- | :--- |
| **`A11Y-AND-01`** | **Critical** | `CONFIRMED` *(scale=0 bypass `PARTLY CONFIRMED`)* | [HoldToConfirmButton.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/components/HoldToConfirmButton.kt#L60-L119) | **SC 2.5.1, 2.1.1, 1.4.3, 1.4.4/1.4.10, Switch Access/TalkBack:** Raw `pointerInput` node has no `clickable`, `customActions`, focusability, or single-tap alternative; unmerged focus; ignores `getRecommendedTimeoutMillis`; **`tween(1400)` scales with `ANIMATOR_DURATION_SCALE`** (no `MotionDurationScale` override anywhere in `android/`, so scale `0` collapses hold timer immediately); mid-sweep color flip drops contrast to **1.25:1 / 1.00:1**; fixed `56.dp` clips at 200% font scale; stale `onConfirmed` capture. | `.heightIn(min = 56.dp)`, `rememberUpdatedState`, `mergeDescendants`, `CustomAccessibilityAction` + dialog alternative, monotonic clock hold timer, dual-layer `clipRect` text (≥5.9:1). |
| **`A11Y-AND-02`** | **High** | `CONFIRMED` | `Color.kt:6-18`, `Theme.kt:29-66`, `StatusChips.kt:44`, `HomeScreen.kt:381,454`, `CameraScreen.kt:381,648-660`, `WelcomePairingScreen.kt:507-527` | **SC 1.4.11:** `LeashStrongHairline` borders **1.46–1.73:1**; `LeashHairline` **1.25–1.31:1**; tracks/pills **1.13–1.19:1**; chip borders **1.60–1.82:1**; `PendingDeleteBadge` amber icon on dark badge **2.00–2.12:1**; QR scanner white brackets lack dark scrim (~1:1 on bright scenes). | Darken interactive outline `≤ #8A887E` (≥3.3:1), lighten badge icon (`#F6C868`/`#FFF`), darken track, draw `Black@0.45` scrim outside QR cutout, override M3 `surfaceContainer*`. |
| **`A11Y-AND-03`** | **High** | `CONFIRMED` | [BottomNavBar.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/components/BottomNavBar.kt#L70-L95) | **SC 4.1.2, 1.3.1, 1.4.4/1.4.10:** Missing `Tab` role, `selected` state, tab index; duplicate `Icon` `contentDescription` creates 8 stops for 4 tabs; `maxLines = 1` clips `"Performance"`; no `heightIn(min = 48.dp)`. | Use M3 `NavigationBar`/`NavigationBarItem` (or `selectable(role=Role.Tab)` + `Icon(null)` + `Ellipsis` + `48.dp` min). |
| **`A11Y-AND-04`** | **High** | `CONFIRMED` | `WelcomePairingScreen.kt:264-269,507-563,619`, `QrCameraView.kt:71-75,105-128` | **SC 1.1.1, 2.2.1, 2.5.1:** No manual pairing fallback (despite `camera required="false"`); switches to `Scanning` before permission resolves; no rationale / `"Open app settings"` CTA; unlabeled `PreviewView`; silent invalid QR & bind failures; no sub-step `BackHandler`. | Add manual URI/code paste fallback, wait for permission callback, add Settings intent CTA, `BackHandler`, preview `contentDescription`, haptic/polite feedback, error UI on bind failure. |
| **`A11Y-AND-05`** | **High** | `CONFIRMED` | App-wide (`LeashComponents.kt`, `StatusChips.kt`, `SettingsScreen.kt`, `WelcomePairingScreen.kt`, `HomeScreen.kt`, `UnlockScreen.kt`, `CameraScreen.kt`) | **SC 1.3.1, 2.4.6, 4.1.2, 4.1.3:** Zero `heading()`, `liveRegion`, `mergeDescendants`, `clearAndSetSemantics`, `toggleableState`, or `customActions` in app. Checkbox/Switch rows create double stops; `StatusBadge` double-reads; redundant `"Done"`/`"Failed"` icon labels; unannounced disabled-button helper text. | Add `heading()` on titles, `LiveRegionMode.Polite` on status/error banners, `Modifier.toggleable` on rows (`onCheckedChange = null` inner), `clearAndSetSemantics` on `StatusBadge`, `null` on decorative icons. |
| **`A11Y-AND-06`** | **High** | `CONFIRMED` *(gesture conflict `PARTLY CONFIRMED`)* | `CameraScreen.kt:507-527,581-630,671-675,753-761` | **SC 1.1.1, 2.5.1, 2.1.1, 4.1.2:** Identical generic photo descriptions (omits timestamp, size, saved/pending status, index, `cameraStatusNote`); no zoom buttons/double-tap/pan or pager Prev/Next buttons; multi-select uses `.clickable` not `Role.Checkbox`; `FullScreenPhotoPagerDialog` lacks `systemBarsPadding()`/`displayCutoutPadding()` on API 35. | Rich descriptive `contentDescription`, `"Loading photo"`, Zoom `+`/`-`/`Reset` + double-tap + pan + Prev/Next buttons, `toggleable(Role.Checkbox)`, add system-bar/cutout insets. |
| **`A11Y-AND-07`** | **Medium** | `CONFIRMED` | `LineChart.kt:49-51,83-147`, `PerformanceScreen.kt:193-266` | **SC 1.1.1, 1.3.1:** Chart omits min/max/avg/trend/count and duplicates title/value reads (no `mergeDescendants`). | `mergeDescendants = true` with computed min/max/avg summary + optional data-summary row. |
| **`A11Y-AND-08`** | **Medium** | `CONFIRMED` *(dark-OS icon `PARTLY CONFIRMED`)* | `MainActivity.kt:23`, `themes.xml:1-8`, `Theme.kt:46-86` | **SC 1.4.3, 1.4.11:** Light-only palette; default `enableEdgeToEdge()` (`SystemBarStyle.auto`) can render **white status/nav icons over `#FAF9F5`** (~1.05:1) under OS Dark Theme; omits `windowLightNavigationBar`. | Add verified `darkColorScheme` + `values-night/themes.xml` or pass `SystemBarStyle.light(...)` explicitly + `windowLightNavigationBar="true"`. |
| **`A11Y-AND-09`** | **Medium** | `CONFIRMED` | `TimedPowerSheet.kt:52-152`, `PowerConfirmSheet.kt:73-178`, `LaptopControlNavHost.kt:113` | **SC 2.5.1, 2.5.7, 4.1.2, 1.4.4/1.4.10:** `Slider` lacks `contentDescription`/`stateDescription`/`steps`/`-`/`+` steppers; missing `selectableGroup()`; no `verticalScroll`, fixed `52.dp`/`48.dp` button heights, no `skipPartiallyExpanded`; **`PowerConfirmSheet.kt:142` falsely states fingerprint required for `Lock`**. | Add semantics, `steps`, `-5`/`+5` buttons, `selectableGroup()`, `verticalScroll`, `heightIn`, conditional fingerprint note (`action != PowerAction.Lock`). |
| **`A11Y-AND-10`** | **Medium** | `CONFIRMED` | `CameraScreen.kt:215,315,347,576`, `HomeScreen.kt:479`, `PerformanceScreen.kt:96`, `WelcomePairingScreen.kt:695` | **Android ≥48×48dp guideline** *(WCAG 2.5.8 passes)*: Seven controls override M3 down to `44–46dp` while `Spacing.minTouchTarget = 48.dp` is unused. | Use `Spacing.minTouchTarget` (`48.dp`). |
| **`A11Y-AND-11`** | **Medium** | `CONFIRMED` | `CameraScreen.kt:292-320`, `PerformanceScreen.kt:193-213`, `HomeScreen.kt:107-122,344-350`, `SettingsScreen.kt:129-140`, `UnlockScreen.kt:88` | **SC 1.4.4, 1.4.10:** Non-wrapping chip rows clip at 130–200% font scale / 320dp; `maxLines = 1` without `overflow` truncates tile labels; `UnlockScreen` lacks `verticalScroll`. | Use `FlowRow`, `maxLines = 2` + `Ellipsis`, add `verticalScroll` on `UnlockScreen`. |
| **`A11Y-AND-12`** | **Medium** | `CONFIRMED` *(API 26–29 `CANNOT VERIFY`)* | `UnlockScreen.kt:138-163`, `BiometricHelper.kt:21,48-50`, `MainActivity.kt:47-50` | **SC 4.1.2, 3.3.1:** Decorative fingerprint icon falsely says `"Unlock with fingerprint"`; `ERROR_LOCKOUT_PERMANENT` shows `"Wait 30 seconds..."` (no countdown on temp lockout); silent `!canAuthenticate` bypass (`SEC-14`). | Set icon `null`; split temporary (countdown) vs permanent lockout copy; add `liveRegion`. |
| **`A11Y-AND-13`** | **Low** | `CONFIRMED` | `Motion.kt:15-28` | **SC 2.3.3:** `rememberReducedMotion()` is dead code (0 callers) and lacks `ContentObserver`. | Add `ContentObserver` and wire into transitions (not `HoldToConfirmButton` hold timer). |
| **`A11Y-AND-14`** | **Low** | `CONFIRMED` | `res/values/strings.xml:1-3`, UI `.kt` files | **SC 3.1.1, 3.3.1:** Only `app_name` in `strings.xml`; manual English pluralization; raw `err.message` surfaced. | Extract strings/`plurals` to `strings.xml`; map technical exceptions. |
| **`A11Y-AND-15`** | **Low** | `CONFIRMED` | `SplashScreen.kt`, `UnlockScreen.kt`, `WelcomePairingScreen.kt`, `HomeScreen.kt:79` | Screen readers announce decorative `"L"` before `"Leash"` on 4 screens; `HomeScreen` ignores `onRetryConnection`. | `clearAndSetSemantics {}` on `"L"` boxes; wire `48.dp` `"Retry connection"` button offline. |
| **`A11Y-AND-16`** | **Info** | `CONFIRMED` | `design/leash-tokens.json`, `Spacing.kt`, `Type.kt:18`, `ic_launcher.xml` | Token drift (missing status colors; radii `10/16` vs `16/20`; `xxl` `48` vs `40dp`); unused 1.21 MB `source_serif_4.ttf` (`SerifFontFamily` never referenced); no `<monochrome>` adaptive icon layer. | Sync tokens, apply or drop `source_serif_4.ttf`, add `<monochrome>` icon layer. |

### B. Windows Desktop Helper (`agent/agent-helper/` — 14 Findings)

*Verified: `eframe 0.29.1` enables `accesskit` (`accesskit_windows 0.23.2`), wired on `InitialTreeRequested`, but app code adds zero AccessKit overrides, labels, headings, alerts, or alt text.*

| ID | Sev. | Status | Location | WCAG / UIA Standard & Defect Summary | Minimal Fix |
| :--- | :---: | :---: | :--- | :--- | :--- |
| **`A11Y-DSK-01`** | **Critical** | `CONFIRMED` | [ui.rs](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L267-L349), [L549-L567](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L549-L567), [L731-L738](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L731-L738) | **SC 1.3.1, 2.4.6, 3.3.2, 4.1.2 / UIA Name:** `egui 0.29.1` never sets `name`/`placeholder` on `TextEdit`. All 5 inputs (incl. 3 password fields) are **unnamed** in NVDA/Narrator/JAWS, and all 3 `"Show"`/`"Hide"` toggles share identical ambiguous labels. | Wire `ctx.accesskit_node_builder` `set_labelled_by` + `set_placeholder` on all 5 inputs and field-specific toggle names (`"Show/Hide relay token"`, `"6-digit PIN"`, `"Confirm PIN"`). |
| **`A11Y-DSK-02`** | **High** | `CONFIRMED` | [ui.rs](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L803-L842) | **SC 2.4.7, 2.4.11, 1.4.11:** `Button::ui` overrides `visuals.bg_stroke` (`1.5px INK`) with explicit `Stroke::NONE` / `STRONG_OUTLINE` — focused `primary_button` has **zero** focus indicator; focused `secondary_button` shifts `#F5F4ED→#E8E6DC` (**1.13:1**) with border **1.46:1**. | Paint `2px INK` outer focus ring (`rect.expand(3.0)`, **16.72–17.50:1**) when `resp.has_focus()`. |
| **`A11Y-DSK-03`** | **High** | `CONFIRMED` | [ui.rs](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L55-L67), [L442-L458](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L442-L458), [L712-L756](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L712-L756) | **SC 1.3.1, 3.3.1, 4.1.3:** Zero `Role::Heading`, `Role::Alert`/`Live::Assertive`/`Polite`, or `set_described_by`. All validation/service/relay/PIN/lockout errors, QR rotation, and screen transitions are silent; `"L"` monogram announced literally. | Add `Role::Heading`, `Role::Alert` + `Live::Assertive` on `error_banner`, `Live::Polite` (throttled) on inline/status changes, `set_described_by`, hide decorative `"L"`. |
| **`A11Y-DSK-04`** | **High** | `CONFIRMED` | [ui.rs](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L432-L478), [L845-L933](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L845-L933) | **SC 1.1.1, 4.1.2:** Painter-only QR code, countdown ring, pulse dot, `success_badge`, and `"Generating QR…"` text have no AccessKit roles/names. **No copyable/manual pairing fallback** exists for blind/low-vision/camera-less users. | Add `Role::Image` + descriptive name on QR; hide decorative rings/dots; add `"Copy pairing code"` button & toggleable masked URI (coordinate with shoulder-surfing protection `SEC-45`). |
| **`A11Y-DSK-05`** | **High** | `CONFIRMED` | [theme.rs](file:///f:/Laptop/agent/agent-helper/src/theme.rs#L64-L92) | **SC 1.4.3 / Windows High Contrast:** Hardcodes `Visuals::light()`, ignoring `SPI_GETHIGHCONTRAST` / Contrast Themes and `ctx.system_theme()`. | Query `SPI_GETHIGHCONTRAST` + `GetSysColor` (refresh on `WM_SETTINGCHANGE`) and support dark palette tokens. |
| **`A11Y-DSK-06`** | **Medium** | `CONFIRMED` | `theme.rs:7-15,71-80`, `ui.rs:272,749-916`, `tray.rs:16-22` | **SC 1.4.3, 1.4.11:** `TextEdit` `hint_text` `#868685` on `#FFFFFF` (**3.64:1**), `STRONG_OUTLINE` (**1.46–1.82:1**), `OUTLINE` (**1.10–1.38:1**), error banner border (**1.40–1.77:1**), countdown track (**1.13:1**), `pulse_dot` trough (**2.94:1**), `TRAY_PAUSED` on `#FAF9F5` (**2.62:1**), light taskbar ring (**1.10:1**), loading btn linear-blended (**3.55:1** worst case; sRGB `8.17:1`). | Set explicit `MUTED` `hint_text` (`6.59:1`), darken interactive borders `≤ #8A8880` (≥3.1:1), darken `TRAY_PAUSED` to `#A66800`, use opaque `#30302E` loading btn (`12.4:1`), raise `pulse_dot` min alpha `≥0.50`. |
| **`A11Y-DSK-07`** | **Medium** | `CONFIRMED` | `ui.rs:91,159-213,358-367,516-593`, `agent-helper/src/main.rs:190-198` | **SC 2.1.1, 2.4.3:** `egui` `ScrollArea` handles mouse/touch only (no keyboard arrows/`PgUp`/`PgDn`); global `Key::Enter` submits forms even when `"Show"`/`"Hide"` or checkbox has focus; no `Escape` handler or initial focus outside `PinLock`. | Add keyboard scroll handlers (or remove nested `terms_scroll`); scope `Enter` submit to `TextEdit` submit / button click; set initial focus per screen. |
| **`A11Y-DSK-08`** | **Medium** | `CONFIRMED` | `agent-helper/src/main.rs:751-752`, `ui.rs:91-167,245,413,454,765` | **SC 1.4.4, 1.4.10:** `min_inner_size([720, 560])` = `1080×840` physical px at 150% DPI (clips on 1366×768) and `1440×1120` at 200% (clips on 1080p); `11.0–13.5px` text; nested scroll areas. | Lower min size (`[420, 420]`), clamp to monitor work area, raise body to `14px` / micro to `≥12.5px`, flatten nested scroll. |
| **`A11Y-DSK-09`** | **Medium** | `CONFIRMED` | `ui.rs:191-196` (`egui` defaults) | **SC 2.5.8:** Terms checkbox (~18px tall) and dormant floating scrollbar (10px wide, 12px min handle, 0 opacity) are below `24×24` logical px. | Set `interact_size.y = 28.0`, `icon_width = 18.0`, `ScrollStyle::solid()`, `bar_width = 14.0`, `handle_min_length = 32.0`. |
| **`A11Y-DSK-10`** | **Medium** | `CONFIRMED` | `agent-helper/src/main.rs:120-135,381-399`, `tray.rs:16-55` | **SC 1.4.1, 2.1.1, 4.1.2:** `"Pause remote access"` menu item never toggles to `"Resume"`; `tray-icon 0.19.3` lacks `WM_CONTEXTMENU`/`NIN_KEYSELECT`/`NIN_SELECT`; no `&` mnemonics; 9px dot is color-only visually. | Update `pause_item.set_text(...)`, add `&` mnemonics, vary dot shapes, track/implement `WM_CONTEXTMENU`/`NIN_KEYSELECT`. |
| **`A11Y-DSK-11`** | **Medium** | `CONFIRMED` | `agent-helper/src/main.rs:549-556`, `ui.rs:433,845-877` | **SC 2.2.1 & ISO/IEC 18004:** `quiet = 14.0 px` on 224 px QR v8–v9 = only **3.50–3.79 modules** (<4.0 min); no manual `"Refresh code"` / `"Pause"` button for 60s rotation. | Compute dynamic `quiet = cell * 4.0` (bump tile to `256–280 px`); add `"Refresh QR code"` button. |
| **`A11Y-DSK-12`** | **Low** | `CONFIRMED` | `ui.rs:574`, `store.rs:476-481`, `ipc_client.rs:163-179`, `camera.rs:19-24` | **SC 3.3.1, 3.3.3:** Lockouts `≥60s` render as `"00:600"` instead of `"10:00"`; raw Rust/`ureq`/MSMF error strings exposed. | Format `m:ss` (`lock_remaining / 60, % 60`) and map errors to plain-language recovery steps. |
| **`A11Y-DSK-13`** | **Low** | `CONFIRMED` | `agent-helper/src/main.rs:149`, `ui.rs:399-400,907-918` | **SC 2.3.3:** `reduced_motion` cached once at startup; QR repaints every 250 ms regardless of setting. | Re-query on show/`WM_SETTINGCHANGE`; throttle repaint to 1000 ms under reduced motion. |
| **`A11Y-DSK-14`** | **Info** | `CONFIRMED` | `theme.rs:12-22`, `agent/fonts/`, `design/leash-tokens.json` | Token drift; mixed `"Step 1 of 3"` vs `"STEP 2 OF 3"`; cross-project font path into `android/`; variable TTFs render default instance under `ab_glyph 0.2.11`; missing `OFL.txt` notices. | Sync tokens, normalize casing, add `OFL.txt`, consider static subset fonts. |

### C. Website & Brand Assets (`site/`, `design/` — 18 Findings)

| ID | Sev. | Status | Location | WCAG Standard & Defect Summary | Minimal Fix |
| :--- | :---: | :---: | :--- | :--- | :--- |
| **`A11Y-SIT-01`** | **High** | `CONFIRMED` | [styles.css](file:///f:/Laptop/site/src/styles.css#L84-L90), [Layout.tsx](file:///f:/Laptop/site/src/components/Layout.tsx#L108-L134) | **SC 2.4.7, 1.4.11:** Footer link focus ring `#141413` on `#141413` = **1.00:1** (invisible on all 6 footer links). | `footer a:focus-visible { outline-color: var(--leash-canvas); }` (**17.50:1**). |
| **`A11Y-SIT-02`** | **High** | `CONFIRMED` | [ReleaseShowcase.tsx](file:///f:/Laptop/site/src/components/ReleaseShowcase.tsx#L91-L172) | **SC 4.1.2, 2.1.1, 2.2.2:** Incomplete ARIA Tabs (`id`, `aria-controls`, roving `tabIndex`, Arrow/Home/End, `role="tabpanel"`, `aria-labelledby` missing); auto-rotation ignores hover & `focus-within`. | Full WAI-ARIA Tabs pattern + pause on `onMouseEnter`/`onFocusCapture` + conditional `aria-live`. |
| **`A11Y-SIT-03`** | **High** | `CONFIRMED` | [index.html](file:///f:/Laptop/site/index.html#L7), [App.tsx](file:///f:/Laptop/site/src/App.tsx#L21-L80) | **SC 2.4.2, 4.1.3, 2.4.3:** Static `document.title` across all 5 routes; no `aria-live` route announcer; `popstate` omits focus reset. | Update `document.title` per route, add `sr-only` polite route announcer, reset focus on `popstate`. |
| **`A11Y-SIT-04`** | **High** | `CONFIRMED` | `HomePage.tsx:55-57,183-190`, `ReleaseShowcase.tsx:185-209`, `GuidePage.tsx:65-103`, `public/releases/*.png` | **SC 1.1.1:** Duplicate `alt={shot.title}`; `win-installer.png` misdescribed as install wizard (actually `"Already installed / Uninstall"`); missing depicted UI details; `aspect-[4/3] object-cover` crops 247 px of portrait screenshot; screenshot defects (disabled `Continue` **1.05–1.08:1**, input borders **1.59:1**, clipped text, `e` icon, unmasked `000000`). | Accurate unique `alt` text, `object-contain` + click-to-enlarge, recapture clean screenshots post-fixes. |
| **`A11Y-SIT-05`** | **Medium** | `CONFIRMED` | [DownloadPage.tsx](file:///f:/Laptop/site/src/pages/DownloadPage.tsx#L12-L22), [L61-L107](file:///f:/Laptop/site/src/pages/DownloadPage.tsx#L61-L107) | **SC 4.1.3, 2.4.4, 4.1.2:** Identical `"Copy"` buttons; silent clipboard failure; 2 s reset with no `aria-live` announcement. | Unique `aria-label`s, error state, ≥4 s status, polite `role="status"` region. |
| **`A11Y-SIT-06`** | **Medium** | `CONFIRMED` | [Layout.tsx](file:///f:/Laptop/site/src/components/Layout.tsx#L67-L104) | **SC 2.4.11, 1.4.10, 2.4.1:** Sticky header wraps ~130–160 px tall at 320px/400% zoom; missing `scroll-padding-top` & `<main tabIndex={-1}>`. | Add `<main tabIndex={-1}>`, `scroll-padding-top`, or static header below `640px` / `max-height: 500px`. |
| **`A11Y-SIT-07`** | **Medium** | `CONFIRMED` | [ReleaseShowcase.tsx](file:///f:/Laptop/site/src/components/ReleaseShowcase.tsx#L203-L516) | **SC 1.1.1, 1.3.1, 4.1.2:** Mockup fake buttons/checkboxes/tabs exposed as plain DOM text instead of `role="img"` + `aria-hidden="true"`. | Wrap each mockup in `role="img" aria-label="..."` with inner `aria-hidden="true"`. |
| **`A11Y-SIT-08`** | **Medium** | `CONFIRMED` | `HomePage.tsx:101-110,169-177,239-256`, `FeaturesPage.tsx:191-199`, `GuidePage.tsx:148-152`, `Layout.tsx:53-56` | **SC 4.1.2, 2.4.4:** 8 route-nav controls use `<button>` instead of `<a href>`; `handleNav` blocks Ctrl/Cmd/Shift/middle-click. | Use `<a href>` and bail out of `preventDefault()` on modifier/non-left clicks. |
| **`A11Y-SIT-09`** | **Medium** | `CONFIRMED` | `styles.css`, `ReleaseShowcase.tsx:305-320`, `HomePage.tsx:243`, `FeaturesPage.tsx` | **SC 1.4.11:** Hairline borders **1.25–1.31:1**, hover **1.46–1.73:1**, card fill diff **1.05:1**, `.signal-dot` troughs **1.91–2.96:1**, QR track **1.13:1**. | Darken interactive borders `≤ #85847E` (≥3:1), raise `.signal-dot` min opacity `≥0.75`, darken QR track. |
| **`A11Y-SIT-10`** | **Medium** | `CONFIRMED` | `index.html:2`, `styles.css:46-106`, `ReleaseShowcase.tsx:318`, `FeaturesPage.tsx:21-24` | **SC 2.3.3:** `scroll-smooth`, inline QR `stroke-dashoffset` transition, and button `scale(0.98)` not reset in `prefers-reduced-motion`; `FeaturesPage` misses `mq.change` listener. | Reset `scroll-behavior: auto`, move transition into `no-preference` class, subscribe to `mq.change`. |
| **`A11Y-SIT-11`** | **Medium** | `CONFIRMED` | `App.tsx:48`, `Layout.tsx:59`, `FeaturesPage.tsx:161`, `FaqPage.tsx:7,27` | **SC 1.4.10:** `IntersectionObserver` `threshold: 0.12` can leave tall sections permanently invisible (`opacity: 0`) at 320px/400%; `overflow-x-hidden` clips; unbreakable paths overflow 240 px. | Set `threshold: 0`, switch to `overflow-x-clip`, add `overflow-wrap: anywhere` on `<code>`/prose. |
| **`A11Y-SIT-12`** | **Low** | `CONFIRMED` | `Layout.tsx:115-134`, `DownloadPage.tsx:65,104,130`, `HomePage.tsx:106,173`, `FaqPage.tsx:97-103` | **SC 2.5.8:** Click boxes `<24px` tall (16–20 px; spacing mitigates strict fail, hurts touch). | Add `min-h-[24px] py-1`; move `py-5` onto `<summary>`. |
| **`A11Y-SIT-13`** | **Low** | `CONFIRMED` | `styles.css:41,65`, `ReleaseShowcase.tsx:495-512`, pages | **SC 1.4.4:** Hardcoded `px` fonts (`10–13px` real labels, `7–9.5px` mockup labels) ignore user root font-size prefs. | Convert to `rem`; floor real UI text at `0.75rem` (12px). |
| **`A11Y-SIT-14`** | **Low** | `CONFIRMED` | `FaqPage.tsx:83-90` | **SC 4.1.2:** Bulk `"Expand all"`/`"Collapse all"` puts `aria-expanded` without `aria-controls` (misleading when 7/8 open). | Remove `aria-expanded`; announce bulk change via polite `role="status"`. |
| **`A11Y-SIT-15`** | **Low** | `CONFIRMED` | `DownloadPage.tsx:156-158` | **SC 2.1.1:** Horizontal-scrolling `<pre>` lacks `tabIndex={0}` & accessible label. | Add `tabIndex={0} role="region" aria-label="..."` (or wrap). |
| **`A11Y-SIT-16`** | **Low** | `CONFIRMED` | `lucide-react` usages, `Layout.tsx:15`, `design/leash-logo.svg:1-7` | **SC 1.1.1, 4.1.2:** `lucide-react 0.468.0` omits `aria-hidden`/`focusable="false"`; `LeashMark` omits `focusable="false"`; `leash-logo.svg` lacks `role="img"`/`<title>`. | Add attributes explicitly + `<title>` in `leash-logo.svg`. |
| **`A11Y-SIT-17`** | **Low** | `CONFIRMED` | `FeaturesPage.tsx:177`, `DownloadPage.tsx:76-147`, `Layout.tsx:128`, `HomePage.tsx:95-102`, `GuidePage.tsx:38-45` | **SC 1.3.1, 2.4.4:** Literal `• ` inside `<li>` double-announces; `target="_blank"` lacks new-tab notice; download links omit `.exe`/`.apk`/size inconsistently. | Use `list-disc pl-5`, add `sr-only` `(opens in a new tab)`, include version/ext/size in link text. |
| **`A11Y-SIT-18`** | **Info** | `CONFIRMED` | `Layout.tsx:92,115-134`, `design/leash-tokens.json`, `styles.css:166-179` | Footer links not in `<nav aria-label="Footer">`; weak active nav cue (`1.19:1`); generic `"Pause"`/`"Play"` labels; token drift (`2.0.0` vs `v2.1.0`, missing status colors, ad-hoc `#1e1e1c`/`#ffc15c`); dead keyframes. | Wrap footer nav, strengthen active cue, contextualize Pause/Play, sync tokens, prune dead CSS. |

---

## 7. Complete Computed WCAG 2.2 Relative-Luminance Contrast Tables

*All ratios computed offline in Python using WCAG 2.2 piecewise sRGB linearization and alpha-compositing over real background surfaces. Shared palette pairs match identically across all three independent auditors.*

### A. Shared Palette & Brand Tokens (Cross-Platform)

| Foreground on Background | FG | BG | Ratio | AA Text (4.5:1) | AA Lg/UI (3.0:1) | Context |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| Ink on Canvas | `#141413` | `#FAF9F5` | **17.50:1** | PASS | PASS | Body, headings, focus ring on light |
| Ink on Card | `#141413` | `#F5F4ED` | **16.72:1** | PASS | PASS | Card text, chart stroke |
| Ink on Strong Surface | `#141413` | `#E8E6DC` | **14.73:1** | PASS | PASS | Active nav, chip text |
| Charcoal on Canvas / Card | `#30302E` | `#FAF9F5` / `#F5F4ED` | **12.55 / 11.99:1** | PASS | PASS | Secondary emphasis, code |
| Muted on Canvas / Card / Strong | `#5E5D59` | `#FAF9F5` / `#F5F4ED` / `#E8E6DC` | **6.26 / 5.98 / 5.27:1** | PASS | PASS | Captions, body, labels |
| Canvas on Ink | `#FAF9F5` | `#141413` | **17.50:1** | PASS | PASS | Primary button, footer text, icon |
| White on Ink | `#FFFFFF` | `#141413` | **18.43:1** | PASS | PASS | Inputs / M3 `onPrimary` |
| Green on Canvas / Card / Strong | `#1F6E43` | `#FAF9F5` / `#F5F4ED` / `#E8E6DC` | **5.92 / 5.65 / 4.98:1** | PASS | PASS | Online / Done text & icons |
| Amber on Canvas / Card / Strong | `#8A5A00` | `#FAF9F5` / `#F5F4ED` / `#E8E6DC` | **5.63 / 5.38 / 4.74:1** | PASS | PASS | Warning / Connecting / Draft |
| Red on Canvas / Card / Strong | `#B3261E` | `#FAF9F5` / `#F5F4ED` / `#E8E6DC` | **6.20 / 5.93 / 5.22:1** | PASS | PASS | Offline / Failed / Delete |
| White on Red / White on Amber | `#FFFFFF` | `#B3261E` / `#8A5A00` | **6.54 / 5.93:1** | PASS | PASS | Filled destructive/restart CTA |
| Logo strand `@0.65` on Ink | `#AAA9A6` | `#141413` | **7.82–7.84:1** | PASS | PASS | App/launcher icon accent |
| **Hairline on Canvas / Card / Strong / White** | `#DEDCD1` | `#FAF9F5`/`#F5F4ED`/`#E8E6DC`/`#FFF` | **1.31 / 1.25 / 1.10 / 1.38:1** | — | **FAIL** | Borders, dividers, icon buttons |
| **Strong Hairline on Canvas / Card / Strong / White** | `#C2C0B6` | `#FAF9F5`/`#F5F4ED`/`#E8E6DC`/`#FFF` | **1.73 / 1.65 / 1.46 / 1.82:1** | — | **FAIL** | Input, OutlinedBtn, Switch borders |
| **Strong Surface on Card / Canvas** | `#E8E6DC` | `#F5F4ED` / `#FAF9F5` | **1.13 / 1.19:1** | — | **FAIL** | Tracks, pills, unchecked Switch |
| **Card on Canvas** | `#F5F4ED` | `#FAF9F5` | **1.05:1** | — | **FAIL** | Surface distinction |

### B. Android-Specific Computed Pairs (`a11y-android`)

| Pair / Context | FG | BG | Ratio | AA Text | AA UI |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `PendingDelete` icon `StatusAmber` on `Ink@0.85/White` (white photo) | `#8A5A00` | `#373736` | **2.00:1** | FAIL | **FAIL** |
| `PendingDelete` icon `StatusAmber` on `Ink@0.85/StrongSurf` (light bg) | `#8A5A00` | `#343431` | **2.12:1** | FAIL | **FAIL** |
| `PendingDelete` icon `StatusAmber` on `Ink@0.85/Black` (dark photo) | `#8A5A00` | `#111110` | **3.19:1** | FAIL | PASS |
| `PendingDelete` label `White` on `Ink@0.85/White` · `Black` | `#FFFFFF` | `#373736` · `#111110` | **11.87 / 18.89:1** | PASS | PASS |
| `HoldToConfirm` mid-sweep flip `White` on `StrongSurf` | `#FFFFFF` | `#E8E6DC` | **1.25:1** | **FAIL** | **FAIL** |
| Chip borders (`Green@0.25` / `Red@0.25` / `Amber@0.35`) on `CardOat` | `#B6C8B6`/`#DBB6AC`/`#C7B58F` | `#F5F4ED` | **1.60 / 1.69 / 1.82:1** | — | **FAIL** |
| `PhotoViewerBg` text (`White` / `White@0.72`) / Save border (`White@0.35`) | `#FFF`/`#BBBBBA`/`#606060` | `#0B0B0A` | **19.69 / 10.22 / 3.15:1** | PASS/PASS/— | PASS |
| `Scanner` buttons (`White` on `Black@0.55/White`), bottom (`White`/`@0.85` on `Black@0.65/White`) | `#FFF` / `#E6E6E6` | `#737373` / `#595959` | **4.76 / 6.98 / 5.60:1** | PASS | PASS |
| Disabled buttons* (`Canvas` on `Ink@0.25` Canvas/Card, `Ink@0.45` Card) | `#FAF9F5` | `#C0C0BC`/`#BDBCB6`/`#908F8B` | 1.73 / 1.81 / 3.07:1 | *(exempt)* | *(exempt)* |
| Disabled `PowerTile@0.55`* (title / sublabel / destructive icon) | `#7B7B79`/`#A4A39F`/`#D3857F` | `#F7F6F1`/`#F0EFE7` | 3.92 / 2.33 / 2.45:1 | *(exempt)* | *(exempt)* |

### C. Windows Desktop-Specific Computed Pairs (`a11y-desktop`)

| Pair / Context | FG | BG | Ratio | AA Text | AA UI |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `DANGER` on `DANGER_BG` (`error_banner` text) | `#B3261E` | `#F5E8E6` | **5.47:1** | PASS | PASS |
| `DANGER_BG` vs `SURFACE` / `DANGER*0.35` border (lin / sRGB) | `#F5E8E6` / `#E1C1BF`·`#DEA4A0` | `#F5F4ED` / `#F5E8E6` | **1.08 / 1.40–1.77:1** | — | **FAIL** |
| `TextEdit` `hint_text` (`egui` `weak_text_color`) on `WHITE` / `SURFACE` | `#868685` | `#FFFFFF` / `#F5F4ED` | **3.64 / 3.31:1** | **FAIL** | PASS |
| Loading `primary_button` (`BG` on `INK*0.75/SURFACE`, linear / sRGB) | `#FAF9F5` | `#858480` / `#4C4C4A` | **3.55 / 8.17:1** | **FAIL** / PASS | PASS |
| `pulse_dot` min alpha (`INK@45%` on `SURFACE` / `BG`) | `#908F8B` / `#92928F` | `#F5F4ED` / `#FAF9F5` | **2.94 / 2.96:1** | — | **FAIL** |
| `TRAY_ONLINE` / `TRAY_PAUSED` / `TRAY_OFFLINE` on `#FAF9F5` ring | `#1F9D5A`/`#D98A16`/`#C93B32` | `#FAF9F5` | **3.31 / 2.62 / 4.80:1** | — | PASS / **FAIL** / PASS |
| `TRAY_ONLINE` / `TRAY_PAUSED` / `TRAY_OFFLINE` on `#141413` logo | `#1F9D5A`/`#D98A16`/`#C93B32` | `#141413` | **5.29 / 6.67 / 3.65:1** | — | PASS |
| Tray `#FAF9F5` ring on Win light (`#EEEEEE`) / dark (`#1C1C1C`) taskbar | `#FAF9F5` | `#EEEEEE` / `#1C1C1C` | **1.10 / 16.18:1** | — | **FAIL** / PASS |

### D. Website-Specific Computed Pairs (`a11y-site`)

| Pair / Context | FG | BG | Ratio | AA Text | AA UI |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Footer focus ring `#141413` on footer `#141413`** | `#141413` | `#141413` | **1.00:1** | — | **FAIL** |
| **Focus ring `#141413` on laptop frame `#1E1E1C`** | `#141413` | `#1E1E1C` | **1.10:1** | — | **FAIL** |
| Frame inner border `#30302E` on `#1E1E1C` | `#30302E` | `#1E1E1C` | **1.26:1** | — | **FAIL** |
| Footer secondary links / frame titlebar | `#C2C0B6` | `#141413` / `#1E1E1C` | **10.10 / 9.15:1** | PASS | PASS |
| Phone preview `"Pending delete"` | `#FFC15C` | `#141413` | **11.44:1** | PASS | PASS |
| `.signal-dot` green `@0.45` on Strong / Canvas; ink `@0.45` on Canvas | `#8EB097`/`#97BAA5`/`#92928F` | `#E8E6DC`/`#FAF9F5` | **1.91 / 2.02 / 2.96:1** | — | **FAIL** |
| Muted nav on sticky `header/95` over `#141413` / `#E8E6DC` / `#1E1E1C` | `#5E5D59` | `#EEEEEA`/`#F9F8F4`/`#EFEEEA` | **5.67 / 6.20 / 5.68:1** | PASS | PASS |
| *Screenshot sample:* `win-terms` / `win-cloud-pin` disabled `Continue` | `#F4F3EC` / `#F7F6F0` | `#FDFCF6` | **1.08 / 1.05:1** | *(exempt)* | *(virtually invisible)* |
| *Screenshot sample:* `win-cloud-pin` input borders | `#CFCDC4` | `#FFFFFF` | **1.59:1** | — | **FAIL** |

---

## 8. Prioritized Remediation Roadmap & CI Verification Gates

### P0 — Blockers (Must Complete Before Any Release or Public Use)
- **Security:**
  1. **`SEC-01` / `SEC-02` / `SEC-06` (Relay):** Fail-closed mandatory `RELAY_TOKEN` with `timingSafeEqual`; per-device DO room IDs; non-evicting probe endpoint; app-layer E2EE (at minimum authenticating `POST /pair` & encrypting responses/telemetry/photos); streaming body caps, `pending`/WS limits, error cleanup, and edge rate limiting.
  2. **`SEC-04` / `SEC-09` / `SEC-20` (Local Trust & PIN):** Protected DACL on `C:\ProgramData\LaptopControl` (`SYSTEM` + `Administrators` only); DPAPI-wrap `photo.key`, `key.pem`, `relay.json`; migrate IPC to DACL'd Named Pipe; enforce server-side PIN unlock session token & fail-closed DB checks; serialize `verify_pin` & validate 6 digits upfront.
  3. **`SEC-10` / `SEC-11` (Elevation & Hijack):** Absolute `System32` paths + `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)` in installer/helper/service; de-elevate `open_leash()` to Medium Integrity.
  4. **`SEC-12` / `SEC-13` / `SEC-14` / `SEC-15` / `SEC-16` (Auth & Pairing):** Remove `start_screen` extra in release; `popUpTo` + `BackHandler` + `elapsedRealtime` on re-lock; fail closed when `!canAuthenticate()`; strict `QrPayloadParser` validation + `runCatching`; redact `token=` from startup `INFO` logs.
  5. **`SEC-03` / `SEC-07` (Supply Chain & Provenance):** Rebuild cleanly from a tagged commit; scope `cleanup_app_startup_entries` to verified install paths only; Authenticode-sign Windows binaries/scripts; fail release builds on missing keystore/binaries/`rc.exe`; ship `debuggable=false` R8-minified APK; publish automated `SHA256SUMS`/attestations.
- **Accessibility:**
  6. **`A11Y-AND-01`:** Add single-tap/dialog/`CustomAccessibilityAction` alternative to `HoldToConfirmButton`, switch hold timer off `tween()` to monotonic clock (immune to `ANIMATOR_DURATION_SCALE=0`), fix mid-sweep contrast & height.
  7. **`A11Y-DSK-01` / `A11Y-DSK-02` / `A11Y-DSK-04`:** Bind UIA names on all 5 desktop inputs + toggle labels; paint `2px INK` focus rings; add accessible manual pairing code copy/fallback.
  8. **`A11Y-SIT-01` / `A11Y-SIT-02` / `A11Y-SIT-03`:** Fix `1.00:1` footer focus ring; complete WAI-ARIA Tabs + hover/focus pause; add dynamic `document.title`, route announcer & `popstate` focus.

### P1 — High Priority (Next Hardening Milestone)
- **`SEC-05` / `SEC-08`:** Strict `https://`/`wss://` only everywhere; native WinRT verified toasts with real `notice_shown`, XML control-char stripping, and multi-event burst delivery.
- **`SEC-17`–`SEC-19`, `SEC-21`–`SEC-38`:** Relay header/route allowlisting; emergency revocation + encrypted DataStore + `data_extraction_rules.xml`; TLS cert expiry/CT pin/SANs + scoped bind; Event 4625 `LogonType` filter; API/IPC rate limits/timeouts; pause enforcement on all routes; JPEG validation + daily pruning + GCM AAD + `photo.key` fail-closed; firewall `program=`/`localsubnet`; `ipc_client` `.redirects(0)` + bounded JSON; `Local\LeashWakeEvent`; installer root reparse-point check + rollback + legacy leftovers; `TokenElevation` check; Android `FLAG_SECURE`, `photoId` allowlist, bounded bitmap/JSON decoding, mDNS `fp` enforcement; `site/public/_headers` (CSP/HSTS/`DENY`/`nosniff`).
- **A11Y P1:** Shared token contrast pass (`hairline`/`strongHairline`/`tracks` ≥ 3:1 across `design/leash-tokens.json`, `Color.kt`, `theme.rs`, `styles.css`), `A11Y-AND-02..06`, `A11Y-DSK-03/05/06/07/11`, `A11Y-SIT-04..11`.

### P2 — Hygiene, Low & Informational
- **`SEC-39`–`SEC-54`:** WS `Origin`/telemetry hygiene; `/health` minimization; `abs_diff` timestamp + atomic pairing txn; lock-ack; QR percent-encoding + `nosniff`/`no-store`; tray PIN & `show_*` resets; `zeroize` + `WDA_EXCLUDEFROMCAPTURE`; Android release log stripping, `network_security_config.xml`, retention sync; remove stale `agent/installer/Cargo.lock`, add Gradle lock/verification metadata, self-host fonts, update `wrangler.toml` `compatibility_date`, refresh `site/package-lock.json` `"name"`, run `npm ci`, strip PDB paths, update all stale docs & recapture screenshots (`win-*.png`), add Android/agent/relay security unit tests.
- **A11Y P2:** `A11Y-AND-07..16`, `A11Y-DSK-08..14`, `A11Y-SIT-12..18`.

### Recommended Automated CI Gates
1. **Supply Chain & Build Provenance:** `cargo audit`, `cargo deny`, `npm audit` (with `npm ci`), Gradle `verification-metadata.xml` check, fail CI if `keystore.properties` or `rc.exe` is missing, verify Authenticode + `apksigner` release cert + `debuggable=false` + `RT_MANIFEST`, auto-generate & verify `SHA256SUMS` against `site/src/components/Layout.tsx`.
2. **Static Security Checks:** Fail on bare `Command::new("net"|"powershell.exe"|"sc.exe"|"reg"|"netsh"|"rundll32.exe"|"wevtutil")`, `http://`→`ws://` downgrade strings, `.hostnameVerifier { _, _ -> true }`, `start_screen` outside debug, `info!(.*qr_payload)`, and missing `site/public/_headers`.
3. **Unit & Integration Tests:** Relay fail-closed token/isolation/`pending`/oversize tests; agent concurrent PIN lockout, pause-route enforcement, `i64::MIN` timestamp, JPEG/AAD/corrupt-key tests; Android `QrPayloadParserTest` fuzz matrix, `PinnedTlsClient`, `MainActivity` lock/Back-stack tests.
4. **Accessibility Gates:** Automated WCAG luminance unit test over `leash-tokens.json`/`Color.kt`/`theme.rs`/`styles.css`; Compose semantics tests (`Role.Tab`, `isHeading()`, `CustomActions`, `48dp` targets, `fontScale=2.0f`); `axe-core` / Playwright keyboard + contrast checks across all 5 `site/` routes; Windows UIA tree snapshot check on `Leash.exe` verifying named `TextEdit` controls.
