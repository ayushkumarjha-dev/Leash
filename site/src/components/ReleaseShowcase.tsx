import {
  BatteryCharging,
  Camera,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Cpu,
  Fingerprint,
  Lock,
  MemoryStick,
  Moon,
  Pause,
  Play,
  Power,
  RotateCw,
  ShieldCheck,
  Smartphone,
  Thermometer,
  Timer,
} from "lucide-react";
import { useEffect, useState } from "react";

type ShowcaseSlideId = "onboarding" | "relay" | "dashboard" | "camera";

interface ShowcaseSlide {
  id: ShowcaseSlideId;
  tab: string;
  title: string;
  caption: string;
  laptopBadge: string;
  phoneBadge: string;
}

const SLIDES: ShowcaseSlide[] = [
  {
    id: "onboarding",
    tab: "Terms & Device info",
    title: "Explicit consent on both devices before pairing.",
    caption:
      "Real v2.1.0 Windows Terms capture paired with the Android Device info preview showing your phone model and required checkbox.",
    laptopBadge: "Real Windows capture · Leash.exe v2.1.0",
    phoneBadge: "Android v2.1.0 UI preview",
  },
  {
    id: "relay",
    tab: "Relay, PIN & Pairing",
    title: "Live Cloudflare verification and 60-second rotating QR.",
    caption:
      "Real v2.1.0 Cloudflare Relay + 6-digit Argon2id PIN capture alongside the Android fingerprint-gated pairing step.",
    laptopBadge: "Real Windows capture · Leash.exe v2.1.0",
    phoneBadge: "Android v2.1.0 UI preview",
  },
  {
    id: "dashboard",
    tab: "Single-device Dashboard",
    title: "Calm live status with power controls and honest sensors.",
    caption:
      "One paired phone per laptop — no revoke or extra-device routes. On Android, Restart and Shutdown require press-and-hold.",
    laptopBadge: "Windows v2.1.0 UI preview",
    phoneBadge: "Android v2.1.0 UI preview",
  },
  {
    id: "camera",
    tab: "Installer & Camera",
    title: "Clean Start Menu app install & date-grouped camera alerts.",
    caption:
      "Real v2.1.0 installer capture showing complete uninstall protection, plus the new Android Camera gallery with Pending delete queue.",
    laptopBadge: "Real Windows capture · Leash-Setup.exe",
    phoneBadge: "Android v2.1.0 UI preview",
  },
];

