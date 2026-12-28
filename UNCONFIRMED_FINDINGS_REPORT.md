# Leash — Unconfirmed, Not Found & Cannot-Verify Findings Report

- **Audit Date:** 28 December 2026
- **Companion Report:** [SECURITY_AUDIT_REPORT.md](file:///f:/Laptop/SECURITY_AUDIT_REPORT.md)
- **Constraints Observed:** Read-only offline source & local artifact review — **no live servers contacted**, **no remote binaries downloaded**, **no project code modified**.

This report lists:
1. Findings with standalone status **NOT FOUND**, **FIXED**, or **CANNOT VERIFY** (currently `F-09`).
2. Individual **sub-claims** inside `PARTLY CONFIRMED` / `CONFIRMED` findings that were **NOT FOUND** or **CANNOT VERIFY** offline (`F-01`, `F-02`, `F-06`, `F-11`).

---

## 1. Standalone Findings Marked `NOT FOUND`, `FIXED`, or `CANNOT VERIFY`

### F-09 — Inadequate Cryptographic Randomness Usage (`NOT FOUND`)

- **External Report Severity:** Medium
- **Audit Status:** **`NOT FOUND`** *(optional defense-in-depth hygiene note only)*
- **Report Claim:** `rand::thread_rng()` is an inadequate cryptographic random source for IPC bearer tokens, pairing tokens, AES photo keys, photo IDs, and AES-GCM nonces; should be replaced with `rand::rngs::OsRng`.
- **Evidence Searched:**
  - `git grep -n 'thread_rng\|OsRng' -- agent/` found `rand::thread_rng()` in:
    - [camera_queue.rs](file:///f:/Laptop/agent/agent-service/src/camera_queue.rs#L47) (request ID)
    - [ipc.rs](file:///f:/Laptop/agent/agent-service/src/ipc.rs#L143) (`helper.token`)
    - [photos.rs](file:///f:/Laptop/agent/agent-service/src/photos.rs#L128), [L133](file:///f:/Laptop/agent/agent-service/src/photos.rs#L133), [L297](file:///f:/Laptop/agent/agent-service/src/photos.rs#L297) (photo ID, 96-bit AES-GCM nonce, 256-bit `photo.key`)
    - [store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L132) (pairing token)
    - [main.rs](file:///f:/Laptop/agent/agent-service/src/main.rs#L186) (unit test keypair only)
  - Note: Argon2id salt generation already uses `OsRng` directly ([store.rs](file:///f:/Laptop/agent/agent-service/src/store.rs#L399)).
  - **Crate version check ([agent/Cargo.lock](file:///f:/Laptop/agent/Cargo.lock#L3850-L3872)):**
    - `rand = "0.8.8"`
    - `rand_chacha = "0.3.1"`
    - `rand_core = "0.6.4"`
    - `getrandom = "0.2.17"`
  - **Direct inspection of `rand-0.8.8/src/rngs/thread.rs`:**
    ```rust
    // Line 48: "and is automatically seeded from [`OsRng`]."
    // Line 64: rng: Rc<UnsafeCell<ReseedingRng<Core, OsRng>>>,
    // Line 71: let r = Core::from_rng(OsRng)...
    // Line 131: impl CryptoRng for ThreadRng {}
    ```
- **Why NOT FOUND:** In `rand 0.8.8`, `ThreadRng` wraps `ReseedingRng<ChaCha12Core, OsRng>`, automatically seeded and periodically reseeded from the OS CSPRNG (`getrandom` → Windows CSPRNG), and formally implements `CryptoRng`. It is cryptographically secure for tokens, keys, IDs, and AES-GCM nonces on Windows (which has no `fork()` hazard that userspace CSPRNGs face on Unix).
- **Optional Hygiene Note:** Calling `OsRng` directly (already imported via `rand_core` / `argon2`) is still fine as a style preference to eliminate userspace RNG state altogether, but `thread_rng()` is **not** a security vulnerability in `rand 0.8.8`.
- **What Is Needed to Verify Differently:** Only if a future upgrade replaced `rand` with a non-CSPRNG or a platform CSPRNG failure existed — neither applies here.

---

## 2. Sub-Claims Marked `NOT FOUND` or `CANNOT VERIFY` Within Other Findings

### Wildcard CORS (`F-11` sub-claim) — `NOT FOUND`

- **Report Claim:** *"Additional issues include ... wildcard CORS ..."*
- **What Was Searched:**
  - `git grep -in 'access-control\|cors' -- agent/ android/ relay/ site/`
- **Evidence:** **Zero** matches in any source file (`site/package-lock.json` line `1142` matched only the base64 integrity hash substring `"CorS"`). Neither `relay/src/index.ts`, `agent-service`, `agent-helper`, nor `site/` emits `Access-Control-Allow-Origin: *` or configures `CorsLayer`.
- **What Is Needed to Verify Live:** Inspect live HTTP response headers (e.g., Cloudflare Worker or Pages edge rules configured outside the repository) via an authorized request.

### Live Cloudflare Worker `RELAY_TOKEN` Configuration (`F-01` sub-claim) — `CANNOT VERIFY`

- **Reason:** Cloudflare Worker secrets (`env.RELAY_TOKEN`) live in the Cloudflare dashboard/edge runtime and are not stored in the repository. No live requests or wrangler secret queries were executed per audit rules.
- **What Is Needed to Verify:** Confirm in Cloudflare Dashboard (or authorized `wrangler secret list`) that `RELAY_TOKEN` is actually configured on the deployed `laptopcontrol-relay` Worker, and enforce mandatory fail-closed checking in code so it cannot silently become optional.

### Remote GitHub Release `v2.1.0` Installer & APK Bytes (`F-02` & `F-06` sub-claims) — `CANNOT VERIFY`

- **Reason:** Audit rules prohibit sending requests to live servers, so `https://github.com/ayushkumarjha-dev/Leash/releases/download/v2.1.0/Leash-Setup.exe` and `Leash-Android.apk` were **not** downloaded.
- **What Was Verified Locally:**
  - Local `C:\Users\sanat\Desktop\Leash-v2.0.0\Leash-Setup.exe` (`6B1FA4F7EC1A6CBC3945EB25E504FBF1C7A68E98862FFEF9CF93994D24687AF3`) matches `f:\Laptop\agent\target\release\laptopcontrol-installer.exe` and **does** contain the uncommitted `cleanup_app_startup_entries` function absent from `v2.1.0` (`d083196`) and `HEAD` (`fe73e69`).
  - Website checksums in [Layout.tsx](file:///f:/Laptop/site/src/components/Layout.tsx#L10-L11) (`1CB188DF...` / `7CDF6FD4...`) do **not** match the local Desktop staged builds (`6B1FA4F7...` / `8BF19DCC...`) or the latest workspace APK (`231E0624...`).
- **What Is Needed to Verify:** Compute SHA-256 and inspect strings/signatures of the downloaded GitHub Release `v2.1.0` artifacts in an authorized offline environment, and compare against `1CB188DF...` / `7CDF6FD4...` and tag `v2.1.0`.

### Live Website CSP, HSTS & Response Headers (`F-11` sub-claim) — `CANNOT VERIFY`

- **Reason:** While `site/public/` has **no** `_headers` file and `site/index.html` has **no** CSP `<meta>` tag (confirmed missing in repo source), Cloudflare Pages can inject headers via dashboard Transform Rules outside Git. No live HTTP requests were made per audit rules.
- **What Is Needed to Verify:** Inspect response headers from `https://leash-app.pages.dev/` in an authorized session and add an explicit `site/public/_headers` file in Git so security headers are version-controlled.

### Fixed Findings

- **Count:** **0** — no finding in `F-01`–`F-11` has been remediated in the repository as of 28 December 2026.

---

## 3. Summary Table

| Item | Related Finding | Status | Reason |
| :--- | :---: | :---: | :--- |
| `rand::thread_rng()` inadequacy | `F-09` | **NOT FOUND** | `rand 0.8.8` `ThreadRng` is `ReseedingRng<ChaCha12Core, OsRng>` implementing `CryptoRng` |
| Wildcard CORS in repo code | `F-11` | **NOT FOUND** | Zero `Access-Control-Allow-Origin` / `CorsLayer` in `agent/`, `android/`, `relay/`, `site/` |
| Live `env.RELAY_TOKEN` presence | `F-01` | **CANNOT VERIFY** | Edge secret not in repo; live Cloudflare not queried |
| Remote GitHub Release `v2.1.0` bytes | `F-02`, `F-06` | **CANNOT VERIFY** | Live download skipped per audit rules (local staged builds verified) |
| Live Cloudflare Pages HTTP headers | `F-11` | **CANNOT VERIFY** | Missing in repo (`_headers` absent), live site not queried |
