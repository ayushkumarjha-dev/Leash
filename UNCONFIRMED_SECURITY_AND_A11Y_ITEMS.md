# Leash — Unconfirmed, Not Found, Fixed & Cannot-Verify Items

- **Audit Date:** 28 December 2026
- **Repository:** `f:\Laptop` (`HEAD`: `6fbf899`; tag `v2.1.0`: `d083196`)
- **Companion Report:** [FULL_SECURITY_AND_A11Y_AUDIT_REPORT.md](file:///f:/Laptop/FULL_SECURITY_AND_A11Y_AUDIT_REPORT.md)
- **Prior Unconfirmed Report (Preserved Unchanged):** [UNCONFIRMED_FINDINGS_REPORT.md](file:///f:/Laptop/UNCONFIRMED_FINDINGS_REPORT.md)

This report inventories every item across all 7 specialist audits and Phase 1 synthesis checks whose status is **`NOT FOUND`**, **`CLEAN`**, **`FIXED`**, or **`CANNOT VERIFY`** (plus **`PARTLY CONFIRMED`** sub-claims requiring runtime verification), along with the exact manual steps needed to verify each runtime/live item.

---

## 1. Standalone `NOT FOUND` / Verified Clean Security Controls

| Item | Related ID(s) | Status | Verification Evidence |
| :--- | :---: | :---: | :--- |
| Inadequate cryptographic randomness (`rand::thread_rng()`) | `F-09` | **NOT FOUND** | `agent/Cargo.lock` pins `rand 0.8.8`, `rand_chacha 0.3.1`, `rand_core 0.6.4`, `getrandom 0.2.17`. Direct crate inspection verified `ThreadRng` wraps `ReseedingRng<ChaCha12Core, OsRng>` and implements `CryptoRng`; Argon2id salt uses `OsRng` directly ([store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L399)). Optional style note: calling `OsRng` directly is harmless hygiene, not a vulnerability. |
| Wildcard CORS (`Access-Control-Allow-Origin: *` / `CorsLayer`) | `F-11` | **NOT FOUND** | Zero source matches across `agent/`, `android/`, `relay/`, and `site/`. *(Live edge CORS rules: see §4.)* |
| Auth bypass via spoofed `x-relay-auth-only: 1` header | `SEC-17` / `REL-SEC-04` | **NOT FOUND** | Cross-review verified `ws_live` ([api.rs](file:///f:/Laptop/agent/agent-service/src/api.rs#L318)) sits inside `protected` behind `require_signed_request` (`api.rs:138-156`). Unauthenticated spoof returns `401` and consumes no nonce; signed spoof only downgrades WS upgrade to `200 {"ok": true}`. |
| SQL injection | `agent-service` | **CLEAN / NOT FOUND** | All `rusqlite` queries in `store.rs` and `photos.rs` use parameterized `params![...]` or static SQL. |
| Arbitrary shell / command injection | `agent-service`, `agent-helper`, `installer` | **CLEAN / NOT FOUND** | `PowerAction` strictly allowlists `lock`/`sleep`/`restart`/`shutdown` (`delay_seconds <= 86400`); PowerShell toast/shortcut/cleanup scripts pass dynamic strings via env vars (`$env:LC_*`, `$env:LEASH_*`); `wevtutil` args are hardcoded. |
| Server-side photo path traversal | `agent-service` | **CLEAN / NOT FOUND** | `GET`/`DELETE /photos/:id` resolves `id` via parameterized SQL lookup; filenames are server-generated `ph-<16 hex>.bin`. *(Android client URL concatenation still tracked as `SEC-33`.)* |
| TLS protocol/cipher downgrade & relay WS cert bypass | `agent-service` | **CLEAN / NOT FOUND** | `rustls 0.23.49` defaults (TLS 1.2/1.3, `ring` AEAD only); `tokio-tungstenite 0.24.0` uses `rustls-tls-webpki-roots` with no cert-validation bypass. |
| Nonce poisoning / replay window mismatch | `agent-service` | **CLEAN / NOT FOUND** | Nonce recorded strictly *after* ECDSA P-256 verification succeeds; 300 s retention > 120 s (`±60 s`) skew window; exact body bytes verified. |
| Unsound `unsafe` Rust / keylogging / credential harvesting / C2 | `agent/` | **CLEAN / NOT FOUND** | Single `unsafe` call (`GetSystemPowerStatus`, `telemetry.rs:150`) verified sound. Zero `SetWindowsHook`, browser/wallet/DPAPI harvesting, hardcoded third-party C2, or analytics SDKs. |
| SQLite WAL exposure | `agent-service` | **CLEAN / NOT FOUND** | WAL mode is never enabled (default rollback journal). |
| `site/` DOM XSS, storage, trackers, sourcemaps, open redirects | `site/` | **CLEAN / NOT FOUND** | Zero `dangerouslySetInnerHTML`, `innerHTML`, `eval`, `new Function`, `javascript:`, `fetch`/`XHR`/`WS`, `localStorage`/`sessionStorage`, cookies, analytics, prod sourcemaps, or open redirects in `_redirects`; PNG chunks strictly `IHDR, sRGB, gAMA, pHYs, IDAT, IEND`; `favicon.svg` clean. |
| `relay/` plaintext secrets, query tokens, prototype pollution | `relay/` | **CLEAN / NOT FOUND** | No plaintext secrets in `wrangler.toml`; `RELAY_TOKEN` read from header only; `Map` lookup avoids prototype pollution; non-`"agent"` WS frames ignored for `http_response`/`telemetry`; `/health` sets `Cache-Control: no-store`. |
| `android/` backup, permissions, WebView, clipboard, redirects | `android/` | **CLEAN / NOT FOUND** | `android:allowBackup="false"`, minimal permissions (`INTERNET`, `ACCESS_NETWORK_STATE`, optional `CAMERA`), no `WebView`/`ClipboardManager`/external `startActivity`, no hardcoded secrets, pairing token transient, `followRedirects(false)` & `followSslRedirects(false)`, `UUID.randomUUID()` nonces, `X-Signature` header-only, `PinnedTlsClient` fails closed on missing/mismatched/truncated `fp`. |
| `agent-helper/` / `installer/` service path quoting, ACLs on install dir, temp camera files, clipboard | `agent/` | **CLEAN / NOT FOUND** | `sc.exe qc LaptopControlService` shows quoted `"C:\Program Files\Leash\LeashService.exe" --service`; `C:\Program Files\Leash` ACLs admin-only (`Users:(RX)`); `sc.exe sdshow` hardened default DACL; `camera.rs` captures in memory only (no temp files); `leash-32.rgba`/`leash-64.rgba` exact sizes (`4096`/`16384` B); zero leftover `RunOnce`/`HKLM\Run*`/`Startup`/Scheduled Task entries found on host. |
| Hardcoded default relay URL / PIN in `win-cloud-pin.png` | `SIT-SEC-07` | **NOT FOUND** | Verified [ui.rs](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L274), [L312](file:///f:/Laptop/agent/agent-helper/src/ui.rs#L312): `https://laptopcontrol-relay.workers.dev` and `000000` are `.hint_text(...)` placeholders, not default values. |

---

## 2. Standalone `NOT FOUND` / Verified Clean Accessibility Checks

| Component | Check / Positive Control | Status | Evidence |
| :--- | :--- | :---: | :--- |
| **`android/`** | Orientation lock (SC 1.3.4) | **NOT FOUND** | No `screenOrientation` lock in `AndroidManifest.xml`; `resizeableActivity` defaults `true`. |
| **`android/`** | RTL mirroring | **CLEAN** | `android:supportsRtl="true"`, zero hardcoded `Left`/`Right` padding, uses `Icons.AutoMirrored`. |
| **`android/`** | Font units & color-only badges (SC 1.4.1) | **CLEAN** | `Type.kt` uses `sp` throughout; status badges/nav/tiles pair icons + text with color. |
| **`android/`** | Main-screen insets, delete dialog, SC 2.5.8 | **CLEAN** | `Scaffold` `innerPadding` passed to `NavHost` (gap only in separate dialog window); high-contrast delete `AlertDialog` (`6.20:1`); smallest control `44dp` (passes WCAG 2.5.8, fails Android 48dp per `A11Y-AND-10`). |
| **`agent-helper/`** | AccessKit enabled & text contrast (`DSK-A11Y-15`) | **CLEAN** | `eframe 0.29.1` enables `accesskit` + `accesskit_windows 0.23.2` on `InitialTreeRequested`; all enabled text passes AA (`4.74–18.43:1`); `status_pill` uses text + symbol; `primary_button`/`secondary_button` `44–46px`; disabled buttons explain why; `PinLock` auto-focuses `PasswordInput`; `SPI_GETCLIENTAREAANIMATION` queried correctly; all glyphs present in embedded TTFs. |
| **`site/`** | `lang`, zoom, headings, focus traps, native accordions, reduced-motion, active text contrast | **CLEAN** | `<html lang="en">`, zoomable viewport, clean heading hierarchy on all 5 routes, no focus traps/modals/`tabIndex > 0`, native `<details>/<summary>`, animations gated by `prefers-reduced-motion`, all active text passes AA (`≥4.98:1`), `favicon.svg` matches `design/leash-favicon.svg`. |

---

## 3. Fixed Findings

- **Count: `0`** of 19 prior findings (`F-01`–`F-11`, `N-01`–`N-08`) are fixed in `HEAD` (`6fbf899`).
  - *Partial progress noted (not counted as fixed):* `6fbf899` added `ViewportBuilder::with_icon(...)` in `agent-helper/src/main.rs:754` and `installer/src/main.rs:696-700`, fixing the default `e` titlebar icon on newly built binaries (though `site/public/releases/*.png` still depict the pre-`6fbf899` `e` icon).

---

## 4. `CANNOT VERIFY` & `PARTLY CONFIRMED` Items (With Exact Manual Verification Steps)

### A. Security — Live / Edge / Remote / Elevated Checks

| Item | Related ID(s) | Reason `CANNOT VERIFY` Offline | Exact Manual Verification Step |
| :--- | :---: | :--- | :--- |
| Live Cloudflare Worker `env.RELAY_TOKEN` secret, active deployed code vs `src/index.ts`, `workers.dev` exposure, WAF/rate limits & logging retention | `SEC-01`, `SEC-48`, `SEC-53` (`F-01`) | Edge runtime secrets/settings live outside Git; live Cloudflare not queried. | In Cloudflare Dashboard (or authorized `wrangler secret list --name laptopcontrol-relay`), verify `RELAY_TOKEN` is set and ≥32 random bytes, compare deployed Worker version timestamp against `relay/src/index.ts`, inspect WAF/rate-limit rules, `workers.dev` route, and observability log retention. |
| Remote GitHub Release `v2.1.0` binaries (`Leash-Setup.exe`, `Leash-Android.apk`) bytes, signatures & `cleanup_app_startup_entries` presence | `SEC-03`, `SEC-07` (`F-02`, `F-06`) | Live downloads skipped per offline audit rules. | Download both `v2.1.0` assets in an isolated authorized environment; run `Get-FileHash -Algorithm SHA256`, `Get-AuthenticodeSignature` on `.exe`, `apksigner verify --print-certs` + `aapt2 dump badging` on `.apk`; compare hashes to `Layout.tsx:10-11` (`1CB188DF...` / `7CDF6FD4...`) and inspect strings for `cleanup_app_startup_entries`. |
| Live Cloudflare Pages HTTP security & CORS headers (`CSP`, `HSTS`, `X-Frame-Options`, `nosniff`, `Access-Control-Allow-Origin`) | `SEC-38`, `F-11` | Edge Transform Rules could inject headers absent from `site/public/_headers`. | Run `curl -sI https://leash-app.pages.dev/` and `curl -sI https://leash-app.pages.dev/download`; confirm presence/absence of CSP, HSTS, `X-Frame-Options`, `nosniff`, `Referrer-Policy`, `Permissions-Policy`, and CORS headers. |
| Live CVE vulnerability feeds (`cargo audit`, `npm audit`, OSV/GHSA) | `SEC-48` | Offline constraint prohibits contacting advisory databases. | Run `cargo audit` in `agent/`, `npm audit` in `relay/` and `site/`, and OWASP Dependency-Check / OSV-Scanner against `android/` dependencies (after generating Gradle lockfile). |
| Android `DeviceKeyManager` hardware backing (StrongBox vs TEE vs software) | `SEC-18` | Runtime device property varies by handset hardware. | On target Android devices, inspect `KeyFactory.getInstance(key.algorithm, "AndroidKeyStore").getKeySpec(key, KeyInfo::class.java).securityLevel` (API 31+) or `isInsideSecureHardware` (API 26–30). |
| Compiled Android **release** APK hardening (`R8`, signing cert, merged manifest) | `SEC-35`, `SEC-07` | Read-only constraint prevented building `assembleRelease`; only debug APKs exist locally. | After configuring release keystore, build `assembleRelease` and run `apksigner verify --print-certs` and `apkanalyzer manifest print` (confirm `debuggable=false`, `PreviewActivity` absent, R8 mapping generated). |
| Windows `Audit Logon` Failure auditing policy on local host | `SEC-21` / `SEC-30` | `auditpol /get /subcategory:Logon` returned `Error 0x00000522` (non-elevated shell). | Run `auditpol /get /subcategory:Logon` in an **elevated** PowerShell/cmd prompt and verify `Failure` (or `Success and Failure`) is enabled. |
| Runtime integrity level of currently running `Leash.exe` (PID 1708) & VM edge cases | `SEC-11`, `SEC-30`, `SEC-31` | Process token inspection requires checking live session; VM scenarios not executed. | Check `Leash.exe` integrity level via Process Explorer / `whoami /groups` inside child prompt. In a test VM: (a) stop `LanmanServer` and run installer (`SEC-31`), (b) test UAC over-the-shoulder elevation from a standard account (`SEC-30`). |

### B. Accessibility — Runtime Assistive Tech, Device & Browser Checks

| Component | Item / Related ID(s) | Exact Manual Verification Step |
| :--- | :--- | :--- |
| **`android/`** | `HoldToConfirmButton` with `ANIMATOR_DURATION_SCALE = 0` (`A11Y-AND-01`, `PARTLY CONFIRMED`) | Run `adb shell settings put global animator_duration_scale 0`, tap `Restart`/`Shutdown` briefly on physical device, and confirm whether `tween(1400)` collapses immediately. Restore scale to `1` afterward. |
| **`android/`** | TalkBack traversal, Switch Access / keyboard, pager vs pinch-zoom gesture conflict (`A11Y-AND-01/03/06`) | Enable TalkBack & connect Switch Access or Bluetooth keyboard; traverse every screen, `BottomNavBar`, `ModalBottomSheet`s, `FullScreenPhotoPagerDialog`, and `HoldToConfirmButton`. Verify double-tap-and-hold and `HorizontalPager` vs `detectTransformGestures`. |
| **`android/`** | OS Dark Theme status/nav bar icons (`A11Y-AND-08`, `PARTLY CONFIRMED`) & API 35 dialog insets (`A11Y-AND-06`) | Enable Android Dark Theme on API 34/35; verify status/nav bar icon contrast over `#FAF9F5` and inspect `FullScreenPhotoPagerDialog` header/actions for cutout or gesture-bar overlap. |
| **`android/`** | `BiometricPrompt` `BIOMETRIC_STRONG \| DEVICE_CREDENTIAL` on API 26–29 (`A11Y-AND-12`) | Launch Unlock on API 28/29 emulator/device; verify no `IllegalArgumentException` and clean PIN/pattern fallback. |
| **`android/`** | Live 200% font scale, 320dp reflow & landscape (`A11Y-AND-09`, `A11Y-AND-11`) | Set Font Size = Largest & Display Size = Largest; rotate to landscape across Unlock, Home, Performance, Camera, Settings, and both bottom sheets. |
| **`agent-helper/`** | Live NVDA, Narrator, JAWS, UIA tree (`A11Y-DSK-16`) | Launch `Leash.exe` with Narrator (`Win+Ctrl+Enter`), NVDA, and JAWS; inspect UIA tree in `Accessibility Insights for Windows` across all 6 screens, triggering validation errors and lockout. |
| **`agent-helper/`** | Tray `Win+B` keyboard invocation (`A11Y-DSK-10`) & Windows Contrast Themes (`A11Y-DSK-05`) | Press `Win+B`, arrow to Leash tray icon, test `Space`/`Enter`/`Shift+F10`/Menu key. Switch through `Aquatic`, `Desert`, `Dusk`, `Night sky`, and Dark mode; verify legibility & focus rings. |
| **`agent-helper/`** | `egui_glow` linear vs sRGB blending (`A11Y-DSK-06`), 125–200% DPI & QR scan (`A11Y-DSK-08/11`) | Color-pick rendered loading `primary_button` pixels; test 125–200% scaling across 1366×768 & 1920×1080 + multi-monitor DPI move; scan QR with Android TalkBack/glare/angles. |
| **`site/`** | Live browser, screen readers, axe-core/Lighthouse, Google Fonts fallback, `view()` scroll states, `forced-colors` (`SIT-A11Y-19`) | Serve `site/dist` locally; run axe DevTools + Lighthouse Accessibility on all 5 routes; test keyboard traversal in Chrome/Firefox/Safari; test NVDA, JAWS, VoiceOver; test 200% zoom & 320px/400% reflow with/without `animation-timeline: view()`; block `fonts.googleapis.com` to verify fallbacks; test Windows High Contrast / `forced-colors: active`. |

---

## 5. Summary Count Table

| Category | Count | Details |
| :--- | :---: | :--- |
| Claimed/Challenged Defects `NOT FOUND` (Security) | **4** | `F-09` (`rand::thread_rng()`), wildcard CORS (`F-11`), `x-relay-auth-only` auth bypass (`SEC-17`), hardcoded `win-cloud-pin.png` defaults (`SIT-SEC-07`) |
| Verified Clean Areas (Security & A11Y) | **15+** | Listed in §1 & §2 |
| `FIXED` Prior Findings | **0** | None of `F-01`–`F-11` or `N-01`–`N-08` remediated as of `6fbf899` |
| `CANNOT VERIFY` Security Verification Blocks | **8** | Live Worker secret/config, GH `v2.1.0` bytes, live Pages headers, live CVE feeds, StrongBox level, release APK inspection, elevated `auditpol`, runtime `Leash.exe` IL/VM tests |
| `CANNOT VERIFY` Accessibility Verification Blocks | **9** | Android (5 blocks), Windows Desktop (3 blocks), Website (1 comprehensive block) |