export function ReleaseShowcase({ priorityHero = false }: { priorityHero?: boolean }) {
  const [activeIndex, setActiveIndex] = useState(0);
  const [isPlaying, setIsPlaying] = useState(true);
  const [qrCountdown, setQrCountdown] = useState(52);

  // Respect user's reduced-motion preference for auto-advance
  useEffect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    if (mq.matches) {
      setIsPlaying(false);
    }
    const onChange = (e: MediaQueryListEvent) => {
      if (e.matches) setIsPlaying(false);
    };
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  useEffect(() => {
    if (!isPlaying) return;
    const id = window.setInterval(() => {
      setActiveIndex((prev) => (prev + 1) % SLIDES.length);
    }, 6500);
    return () => window.clearInterval(id);
  }, [isPlaying]);

  useEffect(() => {
    if (!isPlaying) return;
    const id = window.setInterval(() => {
      setQrCountdown((prev) => (prev <= 1 ? 60 : prev - 1));
    }, 1000);
    return () => window.clearInterval(id);
  }, [isPlaying]);

  const slide = SLIDES[activeIndex];

  return (
    <div className="leash-card p-5 sm:p-7 space-y-5">
      {/* Controls bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#dedcd1] pb-4">
        <div role="tablist" aria-label="v2.1.0 screen showcase" className="flex flex-wrap gap-1.5">
          {SLIDES.map((s, idx) => {
            const selected = idx === activeIndex;
            return (
              <button
                key={s.id}
                role="tab"
                type="button"
                aria-selected={selected}
                onClick={() => setActiveIndex(idx)}
                className={`rounded-full px-3 py-1.5 text-xs font-medium transition cursor-pointer ${
                  selected
                    ? "bg-[#141413] text-[#faf9f5]"
                    : "bg-[#faf9f5] text-[#5e5d59] hover:bg-[#e8e6dc] hover:text-[#141413]"
                }`}
              >
                {s.tab}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => setActiveIndex((i) => (i - 1 + SLIDES.length) % SLIDES.length)}
            aria-label="Previous screen"
            className="inline-flex h-8 w-8 items-center justify-center rounded-full border border-[#dedcd1] bg-[#faf9f5] text-[#141413] hover:bg-[#e8e6dc] transition cursor-pointer"
          >
            <ChevronLeft className="h-4 w-4" />
          </button>
          <button
            type="button"
            onClick={() => setActiveIndex((i) => (i + 1) % SLIDES.length)}
            aria-label="Next screen"
            className="inline-flex h-8 w-8 items-center justify-center rounded-full border border-[#dedcd1] bg-[#faf9f5] text-[#141413] hover:bg-[#e8e6dc] transition cursor-pointer"
          >
            <ChevronRight className="h-4 w-4" />
          </button>
          <button
            type="button"
            onClick={() => setIsPlaying((p) => !p)}
            className="inline-flex h-8 items-center gap-1.5 rounded-full border border-[#dedcd1] bg-[#faf9f5] px-3 text-xs font-medium text-[#141413] hover:bg-[#e8e6dc] transition cursor-pointer"
          >
            {isPlaying ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
            {isPlaying ? "Pause" : "Play"}
          </button>
        </div>
      </div>

      {/* Caption */}
      <div className="space-y-1">
        <h3 className="text-base font-semibold text-[#141413]">{slide.title}</h3>
        <p className="text-xs text-[#5e5d59] leading-relaxed">{slide.caption}</p>
      </div>

      {/* Paired Laptop + Phone Frames */}
      <div
        key={slide.id}
        className="hero-enter grid gap-6 lg:grid-cols-[1.55fr_0.85fr] items-start"
      >
        {/* Laptop Frame */}
        <div className="space-y-2">
          <div className="overflow-hidden rounded-2xl border border-[#c2c0b6] bg-[#1e1e1c]">
            <div className="flex items-center justify-between border-b border-[#30302e] px-3.5 py-2 text-[11px] text-[#c2c0b6]">
              <span className="font-medium">Windows 11 · Leash</span>
              <span className="leash-mono-upper text-[10px]">{slide.id === "camera" ? "INSTALLER" : "DESKTOP APP"}</span>
            </div>
            <div className="bg-[#faf9f5]">
              {slide.id === "onboarding" && (
                <img
                  src="/releases/win-terms.png"
                  alt="Leash v2.1.0 Windows Terms & conditions screen"
                  width={1218}
                  height={872}
                  fetchPriority={priorityHero ? "high" : undefined}
                  className="block h-auto w-full object-cover"
                />
              )}
              {slide.id === "relay" && (
                <img
                  src="/releases/win-cloud-pin.png"
                  alt="Leash v2.1.0 Windows Cloudflare relay and 6-digit PIN setup screen"
                  width={1218}
                  height={872}
                  loading="lazy"
                  className="block h-auto w-full object-cover"
                />
              )}
              {slide.id === "dashboard" && (
                <LaptopDashboardPreview qrCountdown={qrCountdown} isPlaying={isPlaying} />
              )}
              {slide.id === "camera" && (
                <div className="flex items-center justify-center bg-[#f5f4ed] p-4 sm:p-6">
                  <img
                    src="/releases/win-installer.png"
                    alt="Leash-Setup.exe v2.1.0 installer screen"
                    width={668}
                    height={748}
                    loading="lazy"
                    className="block max-h-[380px] w-auto rounded-xl border border-[#dedcd1]"
                  />
                </div>
              )}
            </div>
          </div>
          <div className="flex items-center justify-between text-[11px] text-[#5e5d59]">
            <span>{slide.laptopBadge}</span>
            <span className="leash-mono-upper">V2.1.0</span>
          </div>
        </div>

        {/* Phone Frame */}
        <div className="space-y-2 max-w-[270px] w-full mx-auto lg:mx-0 lg:justify-self-end">
          <div className="rounded-[28px] border-[6px] border-[#141413] bg-[#faf9f5] p-3">
            <div className="mx-auto mb-2.5 h-1 w-12 rounded-full bg-[#dedcd1]" aria-hidden="true" />
            <div className="min-h-[360px] rounded-[18px] bg-[#faf9f5] flex flex-col justify-between">
              {slide.id === "onboarding" && <PhoneDeviceInfoPreview />}
              {slide.id === "relay" && <PhoneUnlockPreview qrCountdown={qrCountdown} />}
              {slide.id === "dashboard" && <PhoneDashboardPreview />}
              {slide.id === "camera" && <PhoneCameraPreview />}
            </div>
          </div>
          <div className="flex items-center justify-between text-[11px] text-[#5e5d59] px-1">
            <span>{slide.phoneBadge}</span>
            <span className="leash-mono-upper">ANDROID 8+</span>
          </div>
        </div>
      </div>
    </div>
  );
}

