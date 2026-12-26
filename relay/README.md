# LaptopControl Cloudflare Worker Relay

Replaces Tailscale so your Android phone can reach your Windows 11 laptop from anywhere (mobile data or any Wi-Fi) without router port forwarding.

Your phone's **ECDSA P-256 Android Keystore signatures** pass through untouched to `agent-service`, so the relay cannot forge or replay commands.

## Deploy in 3 steps

1. Install dependencies & log in to Cloudflare:
   ```powershell
   cd f:\Laptop\relay
   npm install
   npx wrangler login
   ```
2. Set a secret token shared between your laptop and the Worker:
   ```powershell
   npx wrangler secret put RELAY_TOKEN
   ```
3. Deploy:
   ```powershell
   npx wrangler deploy
   ```
   Copy the printed `https://laptopcontrol-relay.<your-subdomain>.workers.dev` URL!

## Configure on your Windows laptop

Set `LAPTOPCONTROL_RELAY_URL` and `LAPTOPCONTROL_RELAY_TOKEN` (or save them in `C:\ProgramData\LaptopControl\relay.json`):

```json
{
  "relay_url": "https://laptopcontrol-relay.<your-subdomain>.workers.dev",
  "relay_token": "<your-secret-token>"
}
```

Restart `LaptopControlService` (`sc.exe stop LaptopControlService && sc.exe start LaptopControlService`), then paste the Worker URL into the **Cloudflare Worker URL** field when pairing on your phone.
