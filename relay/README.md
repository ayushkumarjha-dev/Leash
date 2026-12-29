# Leash Cloudflare Worker Relay

Hardened Cloudflare Worker + Durable Object relay so your Android phone can reach your Windows 11 laptop over outbound **WSS** without router port forwarding.

Your phone's **ECDSA P-256 Android Keystore signatures** pass through untouched to `agent-service`, and the relay passes through **`X-Leash-E2EE: v1`** / **`X-Leash-E2EE-Eph`** headers for application-layer end-to-end encryption.

> **Security model note:** TLS terminates at Cloudflare's edge. Do **not** send pairing tokens, webcam photos, or telemetry over the relay without `X-Leash-E2EE: v1` enabled on both the desktop agent and Android client.

## Security Controls

- **Fail-closed `RELAY_TOKEN` (required, ≥ 32 chars):** Both the Worker entrypoint and `RelayRoom` return `503` if `RELAY_TOKEN` is missing or shorter than 32 characters, and compare SHA-256 digests with `crypto.subtle.timingSafeEqual` (`401` on mismatch).
- **Per-device room isolation (`X-Relay-Room`):** Send `X-Relay-Room: <id>` matching `^[A-Za-z0-9_-]{8,64}$` (invalid values return `400`). Omitting the header falls back to `"default"` for backwards compatibility only — configure a unique random room ID per laptop.
- **Non-evicting probe (`GET /relay/probe`):** Authenticated `GET /relay/probe` returns `200 {"ok":true,"protocol":"leash-relay-v2"}` without upgrading to a WebSocket or evicting an active agent socket.
- **Browser origin blocking:** `/relay/agent` rejects requests carrying an `Origin` header (`403`) to prevent cross-site WebSocket hijacking.
- **Strict route & method allowlist:** Only `POST /pair`, `GET /status`, `GET /activity`, `GET /live` (WebSocket upgrade only), `POST /power`, `DELETE /power`, `POST /camera`, `GET /photos`, `GET /photos/:id`, and `DELETE /photos/:id` (`:id` matches `^[A-Za-z0-9_-]{1,64}$`) are proxied. Other `/relay/*` paths, traversal sequences, percent-encoded slashes/dots, and query strings are rejected.
- **Header filtering:** Caller-supplied `x-relay-auth-only`, `x-relay-token`, `x-relay-room`, `x-via-relay`, `host`, `cf-*`, and hop-by-hop headers are stripped. Only explicit allowlisted headers (including `x-signature` and `x-leash-e2ee` / `x-leash-e2ee-eph`) are forwarded. Responses always enforce `X-Content-Type-Options: nosniff` and `Cache-Control: no-store`.
- **Resource bounds:** Streaming body caps (`256 KiB` request, `4 MiB` tunnel response), max `32` in-flight requests (`503` when full), max `4` concurrent `/live` WebSockets (`429` when full, `15 min` session lifetime closing with `4001`), `64 KiB` valid-JSON telemetry cap, and immediate cleanup on send errors or agent disconnect.
- **Minimized `/health`:** Returns `{"status":"ok"|"offline","agent_online":boolean}` (`200`/`503`) without leaking connected client counts.
- **Edge rate limiting:** Configure Cloudflare WAF / Rate Limiting rules for `/health`, `/pair`, `/live`, and `/relay/*` in production; Durable Object bounds do not stop distributed floods prior to Worker invocation.

## Deploy in 3 steps

1. Install locked dependencies & log in to Cloudflare:
   ```powershell
   cd f:\Laptop\relay
   npm ci
   npx wrangler login
   ```
2. Set a strong secret token (**at least 32 characters**, e.g. 64 hex chars):
   ```powershell
   npx wrangler secret put RELAY_TOKEN
   ```
3. Deploy:
   ```powershell
   npx wrangler deploy
   ```
   Copy the printed `https://laptopcontrol-relay.<your-subdomain>.workers.dev` URL.

> Note: `relay/dist/` is a gitignored stale local build artifact and is not used by `wrangler deploy` (which deploys `src/index.ts`).

## Configure on your Windows laptop

Prefer configuring the relay URL and token through the desktop app setup flow so `agent-service` stores `relay.json` inside `C:\ProgramData\LaptopControl` with protected ACLs and DPAPI encryption.

If creating `C:\ProgramData\LaptopControl\relay.json` manually during administration:

```json
{
  "relay_url": "https://laptopcontrol-relay.<your-subdomain>.workers.dev",
  "relay_token": "<at-least-32-character-secret-token>",
  "room_id": "<unique-32-hex-device-room-id>"
}
```

Ensure `C:\ProgramData\LaptopControl` is locked down to `SYSTEM` and `Administrators` only (removing `BUILTIN\Users` and `CREATOR OWNER`) and avoid leaving plaintext `relay_token` files readable by standard local users. Always use `https://` URLs.

## Verify locally

```powershell
cd f:\Laptop\relay
npm test
```

Runs `node --test test/relay.test.mjs`, bundling `src/index.ts` with the local `esbuild` binary into a temporary directory (without modifying `relay/dist/`).