function LaptopDashboardPreview({
  qrCountdown,
  isPlaying,
}: {
  qrCountdown: number;
  isPlaying: boolean;
}) {
  const dashOffset = 100 - (qrCountdown / 60) * 100;
  return (
    <div className="p-5 sm:p-6 space-y-4 bg-[#faf9f5]">
      <div className="flex items-center justify-between border-b border-[#dedcd1] pb-3">
        <div className="flex items-center gap-2">
          <span className="inline-flex h-6 w-6 items-center justify-center rounded-md bg-[#141413] text-[11px] font-bold text-[#faf9f5]">
            L
          </span>
          <span className="text-xs font-semibold text-[#141413]">Leash</span>
        </div>
        <span className="inline-flex items-center gap-1.5 rounded-full bg-[#e8e6dc] px-2.5 py-0.5 text-[11px] text-[#1f6e43]">
          <span
            className={`inline-block h-1.5 w-1.5 rounded-full bg-[#1f6e43] signal-dot ${
              isPlaying ? "" : "paused"
            }`}
          />
          Service running
        </span>
      </div>

      <div className="grid gap-4 sm:grid-cols-[1.2fr_0.8fr]">
        <div className="rounded-2xl border border-[#dedcd1] bg-[#f5f4ed] p-4 space-y-3">
          <div className="flex items-center justify-between">
            <div>
              <p className="text-sm font-semibold text-[#141413]">Paired phone</p>
              <p className="text-[11px] text-[#5e5d59]">Android Device · Cloud relay</p>
            </div>
            <span className="inline-flex items-center gap-1 rounded-full bg-[#e8e6dc] px-2 py-0.5 text-[10px] font-medium text-[#1f6e43]">
              <CheckCircle2 className="h-3 w-3" />
              Online
            </span>
          </div>
          <div className="divide-y divide-[#dedcd1] border-t border-[#dedcd1] text-[11px]">
            <div className="flex justify-between py-1.5">
              <span className="text-[#5e5d59]">Last seen</span>
              <span className="font-medium text-[#141413]">Just now</span>
            </div>
            <div className="flex justify-between py-1.5">
              <span className="text-[#5e5d59]">Connection</span>
              <span className="font-medium text-[#141413]">Cloud relay</span>
            </div>
            <div className="flex justify-between py-1.5">
              <span className="text-[#5e5d59]">Policy</span>
              <span className="font-medium text-[#141413]">One phone only</span>
            </div>
          </div>
          <p className="rounded-lg bg-[#e8e6dc] px-2.5 py-2 text-[10px] text-[#5e5d59]">
            To change phones, uninstall and reinstall Leash on Windows.
          </p>
        </div>

        <div className="rounded-2xl border border-[#dedcd1] bg-[#f5f4ed] p-4 flex flex-col items-center justify-center text-center gap-2">
          <svg viewBox="0 0 40 40" className="h-12 w-12" aria-hidden="true">
            <circle cx="20" cy="20" r="16" fill="none" stroke="#e8e6dc" strokeWidth="3.5" />
            <circle
              cx="20"
              cy="20"
              r="16"
              fill="none"
              stroke={qrCountdown <= 10 ? "#b3261e" : "#141413"}
              strokeWidth="3.5"
              strokeDasharray="100"
              strokeDashoffset={dashOffset}
              strokeLinecap="round"
              transform="rotate(-90 20 20)"
              style={{ transition: "stroke-dashoffset 900ms linear" }}
            />
          </svg>
          <span className="leash-mono-upper text-[11px] font-medium text-[#141413]">
            EXPIRES IN 00:{String(qrCountdown).padStart(2, "0")}
          </span>
          <span className="text-[10px] text-[#5e5d59]">
            60s pairing code rotation
          </span>
        </div>
      </div>
    </div>
  );
}

