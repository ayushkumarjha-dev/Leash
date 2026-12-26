# LaptopControl: Antigravity Project Prompt

## Role and goal

You are a senior product designer and engineer. Build **LaptopControl**, a system for controlling my own Windows 11 laptop from my Android phone. It has two parts: a Rust agent on the laptop and a Kotlin Android app. **The UI is the top priority.** It must feel like a polished commercial product, not a demo. I am comfortable with both Rust and Kotlin.

## Features

- Pairing by scanning a QR code once, then fingerprint unlock on every app launch.
- Power: restart, shutdown, sleep, lock, and timed shutdown or restart with cancel.
- Performance: live CPU, RAM, battery and temperature, with short history charts.
- Camera: take a single photo on tap, and capture one automatically after a wrong Windows login password. The laptop always shows a notice when a photo is taken.
- Connection: works offline on the same Wi-Fi or phone hotspot, and from anywhere over Tailscale. The app switches automatically.

## Design system

- Jetpack Compose with Material 3, dark theme first, plus a light theme.
- Dark colors: background `#0B0F14`, surface `#141B23`, raised surface `#1C2530`, primary `#4DA3FF`, success `#3DDC97`, warning `#FFB84D`, danger `#FF5C6C`, main text `#F2F5F8`, secondary text `#9AA8B7`.
- Font: Inter, with tabular numbers for live values.
- Spacing on an 8 dp grid, 20 dp screen padding, 20 dp card corners, touch targets of at least 48 dp.
- Simple rounded outline icons from one set.
- Motion: 200 to 300 ms transitions, smooth gauge updates, light haptics on actions. Respect the system reduced-motion setting.
- Accessibility: readable contrast, content descriptions, large font support, and never color alone to show status.

## Android screens

Bottom navigation: Home, Performance, Camera, Settings.

1. **Welcome and pairing:** three short intro steps, then a QR scanner with a framed viewfinder, permission explanation, progress and success states, and a clear retry on failure.
2. **Unlock:** app logo and fingerprint prompt, with the device screen lock as fallback.
3. **Home:** laptop name, Online or Offline chip, connection type (Local or Remote) and last seen time. Show compact CPU, RAM, battery and temperature cards, then large buttons for Lock, Sleep, Restart and Shutdown, plus a timer option.
4. **Power confirmation:** bottom sheet naming the action and its effect. Restart and Shutdown need press-and-hold. Warn that the laptop will be unreachable after Sleep or Shutdown.
5. **Timed power:** preset chips of 15, 30 and 60 minutes plus a custom time, a live countdown banner and a Cancel button.
6. **Performance:** circular gauges for CPU and RAM, battery card with charging state, temperature card, and line charts for the last 1, 5 and 15 minutes. If a sensor is missing, show Unavailable, never a fake zero.
7. **Camera:** large Take photo button, capture progress, photo preview with time and zoom, and a gallery with filters for Manual and Wrong password. Allow save and delete.
8. **Settings:** paired laptop, unpair, theme, notifications, photo retention, connection addresses and activity log.

Every screen needs loading, empty, offline, error and success states. Disable controls when offline and explain why. Show the time of stale data.

## Laptop UI

A system tray icon with status colors, and a small window with: connection status, pairing QR code, paired phone with a Revoke button, recent activity, camera on or off toggle, start-up setting and Pause remote access. Use the same colors as the phone app. Show a Windows notification for every remote command and photo.

## Architecture

- **Rust service:** `tokio`, `axum`, HTTPS and WebSocket, `sysinfo`, `windows-service`, with automatic restart on failure.
- **Rust helper in the signed-in session:** tray, window, notifications, screen lock and camera (`nokhwa`).
- **Android:** Kotlin, Compose, MVVM, coroutines and Flow, Hilt, OkHttp, BiometricPrompt, CameraX with a barcode scanner, Android Keystore.

## Security

- QR code holds a one-time, short-lived pairing token and the laptop certificate fingerprint. The app pins that certificate.
- Each command is authenticated and protected against replay. Never expose a port to the public internet.
- Only allow the fixed commands listed above, with no general command execution.
- Protect service-to-helper communication, encrypt stored photos and delete them after the chosen retention period.

## Windows limits

- Wrong passwords come from Security Event ID 4625 and need logon auditing and admin rights.
- Test camera capture while locked. If it fails, say so in the UI.
- Temperature may need LibreHardwareMonitor.
- Waking a sleeping or powered-off laptop is out of scope.

