# Leash — Independent Source & Artifact Security Audit Report

- **Audit Date:** 28 December 2026
- **Source Under Review:** External *Security Assessment Report: Leash Application* (by Rajveer Kushwaha, 28 December 2026)
- **Repository:** `f:\Laptop` (`HEAD`: `fe73e69`; tag `v2.1.0`: `d083196`; plus uncommitted working-tree changes)
- **Constraints Observed:** Read-only audit — **no project code modified**, **no live servers probed or attacked**, **no installer/uninstaller executed**, **no secret values copied**.

---

## 1. Executive Summary

Each of the 11 findings (`F-01`–`F-11`), all "no evidence" claims, and all claimed positive security controls from the external assessment were independently verified against the repository source code, Git tags (`v1.0.0`–`v2.1.0`), local build artifacts, Android APK manifests/certificates, `Cargo.lock` / crate source (`rand 0.8.8`), and local Windows ACLs (`icacls`).

### Verification Status Counts (`F-01`–`F-11`)

| Status | Count | Findings |
| :--- | :---: | :--- |
| **CONFIRMED** | 8 | `F-01`, `F-03`, `F-04`, `F-05`, `F-06`, `F-07`, `F-08`, `F-10` |
| **PARTLY CONFIRMED** | 2 | `F-02`, `F-11` |
| **NOT FOUND** | 1 | `F-09` |
| **FIXED** | 0 | — |
| **CANNOT VERIFY** *(standalone)* | 0 | *(specific live/remote sub-claims are documented in [UNCONFIRMED_FINDINGS_REPORT.md](file:///f:/Laptop/UNCONFIRMED_FINDINGS_REPORT.md))* |
| **Total** | **11** | |

### Independent Severity Counts (Confirmed + Partly Confirmed + New Issues)

| Severity | External Findings (`F-01`–`F-11`) | New Issues (`N-01`–`N-08`) | Total |
| :--- | :---: | :---: | :---: |
| **Critical** | 1 (`F-01`) | 0 | **1** |
| **High** | 6 (`F-02`*, `F-03`, `F-04`, `F-05`, `F-06`, `F-07`) | 4 (`N-01`, `N-02`, `N-03`, `N-04`) | **10** |
| **Medium** | 2 (`F-08`, `F-10`) | 3 (`N-05`, `N-06`, `N-07`) | **5** |
| **Low / Informational** | 1 (`F-11`) + 1 Not Found (`F-09`) | 1 (`N-08`) | **2** *(+1 NF)* |

*\*`F-02` is rated **High** rather than Critical because the discrepancy stems from uncommitted first-party legacy-startup cleanup code matching exact app names (`Leash`, `LaptopControl`, `Niyo`), not malicious third-party targeting or a compromised supply chain — though the binary-to-source gap itself is real and serious.*

> **Overall Verdict:** **HIGH RISK — DO NOT DISTRIBUTE AS PRODUCTION SOFTWARE** until `F-01`, `F-02`, `F-03`, `F-04`, `F-05`, `F-06`, `F-07`, and `N-01`–`N-04` are remediated and clean, signed, reproducible release artifacts are published.

---

## 2. Full Status Table (`F-01`–`F-11`)

| ID | Finding | Report Severity | Audit Severity | Status | Key Evidence |
| :--- | :--- | :---: | :---: | :---: | :--- |
| `F-01` | Insecure global relay architecture | Critical | **Critical** | **CONFIRMED** | [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L26-L50) |
| `F-02` | Undocumented uninstall ops in installer | Critical | **High** | **PARTLY CONFIRMED** | Uncommitted [ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L377-L478); absent in `v2.1.0`/`HEAD`; remote GH binary not fetched |
| `F-03` | Insecure ACLs & plaintext secret storage | High | **High** | **CONFIRMED** | `icacls C:\ProgramData\LaptopControl` + [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L102) |
| `F-04` | HTTP/WS transport downgrade | High | **High** | **CONFIRMED** | [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L133-L138), [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L647), [LaptopApiClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/LaptopApiClient.kt#L90-L91) |
| `F-05` | Insufficient WS auth & request restrictions | High | **High** | **CONFIRMED** | [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L120-L228) |
| `F-06` | Unsigned exes, debug APK, wrong checksums | High | **High** | **CONFIRMED** | `Get-AuthenticodeSignature`, `apksigner`, `aapt2`, [Layout.tsx](file:///f:/Laptop/site/src/components/Layout.tsx#L10-L11) |
| `F-07` | Unverified security notifications | High | **High** | **CONFIRMED** | [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L542), [api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L435), [platform.rs](file:///f:/Laptop/agent/agent-helper/src/platform.rs#L21) |
| `F-08` | Missing revocation & plaintext DataStore | Medium | **Medium** | **CONFIRMED** | [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L467-L478), [PairingPreferences.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/data/PairingPreferences.kt#L19) |
| `F-09` | Inadequate cryptographic randomness | Medium | **Informational** | **NOT FOUND** | `rand 0.8.8` `ThreadRng` implements `CryptoRng`, seeded from `OsRng` *(see [UNCONFIRMED_FINDINGS_REPORT.md](file:///f:/Laptop/UNCONFIRMED_FINDINGS_REPORT.md))* |
| `F-10` | Hostname check disabled & `0.0.0.0:8443` | Medium | **Medium** | **CONFIRMED** | [PinnedTlsClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/PinnedTlsClient.kt#L41-L44), [main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L146) |
| `F-11` | Config, headers, CORS, exports & docs | Low / Info | **Low** | **PARTLY CONFIRMED** | Missing `_headers`, debug exports, dev paths, stale docs; **wildcard CORS NOT FOUND** |

---

## 3. Detailed Findings — Confirmed & Partly Confirmed

### F-01 — Critical: Insecure Global Relay Architecture (`CONFIRMED`)

**Claim-by-claim check:**
- **Single global Durable Object:** CONFIRMED — [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L26)
  ```ts
  const id = env.RELAY_ROOM.idFromName("default");
  ```
- **Optional `RELAY_TOKEN`:** CONFIRMED — [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L31)
  ```ts
  if (env.RELAY_TOKEN) { ... }
  ```
- **Non-constant-time comparison:** CONFIRMED — [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L33)
  ```ts
  if (supplied !== env.RELAY_TOKEN) {
  ```
- **Active agent-session replacement:** CONFIRMED — [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L101-L105) closes existing `"agent"` WebSockets unconditionally whenever a new `/relay/agent` upgrade passes the Worker gate.
- **No route/method allowlist:** CONFIRMED — [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L176-L228) forwards every HTTP request other than `/health`, `/relay/agent`, and `/live` WS upgrade.
- **Unbounded `pending` map:** CONFIRMED — [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L47-L50), inserted at lines `151` and `211` with no max-entry limit.

**Severity note:** **Critical** (matches report). Note: whether `RELAY_TOKEN` is currently set in the live Cloudflare Worker deployment **cannot be verified offline**; if it is set, remote callers cannot connect to `/relay/agent` without knowing it. However, the single global DO ID means the relay cannot safely isolate multiple users/laptops on one deployment.

**Exploitation conditions & impact:** If `RELAY_TOKEN` is unset or leaked (or shared across users), any attacker can hijack the `"agent"` slot, intercept tunneled requests/responses (including base64 photos), inject forged telemetry to connected phones, or exhaust DO memory via concurrent pending requests.

**Fix:** Derive the DO name from an authenticated per-device ID (`idFromName(deviceId)`), fail closed when `RELAY_TOKEN` is missing, compare tokens in constant time (e.g., HMAC-SHA256 + `crypto.subtle.timingSafeEqual`), reject duplicate active agent connections (or require signed challenge-response), enforce an explicit `(method, path)` allowlist, and cap `pending.size` + per-IP/device rate limits.

---

### F-02 — High *(Report: Critical)*: Undocumented Uninstall Operations in Distributed Installer (`PARTLY CONFIRMED`)

**Claim-by-claim check:**
- **Absent from `v2.1.0` tag and `main`/`HEAD`:** CONFIRMED.
  - `git rev-list -n 1 v2.1.0` → `d083196` (`HEAD` is `fe73e69`).
  - `git diff v2.1.0 HEAD -- agent/installer/src/ops.rs` → empty.
  - `git grep cleanup_app_startup_entries` across all tags (`v1.0.0`, `v1.1.0`, `v2.0.0`, `v2.1.0`) and `HEAD` → **0 matches**.
- **Present in local installer binary / uncommitted working tree:** CONFIRMED.
  - Uncommitted [agent/installer/src/ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L377-L478) adds `cleanup_app_startup_entries(bool)` (called on **both install** at line `263` and **uninstall** at line `333`).
  - Embedded PowerShell script checks `Run`, `RunOnce` (`HKCU`, `HKLM`, `WOW6432Node`), `StartupApproved\Run`, User/Common Startup `.lnk` files, and Scheduled Tasks:
    ```powershell
    $exactNames = @('LaptopControlHelper','LaptopControl','Niyo','NiyoHelper','NiyoDesktop','LeashHelper')
    if ($includeLeash) { $exactNames += 'Leash' }
    $pathMarkers = @('\Program Files\Leash\','\Program Files\LaptopControl\','\Program Files\Niyo\','\agent-helper.exe','\niyo.exe')
    ```
  - Local `C:\Users\sanat\Desktop\Leash-v2.0.0\Leash-Setup.exe` (`25,635,328` B, SHA-256 `6B1FA4F7EC1A6CBC3945EB25E504FBF1C7A68E98862FFEF9CF93994D24687AF3`) is byte-for-byte identical to `f:\Laptop\agent\target\release\laptopcontrol-installer.exe` and `C:\Program Files\Leash\Leash-Uninstall.exe` (all built from this uncommitted working tree).
- **Remote GitHub Release `v2.1.0` binary:** **CANNOT VERIFY offline** (not downloaded per audit rules; see [UNCONFIRMED_FINDINGS_REPORT.md](file:///f:/Laptop/UNCONFIRMED_FINDINGS_REPORT.md)).

**Severity note:** Rated **High** (downgraded from Critical). It is genuinely an uncommitted binary-to-source discrepancy, and exact-name matching on `Leash` or `Niyo` could delete an unrelated startup entry/scheduled task sharing that exact name (especially since it runs on **install** too, not just uninstall). However, it targets exact names and project directory markers associated with this product's own former names rather than arbitrary third-party software.

**Fix:** Commit reviewed changes to Git, rebuild cleanly in CI from a tagged commit, restrict startup deletion to verified target paths under `C:\Program Files\Leash\` (or confirm before removing legacy names), and publish SLSA/build provenance + signed artifacts.

---

### F-03 — High: Insecure File Permissions & Plaintext Secret Storage (`CONFIRMED`)

**Claim-by-claim check:**
- **No explicit restrictive ACLs in code:** CONFIRMED — zero `icacls` / `SetNamedSecurityInfo` / ACL code anywhere in `agent/`.
- **Live Windows ACLs on `C:\ProgramData\LaptopControl`:** CONFIRMED via `icacls` (read-only):
  ```text
  C:\ProgramData\LaptopControl            BUILTIN\Users:(I)(OI)(CI)(RX)
                                          BUILTIN\Users:(I)(CI)(WD,AD,WEA,WA)
  C:\ProgramData\LaptopControl\photos     BUILTIN\Users:(I)(OI)(CI)(RX)
                                          BUILTIN\Users:(I)(CI)(WD,AD,WEA,WA)
  ...\key.pem, photo.key, helper.token,
  ...\relay.json, laptopcontrol.db        BUILTIN\Users:(I)(RX)
  ```
- **Plaintext `relay.json`:** CONFIRMED — [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L102) writes JSON directly via `std::fs::write(&path, json)?` with no DPAPI or Credential Manager protection. Also `photo.key` is raw 32 bytes ([photos.rs](file:///f:/Laptop/agent/agent-service/src/photos.rs#L298)), `key.pem` is unencrypted PEM ([tls.rs](file:///f:/Laptop/agent/agent-service/src/tls.rs#L40)), and `helper.token` is plaintext hex ([ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L146)).

**Exploitation conditions & impact:** Any non-administrator local user on the machine can read `relay.json` (steal relay token), `photo.key` (decrypt all `photos/*.bin`), `key.pem` (impersonate laptop TLS cert), `helper.token` (call privileged loopback IPC on `127.0.0.1:8444`), and `laptopcontrol.db` (extract `pin_hash` for offline cracking — see `N-06`). Users can also create/append files in `C:\ProgramData\LaptopControl` and `photos\`.

**Fix:** Apply explicit DACLs (disable inheritance) on `C:\ProgramData\LaptopControl` granting full access only to `SYSTEM` and `Administrators` (note: `Leash.exe` runs as the signed-in user and needs `helper.token` — move IPC auth to a named pipe with user-session ACLs or DPAPI-protected per-user secret rather than world-readable `helper.token`). Wrap `relay_token` and `photo.key` with DPAPI (`CryptProtectData` machine/SYSTEM scope).

---

### F-04 — High: Insecure HTTP/WebSocket Transport Downgrade (`CONFIRMED`)

**Claim-by-claim check:**
- `probe_relay()` accepts `http://` and converts to `ws://`: CONFIRMED — [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L133-L138):
  ```rust
  if !base.starts_with("https://") && !base.starts_with("http://") { ... }
  .replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
  ```
- `run_once()` converts `http://` to `ws://`: CONFIRMED — [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L340-L341).
- `update_relay` IPC route omits HTTPS validation: CONFIRMED — [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L647) calls `relay.save_and_connect(cfg)` with no `https://` check (unlike `setup_relay_and_pin` at [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L247)).
- `load_relay_config()` does not enforce `https://` for `relay.json` or `LAPTOPCONTROL_RELAY_URL`: CONFIRMED — [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L204-L224).
- Android `LaptopApiClient.openLiveWebSocket()` contains `.replaceFirst("http://", "ws://")`: CONFIRMED — [LaptopApiClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/LaptopApiClient.kt#L90-L91), partially mitigated by `ConnectionManager.toHttpsUrl()` ([ConnectionManager.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/ConnectionManager.kt#L212)) forcing `https://` before constructing `LaptopApiClient`.

**Note:** The desktop UI ([ui.rs](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L262)) and first-launch IPC endpoint ([ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L247)) *do* enforce `https://`, so normal first-time setup requires HTTPS, but `relay.json`, env vars, `/internal/relay`, and `probe_relay()` permit downgrade.

**Fix:** Reject non-`https://` URLs centrally inside `RelayManager::save_and_connect`, `load_relay_config`, `probe_relay`, `run_once`, and `LaptopApiClient.openLiveWebSocket` (throw/error instead of replacing `http://` with `ws://`).

---

### F-05 — High: Insufficient WebSocket Authentication & Request Restrictions (`CONFIRMED`)

**Claim-by-claim check:**
- `/live` verifies signature only during initial HTTP upgrade via `x-relay-auth-only: 1`: CONFIRMED — [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L120-L174).
- No device-bound session expiry, periodic re-auth, or max connection cap: CONFIRMED — accepted `"client"` WebSockets stay open indefinitely until closed.
- No HTTP route/method allowlist: CONFIRMED — [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L176-L228).
- Unbounded `pending` map: CONFIRMED — [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L47-L50).
- **Nuance:** Client→relay WebSocket frames are ignored (`if (!tags.includes("agent")) return;` at line `234`), so a hijacked client WS cannot send control commands over WS, only receive live telemetry indefinitely without re-authentication.

**Fix:** Enforce short-lived signed WS session tokens with expiry, close client sockets on revocation/timeout, cap concurrent `"client"` sockets, allowlist permitted HTTP methods/paths, and bound `pending.size`.

---

### F-06 — High: Unsigned Executables, Debug-Signed APK & Incorrect Checksums (`CONFIRMED`)

**Claim-by-claim check (local artifacts inspected read-only):**
- **Windows executables unsigned (`NotSigned`):** CONFIRMED via `Get-AuthenticodeSignature`:
  - `C:\Users\sanat\Desktop\Leash-v2.0.0\Leash-Setup.exe` — `NotSigned`
  - `F:\Laptop\agent\target\release\agent-helper.exe` — `NotSigned`
  - `F:\Laptop\agent\target\release\agent-service.exe` — `NotSigned`
  - `F:\Laptop\agent\target\release\laptopcontrol-installer.exe` — `NotSigned`
  - `F:\Laptop\agent\installer\target\release\LaptopControl-Setup.exe` — `NotSigned`
  - `C:\Program Files\Leash\{Leash.exe, LeashService.exe, Leash-Uninstall.exe}` — all `NotSigned`
- **Android APK debug-signed & `debuggable=true`:** CONFIRMED via `apksigner` & `aapt2`:
  - `Desktop\Leash-v2.0.0\Leash-Android.apk` and workspace `app-debug.apk`: `CN=Android Debug`, `android:debuggable=true`.
  - [android/app/build.gradle.kts](file:///f:/Laptop/android/app/build.gradle.kts#L44-L48) silently falls back to `signingConfigs.getByName("debug")` for `release` builds if `keystore.properties` is absent.
- **SHA-256 checksum mismatches:** CONFIRMED against local staged artifacts (website values in [Layout.tsx](file:///f:/Laptop/site/src/components/Layout.tsx#L10-L11)):
  - Windows listed: `1CB188DF0AC08040956D6F94328B979393B6818AED683B9D8F130995454CC4A0` (`24.48 MB` in [DownloadPage.tsx](file:///f:/Laptop/site/src/pages/DownloadPage.tsx#L49))
  - Local `Desktop\Leash-v2.0.0\Leash-Setup.exe`: `6B1FA4F7EC1A6CBC3945EB25E504FBF1C7A68E98862FFEF9CF93994D24687AF3` (`25,635,328` B / `24.45 MB`)
  - Android listed: `7CDF6FD434FF406DDB11E4D65566AFEEE49890ED9925C3F7AE0321397C0211EA`
  - Local `Desktop\Leash-v2.0.0\Leash-Android.apk`: `8BF19DCC14406E5D7ED790B4F09B2A1FC8A4E9E86FEB63BF12B2736B0E026043` (`43,749,694` B)
  - Local workspace `app-debug.apk`: `231E062407F47D6C8EA055FC83AA1F4ECF6EBB6170DD8537250D0C90F9CA9AE7` (`43,749,469` B)
  - *Remote GitHub Release `v2.1.0` binaries were not downloaded (per audit rules) — see [UNCONFIRMED_FINDINGS_REPORT.md](file:///f:/Laptop/UNCONFIRMED_FINDINGS_REPORT.md).*

**Fix:** Authenticode-sign Windows executables in CI, require a production Android release keystore (fail the build instead of falling back to `debug`), publish a release APK (`debuggable=false`, `isMinifyEnabled = true`), and auto-generate `SHA256SUMS` + website hashes directly from the final uploaded release artifacts.

---

### F-07 — High: Unverified Security Notifications (`CONFIRMED`)

**Claim-by-claim check:**
- **Trusts client-supplied `notice_shown` boolean:** CONFIRMED — [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L542) passes `req.notice_shown` straight into `photos.save_photo(...)` and logs `"Notice shown on laptop"` solely based on that boolean.
- **Hardcoded `true`:** CONFIRMED — [api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L435) returns `"notice_shown": true` unconditionally; [agent-helper/src/main.rs](file:///f:/Laptop/agent/agent-helper/src/main.rs#L440) passes literal `true` to `client.upload_photo(...)`.
- **PowerShell toast failures ignored:** CONFIRMED — [platform.rs](file:///f:/Laptop/agent/agent-helper/src/platform.rs#L10-L25) spawns a detached thread and executes `let _ = std::process::Command::new("powershell.exe")...output();` discarding exit status and errors.
- **Power operations may produce no toast:** CONFIRMED — `Sleep`, `Restart`, and `Shutdown` only log to `activity_log` ([api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L365)). `Leash.exe` displays a toast only if running and only checks `dto.recent_activity.first()` ([main.rs](file:///f:/Laptop/agent/agent-helper/src/main.rs#L282-L289)), so events are missed when `Leash.exe` is closed or when >1 event occurs within the 1.5 s polling interval.

**Fix:** Use native Windows WinRT toast APIs synchronously with checked `Result` before proceeding with camera capture, record the real delivery outcome (`notice_shown = false` on failure), fail closed on camera capture if notification fails, and iterate all activity IDs `> last_seen_activity_id`.

---

### F-08 — Medium: Missing Device Revocation & Plaintext Android Pairing Storage (`CONFIRMED`)

**Claim-by-claim check:**
- **Revocation blocked:** CONFIRMED — [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L467-L478) always returns `403 ONE_PHONE_ONLY`. `Store::revoke_device()` ([store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L268)) is compiled only under `#[cfg(test)]`. *(Note: intentional single-phone product requirement, though it leaves no rapid recovery path if a paired phone is lost or stolen short of uninstalling Leash.)*
- **Plaintext Android DataStore:** CONFIRMED — [PairingPreferences.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/data/PairingPreferences.kt#L19) uses standard unencrypted `preferencesDataStore(name = "laptopcontrol_prefs")`. *(Mitigated partially by OS app sandboxing and `android:allowBackup="false"` in `AndroidManifest.xml`.)*
- **Unintegrated cleanup helpers:** CONFIRMED — `clearPairing()` ([PairingPreferences.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/data/PairingPreferences.kt#L170)) and `deleteKey()` ([DeviceKeyManager.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/security/DeviceKeyManager.kt#L89)) have zero callers anywhere in `android/`.

**Fix:** Provide a PIN-authenticated emergency revoke/unpair action on Windows and an Android unpair flow that calls `clearPairing()` and `deleteKey()`. Wrap sensitive DataStore fields (relay URL, cert fingerprint, cached telemetry) with an Android Keystore AES-GCM key (e.g., Tink / Encrypted DataStore).

---

### F-10 — Medium: TLS Hostname Verification Disabled & `0.0.0.0:8443` Binding (`CONFIRMED`)

**Claim-by-claim check:**
- **Hostname verification disabled:** CONFIRMED — [PinnedTlsClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/PinnedTlsClient.kt#L41-L44):
  ```kotlin
  .hostnameVerifier { _, _ -> true }
  ```
  *(Note: strict SHA-256 leaf certificate pinning IS enforced in `checkServerTrusted` lines `23-32`, so normal MITM attacks are blocked unless `key.pem` itself is stolen — e.g., via `F-03`.)*
- **Wildcard interface bind:** CONFIRMED — [main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L146) binds `SocketAddr::from(([0, 0, 0, 0], port))`. Partially mitigated on Windows by the `Private`-profile-only firewall rule ([ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L220)).
- **SAN limitation:** [tls.rs](file:///f:/Laptop/agent/agent-service/src/tls.rs#L32-L36) includes only `localhost`, `127.0.0.1`, and `laptop_name` (no LAN IP SANs). Re-enabling hostname verification without adding dynamic IP SANs (or matching SANs via pinned host) will break LAN IP connections.

**Fix:** Restrict binding to the active LAN/loopback interface (or dynamically rebind on network change), add current IP SANs or validate against expected peer identity alongside certificate pinning, and keep the firewall rule scoped to `LocalSubnet` on `Private` only.

---

### F-11 — Low / Informational: Configuration, Headers, Exports & Docs (`PARTLY CONFIRMED`)

| Sub-claim | Status | Evidence |
| :--- | :---: | :--- |
| Missing CSP & HSTS on website | **CONFIRMED** *(repo)* / **CANNOT VERIFY** *(live)* | `site/public/` contains only `_redirects`, `favicon.svg`, `releases/`; no `_headers` file and no CSP meta tag in [index.html](file:///f:/Laptop/site/index.html). Live response headers not queried offline. |
| Wildcard CORS | **NOT FOUND** | Zero `Access-Control-Allow-Origin` or `CorsLayer` matches across `agent/`, `android/`, `relay/`, `site/`. *(See [UNCONFIRMED_FINDINGS_REPORT.md](file:///f:/Laptop/UNCONFIRMED_FINDINGS_REPORT.md).)* |
| Exported Android debug-related components | **CONFIRMED** *(debug APK)* | `aapt2` shows `androidx.compose.ui.tooling.PreviewActivity` (`exported=true`, from `debugImplementation`) and `androidx.profileinstaller.ProfileInstallReceiver` (`exported=true`, guarded by `android.permission.DUMP`). `MainActivity` is `exported=true` as required for `LAUNCHER`. |
| Developer build-machine paths in binaries | **CONFIRMED** | `Leash-Setup.exe` contains `C:\Users\sanat`, `F:\Laptop\agent\target\release\build\...`, `agent_helper.pdb`, `agent_service.pdb`, `laptopcontrol_installer.pdb` (`1,605` matches). |
| Legacy product identifiers | **CONFIRMED** | `LaptopControlService`, `C:\ProgramData\LaptopControl`, `laptopcontrol.db`, `com.laptopcontrol.app`, `laptopcontrol-relay`, `tailscale_address`. |
| Incomplete cleanup | **PARTLY CONFIRMED** | [ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L300-L370) cleans service, shortcuts, firewall, registry, and `%ProgramData%\LaptopControl`. However, [uninstall-service.ps1](file:///f:/Laptop/agent/scripts/uninstall-service.ps1#L9) intentionally leaves `%ProgramData%\LaptopControl` intact. |
| Outdated documentation | **CONFIRMED** | [README.md](file:///f:/Laptop/README.md#L23-L161) references deleted `desktop/` / Tauri / `7 unit tests`; [relay/README.md](file:///f:/Laptop/relay/README.md#L3) mentions Tailscale; [PROJECT_GUIDE.md](file:///f:/Laptop/docs/PROJECT_GUIDE.md#L249) says `*.enc` instead of actual `*.bin` ([photos.rs](file:///f:/Laptop/agent/agent-service/src/photos.rs#L130)). |
| mDNS disclosure of cert fingerprint | **CONFIRMED** *(informational)* | [mdns.rs](file:///f:/Laptop/agent/agent-service/src/mdns.rs#L27) broadcasts `fp` in TXT record. Low impact because TLS certificates are sent publicly during handshakes anyway. |

---

## 4. New Vulnerabilities Found (`N-01`–`N-08`)

### N-01 — High: Silent Biometric/Lock-Screen Bypass When No Screen Lock Is Enrolled
- **Location:** [MainActivity.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/MainActivity.kt#L48-L67)
- **Evidence:** When `BiometricHelper.canAuthenticate(this@MainActivity)` returns `false` (no fingerprint or PIN/pattern set), the app silently calls `onResult(UnlockState.Success)`.
- **Impact:** Completely bypasses unlock, pairing confirmation, power commands, camera viewing, and deletion checks on phones without a screen lock.
- **Fix:** Fail closed with an error screen instructing the user to enable a device screen lock before using Leash.

### N-02 — High: One-Time Pairing Token Logged in Plaintext at `INFO` Level
- **Location:** [agent/agent-service/src/main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L94)
- **Evidence:** `info!("One-time pairing QR payload (expires {expires_at}): {qr_payload}");`
- **Impact:** Anyone with log access during the 60-second startup window can read the pairing token and race to pair an attacker-controlled phone first (locking out the owner permanently under the single-phone rule).
- **Fix:** Omit `token=` (log only expiry timestamp and redacted indicator).

### N-03 — High: `start_screen` Intent Extra Bypasses `UnlockScreen`
- **Location:** [MainActivity.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/MainActivity.kt#L27), [LaptopControlNavHost.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/ui/navigation/LaptopControlNavHost.kt#L85)
- **Evidence:** `MainActivity` is `exported="true"` and passes `intent.getStringExtra("start_screen")` directly into `NavHost(startDestination = ...)`.
- **Impact:** Any local app or ADB caller can launch `MainActivity` with `start_screen="home"` (or `"performance"`, `"camera"`, `"settings"`) to skip `UnlockScreen` and read cached laptop name, CPU/RAM/battery/uptime values prior to biometric authentication. *(New signed requests still require Keystore auth.)*
- **Fix:** Remove `start_screen` intent routing from non-debug builds (or gate it behind `BuildConfig.DEBUG` and ignore it whenever `isPaired == true`).

### N-04 — High: Public Relay Endpoints Lack Auth Gate & Body Size Limit
- **Location:** [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L31) & [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L190)
- **Evidence:** `X-Relay-Token` is checked only on `/relay/agent`. Phone-facing routes (`/pair`, `/status`, `/live`, `/health`, `/power`, `/camera`, `/photos`) are publicly reachable by anyone knowing the Worker URL, and line `190` reads `await request.arrayBuffer()` with no size cap before forwarding.
- **Impact:** Unauthenticated internet traffic can hit Worker compute/bandwidth limits, send oversized bodies to trigger Worker OOM, probe `/health` for laptop online presence, and brute-force/flood `/pair` or `/status`.
- **Fix:** Reject oversized bodies (`Content-Length` + streaming byte cap, e.g., 256 KB on API requests), rate-limit `/pair` and `/health`, require a device/pairing token at the edge for `/health` and `/live`, and keep explicit tight length caps on `PairRequest` fields.

### N-05 — Medium: Hop-by-Hop TLS Only Through Cloudflare Relay (No E2EE)
- **Location:** [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L183-L228), [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L480-L530)
- **Evidence:** Both phone and laptop terminate TLS at the Cloudflare Worker, which parses and forwards plaintext HTTP headers, JSON telemetry/commands, and base64-encoded JPEG photos inside `RelayRoom`.
- **Impact:** Although accurately described as *"encrypted in transit"* in [README.md](file:///f:/Laptop/README.md#L140), traffic is **not** end-to-end encrypted against the relay operator or a compromised Worker deployment.
- **Fix:** Encrypt tunneled payloads end-to-end between Android and `LeashService` using a session key derived from the paired ECDSA/ECDH keys (e.g., X25519 + AES-256-GCM or Noise/HPKE).

### N-06 — Medium: Offline Cracking of 6-Digit PIN & Local IPC Impersonation (Amplifies `F-03`)
- **Location:** [store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L395-L408), [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L163-L180), `C:\ProgramData\LaptopControl\{laptopcontrol.db, helper.token}`
- **Evidence:** Combined with `F-03` (`BUILTIN\Users` read access), any local user can copy `pin_hash` and brute-force all 1,000,000 6-digit PINs offline (bypassing the 5-try lockout), or use `helper.token` to impersonate `agent-helper` against `127.0.0.1:8444` (pausing access, disabling camera, reading pending `lock_screen`/camera jobs, or uploading 5 MB arbitrary blobs into `photos/`).
- **Fix:** Fix `F-03` ACLs first; optionally enforce an 8+ char passphrase or DPAPI-bound key-stretched PIN verifier (HMAC with machine-protected secret before Argon2id).

### N-07 — Medium: Unfiltered Header Forwarding Across Relay Tunnel
- **Location:** [relay/src/index.ts](file:///f:/Laptop/relay/src/index.ts#L192-L196), [relay.rs](file:///f:/Laptop/agent/agent-service/src/relay.rs#L489-L497)
- **Evidence:** Every request header is copied verbatim into `tunnelReq.headers` and replayed into Axum; `relay.rs:497` appends `x-via-relay: 1` without removing any client-supplied `x-via-relay` or internal headers.
- **Impact:** Attackers can spoof `x-via-relay` on local LAN requests (confusing connection-type reporting) or smuggle unexpected headers into Axum handlers.
- **Fix:** Use an explicit allowlist of forwarded headers (`content-type`, `x-device-id`, `x-timestamp`, `x-nonce`, `x-signature`) and overwrite `x-via-relay` after stripping any incoming value.

### N-08 — Low: `AppUserModelId` Scope, Unsynced Photo Retention & Missing `nosniff`
- **Locations:** [ops.rs](file:///f:/Laptop/agent/installer/src/ops.rs#L228) (`HKCU` AUMID), [main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L71) (`DEFAULT_RETENTION_DAYS = 14` hardcoded; Android's 7/14/30-day setting is local only), [api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L484) (serves `image/jpeg` without magic-byte validation or `X-Content-Type-Options: nosniff`).
- **Fix:** Sync retention policy to the service, validate JPEG magic bytes on upload, add `X-Content-Type-Options: nosniff`, and review per-user vs per-machine AUMID registration.

---

## 5. Verification of Section 4 ("No Evidence" Claims) & Section 5 (Positive Controls)

### "No Evidence" Claims
| Area | Audit Result | Notes |
| :--- | :---: | :--- |
| Credential harvesting | **Confirmed — No evidence** | No browser/wallet/DPAPI/LSASS access found in `agent/`, `android/`, `relay/`, `site/`. |
| Keylogging | **Confirmed — No evidence** | Zero `SetWindowsHook`, `GetAsyncKeyState`, or `GetKeyboardState` calls. |
| Arbitrary shell execution endpoint | **Confirmed — No evidence** | [power.rs](file:///f:/Laptop/agent/agent-service/src/power.rs#L12-L19) strictly allowlists `lock`, `sleep`, `restart`, `shutdown`; no user-supplied command strings passed to `Command::new`. |
| Hardcoded third-party C2 | **Confirmed — No evidence** | Only GitHub Release/repo links (`site/`), Google Fonts (`site/index.html`), and user-configured Cloudflare Worker relay URL. |
| Unauthorized third-party data exfiltration | **Confirmed — No evidence** | Zero analytics/telemetry SDKs in `site/`, `android/`, or `agent/`; outbound traffic targets only configured relay and local LAN. |

### Positive Security Controls
| Control Claimed | Audit Result | Caveat |
| :--- | :---: | :--- |
| ECDSA P-256 request signing | **Verified** ([auth.rs](file:///f:/Laptop/agent/agent-service/src/auth.rs#L116-L120)) | — |
| Timestamp validation (±60 s) & replay nonces | **Verified** ([auth.rs](file:///f:/Laptop/agent/agent-service/src/auth.rs#L17), [store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L284-L294)) | — |
| AndroidKeyStore signing key | **Verified** ([DeviceKeyManager.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/security/DeviceKeyManager.kt#L21-L52)) | Bypassed if no screen lock enrolled (`N-01`) |
| Argon2id PIN hashing | **Verified** ([store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L399-L403), `OsRng` salt) | Offline crackable while `F-03` is open (`N-06`) |
| Progressive lockout after 5 wrong tries | **Verified** ([store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L463-L475): 30–600 s) | Bypassable offline via `F-03` (`N-06`) |
| AES-256-GCM photo encryption at rest | **Verified** ([photos.rs](file:///f:/Laptop/agent/agent-service/src/photos.rs#L127-L146)) | `photo.key` readable by `BUILTIN\Users` (`F-03`) |
| Android certificate fingerprint pinning | **Verified** ([PinnedTlsClient.kt](file:///f:/Laptop/android/app/src/main/java/com/laptopcontrol/app/network/PinnedTlsClient.kt#L23-L32)) | `hostnameVerifier` disabled (`F-10`) |
| Constant-time IPC helper-token check | **Verified** ([ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L184-L194)) | `helper.token` readable by `BUILTIN\Users` (`F-03`) |
| HTTP body-size restrictions | **Partly verified** (`api.rs`: 256 KB; `ipc.rs`: 8 MB) | Missing on `relay/src/index.ts:190` (`N-04`) |
| XML escaping in notification scripts | **Verified** ([platform.rs](file:///f:/Laptop/agent/agent-helper/src/platform.rs#L58-L64)) | Uses env vars, preventing script injection |

---

## 6. Prioritized Remediation Plan

1. **P0 — Immediate (before any further distribution):**
   - **`F-03` / `N-06`:** Restrict DACLs on `C:\ProgramData\LaptopControl` (`SYSTEM` + `Administrators` only), DPAPI-protect `relay.json` and `photo.key`, and replace world-readable `helper.token` IPC auth.
   - **`F-01` / `F-05` / `N-04`:** Isolate Durable Objects per device ID, require mandatory `RELAY_TOKEN` with constant-time comparison, prevent unauthorized session replacement, enforce route/method allowlists, add body-size caps, rate limits, and bounded `pending` maps.
   - **`F-02`:** Reconcile uncommitted `ops.rs` with Git, scope startup cleanup strictly to verified app-owned paths (and avoid running destructive cleanup on install without prompt), rebuild cleanly from a tagged commit.
2. **P1 — High:**
   - **`N-01` / `N-02` / `N-03`:** Fail closed when no Android screen lock exists, stop logging pairing tokens at `INFO`, and disable `start_screen` intent extra in release builds.
   - **`F-04`:** Enforce `https://` / `wss://` exclusively across `relay.rs`, `ipc.rs`, and `LaptopApiClient.kt`.
   - **`F-06`:** Authenticode-sign Windows binaries, fail Android `release` builds without a release keystore, ship `debuggable=false`, and automate SHA-256 checksum publishing.
   - **`F-07`:** Verify toast delivery synchronously before camera capture, fail securely if delivery fails, and emit notifications for all power events regardless of UI burst/tray state.
3. **P2 — Medium:**
   - **`N-05` / `N-07`:** Add end-to-end encryption over the relay and strict header allowlisting (overwrite `x-via-relay`).
   - **`F-08`:** Add authenticated emergency revocation/unpair (calling `clearPairing()` + `deleteKey()`) and encrypt sensitive DataStore keys.
   - **`F-10`:** Restrict bind address and add IP SANs alongside restored hostname verification.
4. **P3 — Low:**
   - **`F-11` / `N-08`:** Add Cloudflare Pages `_headers` (CSP, HSTS, `X-Content-Type-Options: nosniff`), strip PDB/build paths (`--remap-path-prefix`), update stale docs, sync photo retention days, and align JPEG validation.
