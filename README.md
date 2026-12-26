# Leash: Laptop Control

Control your Windows 11 laptop from Android over local Wi-Fi or a Cloudflare Worker relay.

## Repository Structure

- `android/` — Kotlin + Jetpack Compose Android app (Keystore ECDSA P-256, biometric unlock, QR pairing, live telemetry, camera gallery)
- `agent/` — Rust Windows 11 background service (`agent-service`), tray helper (`agent-helper`), and standalone installer (`installer`)
- `desktop/` — Tauri v2 + React + TypeScript + Tailwind desktop UI
- `relay/` — Cloudflare Worker + Durable Object WebSocket relay
- `site/` — React + TypeScript + Vite + Tailwind download website (Cloudflare Pages ready)
- `design/` — Shared design tokens (`leash-tokens.json`), logo (`leash-logo.svg`), and favicon (`leash-favicon.svg`)

## Security

- Never commit `RELAY_TOKEN`, `.env`, `.dev.vars`, `relay.json`, or `*.pem` / `*.key` files.
- The Cloudflare relay token only authenticates the tunnel; every laptop command requires a valid Android Keystore ECDSA P-256 signature and replay nonce.
