# LaptopControl Architecture

## Overview

LaptopControl consists of two applications communicating over mutual/pinned TLS (never exposed to the public internet):

1. **Windows Agent (`/agent`)**
   - **Windows Service:** `tokio`, `axum`, `axum-server` (`rustls`), `sysinfo`, `windows-service` with automatic restart on failure.
   - **Session Helper:** `eframe` (`egui`), `tray-icon`, `qrcode`, `nokhwa`, Windows toast notifications, and screen lock.
2. **Android App (`/android`)**
   - Kotlin, Jetpack Compose, Material 3, Navigation Compose, Hilt, Coroutines/StateFlow, OkHttp, CameraX + ML Kit barcode scanner, BiometricPrompt, Android Keystore, DataStore, Room, Vico, Coil, NsdManager.

## Communication Contract

| Request | Purpose |
| --- | --- |
| `POST /pair` | Exchange the one-time QR token for this phone's public key |
| `GET /status` | Laptop name, state, and sensor availability |
| `POST /power` | Restart, shutdown, sleep, or lock, with optional delay |
| `DELETE /power` | Cancel a timed power action |
| `WS /live` | Performance telemetry every 2 seconds + events |
| `POST /camera` | Take one photo |
| `GET /photos`, `GET /photos/{id}` | List and download photos |
| `DELETE /photos/{id}` | Delete a photo |

Every request except `/pair` carries a signature, timestamp, and unique ID for replay protection.

## Security Model

- One-time, short-lived pairing token + laptop TLS certificate fingerprint embedded in QR code.
- App pins the laptop certificate.
- Android Keystore protects the phone's signing key with biometric authentication (30 s auth validity window for grouped/live requests).
- Fixed command allow-list only — no arbitrary shell execution.
- Stored photos are encrypted at rest and pruned per configured retention policy.
- Laptop displays a Windows notification for every remote command and photo capture.
