export interface PairedDevice {
  id: string;
  name: string;
  model: string;
  lastSeen: string;
  keyFingerprint: string;
}

export interface ActivityItem {
  id: string;
  kind: "command" | "photo" | "alert";
  title: string;
  detail: string;
  time: string;
}

export const MOCK_DEVICE_NAME = "MRXPLOIT";

export const MOCK_PAIRED_DEVICES: PairedDevice[] = [
  {
    id: "dev-rmx3710",
    name: "Realme RMX3710",
    model: "Android 14 · Keystore ECDSA P-256",
    lastSeen: "Just now",
    keyFingerprint: "MFkwEw...L3BA==",
  },
];

export const MOCK_ACTIVITY: ActivityItem[] = [
  {
    id: "act-1",
    kind: "command",
    title: "Workstation locked",
    detail: "Signed command from Realme RMX3710 over Cloudflare Relay",
    time: "2m ago",
  },
  {
    id: "act-2",
    kind: "photo",
    title: "Manual webcam capture",
    detail: "Encrypted at rest (AES-256-GCM) · Windows notice shown",
    time: "14m ago",
  },
  {
    id: "act-3",
    kind: "alert",
    title: "Wrong Windows password (Event 4625)",
    detail: "Security snapshot captured automatically",
    time: "1h ago",
  },
];

export const MOCK_QR_PAYLOAD =
  "lc://pair?host=MRXPLOIT&token=9F4B2C8E1D7A3056&fp=09:C6:B1:BE:D7:1B:73:4E&relay=https://laptopcontrol-relay.example.workers.dev";
