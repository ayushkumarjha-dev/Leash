import { invoke } from "@tauri-apps/api/core";
import {
  MOCK_ACTIVITY,
  MOCK_DEVICE_NAME,
  MOCK_PAIRED_DEVICES,
  MOCK_QR_PAYLOAD,
} from "../mock/mockData";

export interface HelperDeviceView {
  device_id: string;
  device_name: string;
  last_seen: number;
  key_preview: string;
}

export interface ActivityEntryDto {
  id: number;
  title: string;
  detail: string;
  timestamp: number;
  is_alert: boolean;
}

export interface TelemetryDto {
  cpu_percent: number;
  ram_percent: number;
  ram_used_gb: number;
  ram_total_gb: number;
  battery: { percent: number; is_charging: boolean } | null;
  temperature_celsius: number | null;
}

export interface HelperStateDto {
  laptop_name: string;
  cert_fingerprint: string;
  local_address: string;
  relay_url: string | null;
  paused: boolean;
  camera_enabled: boolean;
  qr_payload: string;
  qr_expires_at: number;
  paired_devices: HelperDeviceView[];
  recent_activity: ActivityEntryDto[];
  telemetry: TelemetryDto;
}

export const isTauriRuntime = () =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const mockState: HelperStateDto = {
  laptop_name: MOCK_DEVICE_NAME,
  cert_fingerprint: "09:C6:B1:BE:D7:1B:73:4E",
  local_address: "127.0.0.1:8443",
  relay_url: "https://leash-relay.example.workers.dev",
  paused: false,
  camera_enabled: true,
  qr_payload: MOCK_QR_PAYLOAD,
  qr_expires_at: Math.floor(Date.now() / 1000) + 120,
  paired_devices: MOCK_PAIRED_DEVICES.map((d) => ({
    device_id: d.id,
    device_name: d.name,
    last_seen: Math.floor(Date.now() / 1000) - 5,
    key_preview: d.keyFingerprint,
  })),
  recent_activity: MOCK_ACTIVITY.map((a, i) => ({
    id: i + 1,
    title: a.title,
    detail: a.detail,
    timestamp: Math.floor(Date.now() / 1000) - (i + 1) * 120,
    is_alert: a.kind === "alert",
  })),
  telemetry: {
    cpu_percent: 16,
    ram_percent: 62,
    ram_used_gb: 9.9,
    ram_total_gb: 16.0,
    battery: { percent: 88, is_charging: true },
    temperature_celsius: 54,
  },
};

export async function fetchState(): Promise<HelperStateDto> {
  if (!isTauriRuntime()) return mockState;
  return invoke<HelperStateDto>("fetch_state");
}

export async function saveRelay(relayUrl: string, relayToken: string): Promise<HelperStateDto> {
  if (!isTauriRuntime()) return { ...mockState, relay_url: relayUrl || null };
  return invoke<HelperStateDto>("save_relay", { relayUrl, relayToken });
}

export async function refreshQr(): Promise<HelperStateDto> {
  if (!isTauriRuntime()) {
    return {
      ...mockState,
      qr_payload: `${MOCK_QR_PAYLOAD}&r=${Date.now()}`,
      qr_expires_at: Math.floor(Date.now() / 1000) + 120,
    };
  }
  return invoke<HelperStateDto>("refresh_qr");
}

export async function revokeDevice(deviceId: string): Promise<HelperStateDto> {
  if (!isTauriRuntime()) {
    return {
      ...mockState,
      paired_devices: mockState.paired_devices.filter((d) => d.device_id !== deviceId),
    };
  }
  return invoke<HelperStateDto>("revoke_device", { deviceId });
}

export async function updateSettings(
  paused?: boolean,
  cameraEnabled?: boolean,
): Promise<HelperStateDto> {
  if (!isTauriRuntime()) {
    return {
      ...mockState,
      paused: paused ?? mockState.paused,
      camera_enabled: cameraEnabled ?? mockState.camera_enabled,
    };
  }
  return invoke<HelperStateDto>("update_settings", { paused, cameraEnabled });
}

export async function getStartupEnabled(): Promise<boolean> {
  if (!isTauriRuntime()) return true;
  return invoke<boolean>("get_startup_enabled");
}

export async function setStartupEnabled(enable: boolean): Promise<boolean> {
  if (!isTauriRuntime()) return enable;
  return invoke<boolean>("set_startup_enabled", { enable });
}