function PhoneDeviceInfoPreview() {
  return (
    <div className="space-y-3 p-1">
      <div className="flex items-center gap-1.5">
        <span className="inline-flex h-5 w-5 items-center justify-center rounded-md bg-[#141413] text-[10px] font-bold text-[#faf9f5]">
          L
        </span>
        <span className="text-xs font-semibold text-[#141413]">Leash</span>
      </div>
      <p className="text-sm leading-tight">
        <strong className="font-sans font-bold">Before you pair.</strong>{" "}
        <span className="font-serif">Review access.</span>
      </p>
      <div className="rounded-xl border border-[#dedcd1] bg-[#f5f4ed] p-2.5 space-y-2 text-[10px]">
        <div className="flex items-center gap-2 border-b border-[#dedcd1] pb-2">
          <Smartphone className="h-4 w-4 text-[#141413]" />
          <div>
            <p className="font-semibold text-[#141413]">Your Android Phone</p>
            <p className="text-[#5e5d59]">Android 14 · Hardware Keystore</p>
          </div>
        </div>
        <div className="flex items-start gap-1.5 text-[#5e5d59]">
          <Power className="h-3.5 w-3.5 shrink-0 text-[#141413] mt-0.5" />
          <span>Power control: Lock, Sleep, Restart, Shutdown</span>
        </div>
        <div className="flex items-start gap-1.5 text-[#5e5d59]">
          <Camera className="h-3.5 w-3.5 shrink-0 text-[#141413] mt-0.5" />
          <span>Camera captures show a laptop notice</span>
        </div>
        <div className="flex items-start gap-1.5 text-[#5e5d59]">
          <ShieldCheck className="h-3.5 w-3.5 shrink-0 text-[#141413] mt-0.5" />
          <span>One phone per laptop enforced by backend</span>
        </div>
      </div>
      <div className="flex items-center gap-2 rounded-lg bg-[#f5f4ed] p-2 text-[10px] text-[#141413]">
        <span className="inline-flex h-3.5 w-3.5 items-center justify-center rounded bg-[#141413] text-[9px] text-[#faf9f5]">
          ✓
        </span>
        <span>I have read this and want to use this phone</span>
      </div>
      <div className="rounded-lg bg-[#141413] py-2 text-center text-[11px] font-medium text-[#faf9f5]">
        Continue to scanner
      </div>
    </div>
  );
}

function PhoneUnlockPreview({ qrCountdown }: { qrCountdown: number }) {
  return (
    <div className="flex h-full flex-col justify-between p-1 gap-4">
      <div className="flex items-center justify-between text-[10px] text-[#5e5d59]">
        <span className="font-semibold text-[#141413]">Leash</span>
        <span className="leash-mono-upper">00:{String(qrCountdown).padStart(2, "0")}</span>
      </div>

      <div className="rounded-2xl border border-[#dedcd1] bg-[#f5f4ed] p-4 flex flex-col items-center text-center gap-2.5 my-auto">
        <div className="inline-flex h-12 w-12 items-center justify-center rounded-full bg-[#e8e6dc]">
          <Fingerprint className="h-6 w-6 text-[#141413]" />
        </div>
        <p className="text-xs font-semibold text-[#141413]">Unlock Leash</p>
        <p className="text-[10px] text-[#5e5d59] leading-relaxed">
          No laptop name or telemetry is shown until fingerprint or screen-lock succeeds.
        </p>
        <div className="mt-1 w-full rounded-lg bg-[#141413] py-2 text-[11px] font-medium text-[#faf9f5]">
          Verify fingerprint
        </div>
      </div>

      <div className="rounded-lg bg-[#e8e6dc] px-2.5 py-1.5 text-[9.5px] text-[#5e5d59] text-center">
        Scanner includes live torch toggle &amp; 409 / expired states
      </div>
    </div>
  );
}

