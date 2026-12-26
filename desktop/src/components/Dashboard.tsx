import React, { useEffect, useState } from "react";
import {
  Activity,
  BatteryCharging,
  CheckCircle2,
  Cloud,
  Cpu,
  LayoutDashboard,
  MemoryStick,
  PauseCircle,
  PlayCircle,
  QrCode,
  Settings,
  Smartphone,
  Thermometer,
  Trash2,
} from "lucide-react";
import { QRCodeSVG } from "qrcode.react";
import { EditorialHeading, OatCard, ScreenDataState, StatePanel, StatusPill } from "./GlassUi";
import {
  getStartupEnabled,
  HelperStateDto,
  refreshQr,
  revokeDevice,
  setStartupEnabled,
  updateSettings,
} from "../api/backend";
import { MOCK_QR_PAYLOAD } from "../mock/mockData";

type Tab = "overview" | "devices" | "activity" | "settings";

function formatRelative(unixTs: number): string {
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - unixTs);
  if (diff < 60) return "Just now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
  return `${Math.floor(diff / 86400)}d ago`;
}

export function Dashboard({
  liveState,
  serviceError,
  onStateUpdate,
  onRetry,
  onOpenWizard,
}: {
  liveState: HelperStateDto | null;
  serviceError: string | null;
  onStateUpdate: (s: HelperStateDto) => void;
  onRetry: () => void;
  onOpenWizard: () => void;
}) {
  const [tab, setTab] = useState<Tab>("overview");
  const [showQrModal, setShowQrModal] = useState(false);
  const [startWithWindows, setStartWithWindows] = useState(true);

  useEffect(() => {
    getStartupEnabled().then(setStartWithWindows).catch(() => {});
  }, []);

  const navItems: { id: Tab; label: string; icon: React.ReactNode }[] = [
    { id: "overview", label: "Overview", icon: <LayoutDashboard className="h-4 w-4" /> },
    { id: "devices", label: "Devices", icon: <Smartphone className="h-4 w-4" /> },
    { id: "activity", label: "Activity", icon: <Activity className="h-4 w-4" /> },
    { id: "settings", label: "Settings", icon: <Settings className="h-4 w-4" /> },
  ];

  const dataState: ScreenDataState = serviceError
    ? "offline"
    : !liveState
    ? "loading"
    : "online";

  const laptopName = liveState?.laptop_name || "Windows 11";
  const paused = liveState?.paused ?? false;
  const cameraEnabled = liveState?.camera_enabled ?? true;
  const devices = liveState?.paired_devices ?? [];
  const activity = liveState?.recent_activity ?? [];
  const telemetry = liveState?.telemetry;
  const relayUrl = liveState?.relay_url;

  const togglePause = async () => {
    try {
      onStateUpdate(await updateSettings(!paused, undefined));
    } catch {}
  };

  const toggleCamera = async (next: boolean) => {
    try {
      onStateUpdate(await updateSettings(undefined, next));
    } catch {}
  };

  const toggleStartup = async (next: boolean) => {
    try {
      setStartWithWindows(await setStartupEnabled(next));
    } catch {}
  };

  const handleRevoke = async (id: string) => {
    try {
      onStateUpdate(await revokeDevice(id));
    } catch {}
  };

  const handleOpenQr = async () => {
    setShowQrModal(true);
    try {
      onStateUpdate(await refreshQr());
    } catch {}
  };

  return (
    <div className="grid min-h-[540px] gap-6 md:grid-cols-[180px_1fr]">
      <aside className="flex flex-col justify-between border-r border-[#dedcd1] pr-4">
        <div className="space-y-4">
          <div className="px-2">
            <div className="text-sm font-bold text-[#141413]">Leash</div>
            <div className="text-xs text-[#5e5d59]">{laptopName}</div>
          </div>

          <nav className="space-y-1" aria-label="Desktop navigation">
            {navItems.map((item) => {
              const active = tab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setTab(item.id)}
                  className={`flex w-full items-center gap-2.5 rounded-full px-3.5 py-2 text-xs font-medium cursor-pointer ${
                    active ? "bg-[#e8e6dc] text-[#141413]" : "text-[#5e5d59] hover:text-[#141413]"
                  }`}
                >
                  {item.icon}
                  {item.label}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="border-t border-[#dedcd1] pt-3 px-2 text-[11px] text-[#5e5d59]">
          Local: {liveState?.local_address || "127.0.0.1:8443"}
        </div>
      </aside>

      <div className="flex flex-col gap-6">
        {dataState !== "online" ? (
          <StatePanel
            mode={dataState}
            title={dataState === "loading" ? "Connecting to Leash service…" : "Leash service offline"}
            message={
              serviceError ||
              "Start LaptopControlService (agent-service.exe) to manage pairing and remote access."
            }
            onRetry={onRetry}
          />
        ) : (
          <>
            {tab === "overview" && (
              <div className="space-y-6">
                <div className="flex flex-wrap items-center justify-between gap-4">
                  <div className="space-y-2">
                    <EditorialHeading lead="Leash." statement="Your laptop is online." />
                    <div className="flex items-center gap-2">
                      <StatusPill
                        label={paused ? "Paused" : "Online"}
                        icon={<CheckCircle2 className="h-3.5 w-3.5" />}
                        active
                      />
                      <StatusPill
                        label={relayUrl ? "Cloud relay" : "Local Wi-Fi"}
                        icon={<Cloud className="h-3.5 w-3.5" />}
                      />
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <button type="button" onClick={togglePause} className="niyo-btn-secondary">
                      {paused ? <PlayCircle className="h-4 w-4" /> : <PauseCircle className="h-4 w-4" />}
                      {paused ? "Resume remote access" : "Pause remote access"}
                    </button>
                    <button type="button" onClick={handleOpenQr} className="niyo-btn-primary">
                      <QrCode className="h-4 w-4" />
                      Pair phone
                    </button>
                  </div>
                </div>

                <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                  {[
                    {
                      label: "CPU",
                      value: `${Math.round(telemetry?.cpu_percent ?? 0)}%`,
                      sub: "Live usage",
                      icon: <Cpu className="h-4 w-4 text-[#30302e]" />,
                    },
                    {
                      label: "RAM",
                      value: `${Math.round(telemetry?.ram_percent ?? 0)}%`,
                      sub: `${(telemetry?.ram_used_gb ?? 0).toFixed(1)} / ${(telemetry?.ram_total_gb ?? 0).toFixed(0)} GB`,
                      icon: <MemoryStick className="h-4 w-4 text-[#30302e]" />,
                    },
                    {
                      label: "Battery",
                      value: telemetry?.battery ? `${telemetry.battery.percent}%` : "N/A",
                      sub: telemetry?.battery?.is_charging ? "Charging" : "On battery",
                      icon: <BatteryCharging className="h-4 w-4 text-[#30302e]" />,
                    },
                    {
                      label: "Temperature",
                      value:
                        telemetry?.temperature_celsius != null
                          ? `${Math.round(telemetry.temperature_celsius)}°C`
                          : "Unavailable",
                      sub: telemetry?.temperature_celsius != null ? "Nominal" : "Sensor missing",
                      icon: <Thermometer className="h-4 w-4 text-[#30302e]" />,
                    },
                  ].map((stat) => (
                    <OatCard key={stat.label} className="p-4">
                      <div className="flex items-center justify-between text-xs text-[#5e5d59]">
                        <span>{stat.label}</span>
                        {stat.icon}
                      </div>
                      <div className="mt-2 text-2xl font-semibold text-[#141413] tabular-nums">
                        {stat.value}
                      </div>
                      <div className="mt-0.5 text-xs text-[#5e5d59]">{stat.sub}</div>
                    </OatCard>
                  ))}
                </div>

                <div className="divide-y divide-[#dedcd1] border-t border-[#dedcd1]">
                  <div className="flex items-center justify-between py-3.5 text-sm">
                    <div>
                      <div className="font-medium text-[#141413]">Paired phone</div>
                      <div className="text-xs text-[#5e5d59]">
                        {devices[0] ? `${devices[0].device_name} · Key ${devices[0].key_preview}` : "None paired"}
                      </div>
                    </div>
                    <span className="text-xs text-[#5e5d59]">
                      {devices[0] ? `Last seen ${formatRelative(devices[0].last_seen)}` : "—"}
                    </span>
                  </div>
                  <div className="flex items-center justify-between py-3.5 text-sm">
                    <div>
                      <div className="font-medium text-[#141413]">Cloudflare relay</div>
                      <div className="text-xs text-[#5e5d59]">{relayUrl || "Not configured (Local Wi-Fi only)"}</div>
                    </div>
                    <StatusPill
                      label={relayUrl ? "Connected" : "Local"}
                      icon={<CheckCircle2 className="h-3.5 w-3.5" />}
                      active
                    />
                  </div>
                  {activity.slice(0, 2).map((ev) => (
                    <div key={ev.id} className="flex items-center justify-between py-3.5 text-sm">
                      <div>
                        <div className="font-medium text-[#141413]">{ev.title}</div>
                        <div className="text-xs text-[#5e5d59]">{ev.detail}</div>
                      </div>
                      <span className="text-xs text-[#5e5d59]">{formatRelative(ev.timestamp)}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {tab === "devices" && (
              <div className="space-y-4">
                <div className="flex items-center justify-between">
                  <EditorialHeading lead="Devices." statement="Manage paired phones." />
                  <button type="button" onClick={handleOpenQr} className="niyo-btn-primary">
                    <QrCode className="h-4 w-4" />
                    Pair new phone
                  </button>
                </div>
                <div className="divide-y divide-[#dedcd1] border-t border-[#dedcd1]">
                  {devices.length === 0 ? (
                    <p className="py-6 text-sm text-[#5e5d59]">No paired phones.</p>
                  ) : (
                    devices.map((dev) => (
                      <div key={dev.device_id} className="flex items-center justify-between py-4 text-sm">
                        <div>
                          <div className="font-medium text-[#141413]">{dev.device_name}</div>
                          <div className="text-xs text-[#5e5d59]">
                            Last seen {formatRelative(dev.last_seen)} · Key {dev.key_preview}
                          </div>
                        </div>
                        <button
                          type="button"
                          onClick={() => handleRevoke(dev.device_id)}
                          className="niyo-btn-secondary"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                          Revoke
                        </button>
                      </div>
                    ))
                  )}
                </div>
              </div>
            )}

            {tab === "activity" && (
              <div className="space-y-4">
                <EditorialHeading lead="Activity." statement="Recent commands and photos." />
                <div className="divide-y divide-[#dedcd1] border-t border-[#dedcd1]">
                  {activity.length === 0 ? (
                    <p className="py-6 text-sm text-[#5e5d59]">No activity recorded yet.</p>
                  ) : (
                    activity.map((item) => (
                      <div key={item.id} className="flex items-center justify-between py-3.5 text-sm">
                        <div>
                          <div className="font-medium text-[#141413]">{item.title}</div>
                          <div className="text-xs text-[#5e5d59]">{item.detail}</div>
                        </div>
                        <span className="text-xs text-[#5e5d59]">{formatRelative(item.timestamp)}</span>
                      </div>
                    ))
                  )}
                </div>
              </div>
            )}

            {tab === "settings" && (
              <div className="space-y-4">
                <div className="flex items-center justify-between">
                  <EditorialHeading lead="Settings." statement="Relay and security preferences." />
                  <button type="button" onClick={onOpenWizard} className="niyo-btn-secondary">
                    Edit relay details
                  </button>
                </div>
                <div className="divide-y divide-[#dedcd1] border-t border-[#dedcd1]">
                  {[
                    {
                      label: "Camera capture enabled (shows Windows notice)",
                      checked: cameraEnabled,
                      onChange: toggleCamera,
                    },
                    {
                      label: "Start Leash silently in tray at Windows sign-in",
                      checked: startWithWindows,
                      onChange: toggleStartup,
                    },
                    {
                      label: "Pause remote access",
                      checked: paused,
                      onChange: () => togglePause(),
                    },
                  ].map((opt) => (
                    <label
                      key={opt.label}
                      className="flex items-center justify-between py-3.5 text-sm text-[#141413] cursor-pointer"
                    >
                      <span>{opt.label}</span>
                      <input
                        type="checkbox"
                        checked={opt.checked}
                        onChange={(e) => opt.onChange(e.target.checked)}
                        className="h-4 w-4 accent-[#141413]"
                      />
                    </label>
                  ))}
                </div>
              </div>
            )}
          </>
        )}
      </div>

      {showQrModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-[#141413]/40 p-4">
          <OatCard className="w-full max-w-sm text-center space-y-4 border border-[#c2c0b6]">
            <h3 className="text-base font-semibold text-[#141413]">Scan with Leash</h3>
            <div className="mx-auto inline-block rounded-xl bg-white p-4 border border-[#dedcd1]">
              <QRCodeSVG value={liveState?.qr_payload || MOCK_QR_PAYLOAD} size={200} />
            </div>
            <p className="niyo-mono-upper text-xs text-[#5e5d59]">ONE-TIME PAIRING CODE</p>
            <button type="button" onClick={() => setShowQrModal(false)} className="niyo-btn-primary w-full">
              Done
            </button>
          </OatCard>
        </div>
      )}
    </div>
  );
}
