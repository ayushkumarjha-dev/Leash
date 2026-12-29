# Leash Windows Agent

Native Rust workspace (`agent/`) for Windows 11:

- **`agent-service` (`LeashService.exe`)**: Headless Windows SCM background service (`tokio`, `axum`, `axum-server`, `rustls`, `rcgen`, `rusqlite`, `p256`, `aes-gcm`, `argon2`, `hmac`, `subtle`, `zeroize`, `sysinfo`, `mdns-sd`, `tokio-tungstenite`, `tokio-rustls`, `windows-service`). Provides pinned HTTPS/WSS device API (`:8443`), E2EE v1 over the Cloudflare relay (`X-Leash-E2EE: v1` + encrypted telemetry), protected DACLs + DPAPI-wrapped secrets, loopback IPC (`127.0.0.1:8444`) with server-side `X-Unlock-Token` gating, Event ID 4625 interactive `LogonType` filtering, strict command allow-listing, and `LCP2` AES-256-GCM photo storage.
- **`agent-helper` (`Leash.exe`)**: Native `eframe`/`egui` desktop UI and system tray app (`tray-icon`, `qrcode`, `nokhwa`, `ureq` with redirects disabled and bounded reads). Uses `Local\LeashWakeEvent` for single-instance wake, `WDA_EXCLUDEFROMCAPTURE` on sensitive screens, real `notice_shown` toast reporting, AccessKit UIA labels/roles, manual pairing fallback, ISO/IEC 18004 quiet zones, and shared WCAG 2.2 AA palette tokens (`#7A7970` control borders).
- **`installer` (`Leash-Setup.exe`)**: Standalone elevated installer/uninstaller with Win32 `TokenElevation` check, `explorer.exe` token de-elevation when launching `Leash.exe`, protected `C:\ProgramData\LaptopControl` DACLs, scoped firewall rules (`program=` + `remoteip=localsubnet`), strict path-prefix startup cleanup, embedded `RT_MANIFEST` & `leash.ico`, staging/rollback, and `MoveFileExW` self-delete.
- **`scripts/`**: Hardened PowerShell helpers (`install-service.ps1`, `uninstall-service.ps1`) enforcing `ValidateRange`, ACL/reparse checks, `$LASTEXITCODE` checks, and scoped firewall rules.

Build & test (offline-friendly):

```powershell
cargo test --offline --workspace
cargo build --release -p agent-service -p agent-helper
cargo build --release -p installer
```