## Build order

1. Design system and all screens with mock data. Show me screenshots and wait for approval.
2. Laptop tray window.
3. Pairing and secure connection.
4. Power controls.
5. Performance.
6. Camera and wrong-password capture.
7. Tailscale access, tests, installer and README.

Work one phase at a time, keep the project building after each, and report what you tested. Put code in `/agent`, `/android` and `/docs`.

## Detailed tech stack

Use the latest stable, mutually compatible versions and pin them.

### Laptop (Rust)

| Purpose | Choice |
| --- | --- |
| Async runtime | tokio |
| HTTPS and WebSocket | axum, axum-server, rustls |
| Certificate creation | rcgen |
| JSON | serde, serde_json |
| Windows service | windows-service |
| Windows APIs | windows crate |
| CPU, RAM, processes | sysinfo |
| Camera | nokhwa |
| Window and tray | egui (eframe), tray-icon |
| QR code | qrcode |
| Local discovery | mdns-sd |
| Database | rusqlite (SQLite) |
| Logging and errors | tracing, anyhow, thiserror |

### Phone (Kotlin)

| Purpose | Choice |
| --- | --- |
| UI | Jetpack Compose, Material 3, Navigation Compose |
| State | ViewModel, coroutines, StateFlow |
| Dependency injection | Hilt |
| Network | OkHttp, kotlinx.serialization |
| QR scanning | CameraX, ML Kit barcode scanning |
| Fingerprint | BiometricPrompt |
| Secrets | Android Keystore |
| Storage | DataStore, Room |
| Charts | Vico |
| Images | Coil |
| Discovery | NsdManager |

## Communication contract

| Request | Use |
| --- | --- |
| POST /pair | Exchange the one-time QR token for this phone's key |
| GET /status | Laptop name, state and sensor availability |
| POST /power | Restart, shutdown, sleep or lock, with optional delay |
| DELETE /power | Cancel a timed action |
| WebSocket /live | Performance every 2 seconds, plus events |
| POST /camera | Take one photo |
| GET /photos, GET /photos/{id} | List and download photos |
| DELETE /photos/{id} | Delete a photo |

Every request except pairing carries a signature, timestamp and unique ID. Errors return a code and a readable message.

## Step-by-step procedure

1. **Setup:** install Rust with the MSVC toolchain, Visual Studio C++ Build Tools, Android Studio and Tailscale (laptop and phone). Create the folders and a README. Done when both empty projects build.
2. **UI first:** build the theme, reusable components and every screen with mock data and previews. Done when I approve the screenshots.
3. **Tray window:** build the laptop interface with mock status. Done when it opens from the tray and matches the app.
4. **Service:** install, start at boot and recover from crashes. Done when it runs after a reboot before sign-in.
5. **Pairing:** create the certificate, show the QR code, store keys and add fingerprint unlock. Done when unpaired and revoked phones are rejected.
6. **Power:** implement each action, confirmation and cancel. Screen lock runs through the helper. Done when every action works on the real laptop.
7. **Performance:** stream readings, draw charts and handle missing sensors. Done when values roughly match Windows Task Manager.
8. **Camera:** add manual capture, then Event ID 4625 detection and the gallery. Done when each wrong password makes at most one photo, with a cooldown.
9. **Connectivity:** try local discovery first, then the Tailscale address. Done when it works on Wi-Fi without internet, on a hotspot and on mobile data.
10. **Release:** test reconnects and security, build an installer with uninstall and a signed APK, and finish the README.

The phone receives wrong-password alerts while it is connected. Missed alerts appear the next time the app connects.

## Fingerprint verification

The phone's fingerprint is how I verify myself before accessing the laptop. These rules apply to every screen and step above.

- Ask for a fingerprint when the app opens and again after 1 minute in the background.
- Ask again before pairing or unpairing, restart, shutdown, sleep, timed actions, taking a photo, and viewing or deleting photos.
- Protect the signing key in Android Keystore so it can only be used after a successful fingerprint check, not just a screen that hides the app. Allow a 30-second window for the live connection and grouped requests.
- Use the phone's screen PIN as a fallback if the fingerprint fails.
- UI: show a clear prompt naming the action, with cancel, failed and locked-out states. A cancelled check sends nothing.
- The laptop accepts commands only from the paired phone's key. Fingerprint data never leaves the phone.