function PhoneDashboardPreview() {
  return (
    <div className="space-y-2.5 p-1">
      <div>
        <p className="text-xs font-bold text-[#141413]">
          My Laptop. <span className="font-serif font-normal">Online.</span>
        </p>
        <div className="mt-1 flex gap-1.5">
          <span className="inline-flex items-center gap-1 rounded-full bg-[#e8e6dc] px-2 py-0.5 text-[9px] text-[#1f6e43]">
            ● Online
          </span>
          <span className="inline-flex items-center gap-1 rounded-full bg-[#e8e6dc] px-2 py-0.5 text-[9px] text-[#30302e]">
            Cloud relay
          </span>
        </div>
      </div>

      <div className="grid grid-cols-2 gap-1.5 text-[10px]">
        {[
          { label: "CPU", val: "—", icon: <Cpu className="h-3 w-3" /> },
          { label: "RAM", val: "—", icon: <MemoryStick className="h-3 w-3" /> },
          { label: "Battery", val: "—", icon: <BatteryCharging className="h-3 w-3" /> },
          { label: "Temp", val: "Unavail.", icon: <Thermometer className="h-3 w-3" /> },
        ].map((m) => (
          <div key={m.label} className="rounded-xl border border-[#dedcd1] bg-[#f5f4ed] p-2">
            <div className="flex items-center justify-between text-[#5e5d59]">
              <span>{m.label}</span>
              {m.icon}
            </div>
            <p className="mt-1 text-xs font-bold text-[#141413]">{m.val}</p>
          </div>
        ))}
      </div>

      <p className="text-[10px] font-semibold text-[#141413]">Power controls</p>
      <div className="grid grid-cols-2 gap-1.5 text-[10px]">
        <div className="rounded-xl border border-[#dedcd1] bg-[#f5f4ed] p-2 flex items-center gap-1.5">
          <Lock className="h-3.5 w-3.5 text-[#141413]" />
          <span>Lock</span>
        </div>
        <div className="rounded-xl border border-[#dedcd1] bg-[#f5f4ed] p-2 flex items-center gap-1.5">
          <Moon className="h-3.5 w-3.5 text-[#141413]" />
          <span>Sleep</span>
        </div>
        <div className="rounded-xl border border-[#dedcd1] bg-[#f5f4ed] p-2 flex items-center gap-1.5 text-[#b3261e]">
          <RotateCw className="h-3.5 w-3.5" />
          <span>Restart</span>
        </div>
        <div className="rounded-xl border border-[#dedcd1] bg-[#f5f4ed] p-2 flex items-center gap-1.5 text-[#b3261e]">
          <Power className="h-3.5 w-3.5" />
          <span>Shutdown</span>
        </div>
      </div>

      <div className="flex items-center justify-center gap-1.5 rounded-lg bg-[#141413] py-1.5 text-[10px] font-medium text-[#faf9f5]">
        <Timer className="h-3 w-3" />
        Timer
      </div>

      <div className="grid grid-cols-4 border-t border-[#dedcd1] pt-1.5 text-center text-[8.5px] text-[#5e5d59]">
        <span className="rounded-full bg-[#e8e6dc] py-0.5 font-medium text-[#141413]">Dashboard</span>
        <span className="py-0.5">Perf</span>
        <span className="py-0.5">Camera</span>
        <span className="py-0.5">Settings</span>
      </div>
    </div>
  );
}

function PhoneCameraPreview() {
  return (
    <div className="space-y-2.5 p-1">
      <p className="text-xs font-bold text-[#141413]">
        Camera. <span className="font-serif font-normal">Snapshots.</span>
      </p>
      <div className="flex items-center justify-center gap-1.5 rounded-lg bg-[#141413] py-2 text-[10px] font-medium text-[#faf9f5]">
        <Camera className="h-3.5 w-3.5" />
        Take photo
      </div>
      <div className="flex gap-1 text-[9px]">
        <span className="rounded-full bg-[#e8e6dc] px-2 py-0.5 font-medium text-[#141413]">All</span>
        <span className="rounded-full border border-[#dedcd1] px-2 py-0.5 text-[#5e5d59]">Manual</span>
        <span className="rounded-full border border-[#dedcd1] px-2 py-0.5 text-[#5e5d59]">Wrong pass</span>
      </div>
      <div className="rounded-xl border border-[#dedcd1] bg-[#f5f4ed] overflow-hidden">
        <div className="h-20 bg-[#e8e6dc] flex items-center justify-center relative">
          <Camera className="h-5 w-5 text-[#5e5d59]" />
          <span className="absolute top-1.5 left-1.5 rounded-full bg-[#141413] px-2 py-0.5 text-[8px] text-[#faf9f5]">
            Latest · Manual
          </span>
        </div>
        <div className="px-2 py-1.5 text-[9px] text-[#5e5d59]">Today · Swipe &amp; pinch-zoom</div>
      </div>
      <div className="grid grid-cols-2 gap-1.5">
        <div className="rounded-lg border border-[#dedcd1] bg-[#f5f4ed] p-1.5">
          <div className="h-10 rounded bg-[#e8e6dc] relative">
            <span className="absolute bottom-1 left-1 rounded bg-[#141413] px-1 py-0.5 text-[7px] text-[#ffc15c]">
              Pending delete
            </span>
          </div>
          <p className="mt-1 text-[8px] text-[#5e5d59]">Offline queued</p>
        </div>
        <div className="rounded-lg border border-[#dedcd1] bg-[#f5f4ed] p-1.5">
          <div className="h-10 rounded bg-[#e8e6dc]" />
          <p className="mt-1 text-[8px] text-[#5e5d59]">Wrong password</p>
        </div>
      </div>
    </div>
  );
}
