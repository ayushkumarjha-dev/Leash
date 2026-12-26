# LaptopControl Windows Agent

Will be implemented starting in Phase 2 (tray window) and Phase 3+ (Windows service, pairing, power, telemetry, camera & Event ID 4625 monitoring).

Planned crates:
- `agent-service`: headless Windows service (`tokio`, `axum`, `axum-server`, `rustls`, `sysinfo`, `windows-service`, `rusqlite`)
- `agent-helper`: signed-in desktop helper (`eframe`/`egui`, `tray-icon`, `qrcode`, `nokhwa`, `windows`)
