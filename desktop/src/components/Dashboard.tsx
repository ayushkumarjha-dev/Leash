import React, { useState } from "react";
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
  MOCK_ACTIVITY,
  MOCK_DEVICE_NAME,
  MOCK_PAIRED_DEVICES,
  MOCK_QR_PAYLOAD,
  PairedDevice,
} from "../mock/mockData";

type Tab = "overview" | "devices" | "activity" | "settings";

export function Dashboard({
  connectionMode,
  onOpenWizard,
}: {
  connectionMode: "cloud" | "local";
  onOpenWizard: () => void;
}) {
  const [tab, setTab] = useState<Tab>("overview");
  const [dataState, setDataState] = useState<ScreenDataState>("online");
  const [devices, setDevices] = useState<PairedDevice[]>(MOCK_PAIRED_DEVICES);
  const [showQrModal, setShowQrModal] = useState(false);

  const [cameraEnabled, setCameraEnabled] = useState(true);
  const [startWithWindows, setStartWithWindows] = useState(true);
  const [paused, setPaused] = useState(false);

  const navItems: { id: Tab; label: string; icon: React.ReactNode }[] = [
    { id: "overview", label: "Overview", icon: <LayoutDashboard className="h-4 w-4" /> },
    { id: "devices", label: "Devices", icon: <Smartphone className="h-4 w-4" /> },
    { id: "activity", label: "Activity", icon: <Activity className="h-4 w-4" /> },
    { id: "settings", label: "Settings", icon: <Settings className="h-4 w-4" /> },
  ];

  return (
    <div className="grid min-h-[540px] gap-6 md:grid-cols-[180px_1fr]">
      {/* 180px Sidebar */}
      <aside className="flex flex-col justify-between border-r border-[#dedcd1] pr-4">
        <div className="space-y-4">
          <div className="px-2">
            <div className="text-sm font-bold text-[#141413]">Leash</div>
            <div className="text-xs text-[#5e5d59]">{MOCK_DEVICE_NAME}</div>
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

        <div className="space-y-2 border-t border-[#dedcd1] pt-3">
          <div className="leash-mono-upper text-[10px] text-[#5e5d59] px-1">STATE</div>
          <div className="flex flex-wrap gap-1">
            {(["online", "loading", "empty", "error", "offline"] as ScreenDataState[]).map((s) => (
              <button
                key={s}
                type="button"
                onClick={() => setDataState(s)}
                className={`rounded-full px-2.5 py-0.5 text-[11px] capitalize cursor-pointer ${
                  dataState === s ? "bg-[#e8e6dc] text-[#141413] font-medium" : "text-[#5e5d59]"
                }`}
              >
                {s}
              </button>
            ))}
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <div className="flex flex-col gap-6">
        {dataState !== "online" ? (
          <StatePanel
            mode={dataState}
            title={
              dataState === "loading"
                ? "Connecting to relay…"
                : dataState === "empty"
                ? "No paired phone"
                : dataState === "error"
                ? "Relay authentication failed"
                : "Laptop is offline"
            }
            message={
              dataState === "loading"
                ? "Reading live telemetry and device status."
                : dataState === "empty"
                ? "Open Devices to pair your Android phone."
                : dataState === "error"
                ? "Relay token was rejected. Update it in Settings."
                : "No internet connection. Local Wi-Fi connections remain available."
            }
            onRetry={() => setDataState("online")}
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
                        label={connectionMode === "cloud" ? "Cloud relay" : "Local Wi-Fi"}
                        icon={<Cloud className="h-3.5 w-3.5" />}
                      />
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => setPaused((p) => !p)}
                      className="leash-btn-secondary"
                    >
                      {paused ? <PlayCircle className="h-4 w-4" /> : <PauseCircle className="h-4 w-4" />}
                      {paused ? "Resume remote access" : "Pause remote access"}
                    </button>
                    <button
                      type="button"
                      onClick={() => setShowQrModal(true)}
                      className="leash-btn-primary"
                    >
                      <QrCode className="h-4 w-4" />
                      Pair phone
                    </button>
                  </div>
                </div>

                {/* Four performance cards */}
                <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                  {[
                    { label: "CPU", value: "16%", sub: "12 cores", icon: <Cpu className="h-4 w-4 text-[#30302e]" /> },
                    { label: "RAM", value: "62%", sub: "9.9 / 16 GB", icon: <MemoryStick className="h-4 w-4 text-[#30302e]" /> },
                    { label: "Battery", value: "88%", sub: "Charging", icon: <BatteryCharging className="h-4 w-4 text-[#30302e]" /> },
                    { label: "Temperature", value: "54°C", sub: "Nominal", icon: <Thermometer className="h-4 w-4 text-[#30302e]" /> },
                  ].map((stat) => (
                    <OatCard key={stat.label} className="p-4">
                      <div className="flex items-center justify-between text-xs text-[#5e5d59]">
                        <span>{stat.label}</span>
                        {stat.icon}
                      </div>
                      <div className="mt-2 text-2xl font-semibold text-[#141413] tabular-nums">{stat.value}</div>
                      <div className="mt-0.5 text-xs text-[#5e5d59]">{stat.sub}</div>
                    </OatCard>
                  ))}
                </div>

                {/* Hairline rows for paired phone, relay and recent events */}
                <div className="divide-y divide-[#dedcd1] border-t border-[#dedcd1]">
                  <div className="flex items-center justify-between py-3.5 text-sm">
                    <div>
                      <div className="font-medium text-[#141413]">Paired phone</div>
                      <div className="text-xs text-[#5e5d59]">
                        {devices[0] ? `${devices[0].name} · ${devices[0].model}` : "None paired"}
                      </div>
                    </div>
                    <span className="text-xs text-[#5e5d59]">
                      {devices[0] ? `Last seen ${devices[0].lastSeen}` : "—"}
                    </span>
                  </div>
                  <div className="flex items-center justify-between py-3.5 text-sm">
                    <div>
                      <div className="font-medium text-[#141413]">Cloudflare relay</div>
                      <div className="text-xs text-[#5e5d59]">https://leash-relay.example.workers.dev</div>
                    </div>
                    <StatusPill label="Connected" icon={<CheckCircle2 className="h-3.5 w-3.5" />} active />
                  </div>
                  {MOCK_ACTIVITY.slice(0, 2).map((ev) => (
                    <div key={ev.id} className="flex items-center justify-between py-3.5 text-sm">
                      <div>
                        <div className="font-medium text-[#141413]">{ev.title}</div>
                        <div className="text-xs text-[#5e5d59]">{ev.detail}</div>
                      </div>
                      <span className="text-xs text-[#5e5d59]">{ev.time}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {tab === "devices" && (
              <div className="space-y-4">
                <div className="flex items-center justify-between">
                  <EditorialHeading lead="Devices." statement="Manage paired phones." />
                  <button type="button" onClick={() => setShowQrModal(true)} className="leash-btn-primary">
                    <QrCode className="h-4 w-4" />
                    Pair new phone
                  </button>
                </div>
                <div className="divide-y divide-[#dedcd1] border-t border-[#dedcd1]">
                  {devices.length === 0 ? (
                    <p className="py-6 text-sm text-[#5e5d59]">No paired phones.</p>
                  ) : (
                    devices.map((dev) => (
                      <div key={dev.id} className="flex items-center justify-between py-4 text-sm">
                        <div>
                          <div className="font-medium text-[#141413]">{dev.name}</div>
                          <div className="text-xs text-[#5e5d59]">
                            {dev.model} · Key {dev.keyFingerprint}
                          </div>
                        </div>
                        <button
                          type="button"
                          onClick={() => setDevices((prev) => prev.filter((d) => d.id !== dev.id))}
                          className="leash-btn-secondary"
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
                  {MOCK_ACTIVITY.map((item) => (
                    <div key={item.id} className="flex items-center justify-between py-3.5 text-sm">
                      <div>
                        <div className="font-medium text-[#141413]">{item.title}</div>
                        <div className="text-xs text-[#5e5d59]">{item.detail}</div>
                      </div>
                      <span className="text-xs text-[#5e5d59]">{item.time}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {tab === "settings" && (
              <div className="space-y-4">
                <div className="flex items-center justify-between">
                  <EditorialHeading lead="Settings." statement="Relay and security preferences." />
                  <button type="button" onClick={onOpenWizard} className="leash-btn-secondary">
                    Re-run setup wizard
                  </button>
                </div>
                <div className="divide-y divide-[#dedcd1] border-t border-[#dedcd1]">
                  {[
                    { label: "Camera capture enabled (shows Windows notice)", checked: cameraEnabled, onChange: setCameraEnabled },
                    { label: "Start Leash automatically with Windows", checked: startWithWindows, onChange: setStartWithWindows },
                    { label: "Pause remote access", checked: paused, onChange: setPaused },
                  ].map((opt) => (
                    <label key={opt.label} className="flex items-center justify-between py-3.5 text-sm text-[#141413] cursor-pointer">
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
              <QRCodeSVG value={MOCK_QR_PAYLOAD} size={200} />
            </div>
            <p className="leash-mono-upper text-xs text-[#5e5d59]">EXPIRES IN 01:59</p>
            <button type="button" onClick={() => setShowQrModal(false)} className="leash-btn-primary w-full">
              Done
            </button>
          </OatCard>
        </div>
      )}
    </div>
  );
}
