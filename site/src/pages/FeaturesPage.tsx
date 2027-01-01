import {
  Activity,
  Camera,
  Cloud,
  Fingerprint,
  Laptop,
  Pause,
  Play,
  Power,
  ShieldCheck,
  Smartphone,
  Wifi,
} from "lucide-react";
import { useEffect, useState } from "react";
import type { MouseEvent } from "react";
import { isModifiedClick, PageRoute, RELEASE_VERSION } from "../components/Layout";

export function FeaturesPage({ navigate }: { navigate: (to: PageRoute) => void }) {
  const [pulseActive, setPulseActive] = useState(true);

  useEffect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    if (mq.matches) setPulseActive(false);
    const onChange = (e: MediaQueryListEvent) => {
      if (e.matches) setPulseActive(false);
    };
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  const handleLinkNav = (e: MouseEvent<HTMLAnchorElement>, to: PageRoute) => {
    if (isModifiedClick(e)) return;
    e.preventDefault();
    navigate(to);
  };

  const pillars = [
    {
      icon: <Power className="h-5 w-5 text-[#141413]" aria-hidden="true" focusable="false" />,
      title: "Power controls",
      summary: "Immediate Lock and Sleep, plus press-and-hold Restart, Shutdown, and cancellable Timers.",
      bullets: [
        "Strict allow-list in Rust — arbitrary shell commands are never accepted.",
        "Workstation lock executes in the signed-in desktop session over loopback IPC.",
        "Sending, Done, and Failed states with Retry and double-submit protection on Android.",
      ],
    },
    {
      icon: <Activity className="h-5 w-5 text-[#141413]" aria-hidden="true" focusable="false" />,
      title: "Performance monitoring",
      summary: "Real-time CPU, RAM, battery percentage, charging state, and CPU temperature.",
      bullets: [
        "2-second live updates streamed over WebSocket from sysinfo on Windows 11.",
        "Ink line charts across 1, 5, and 15 minute windows with zero mock fallback data.",
        "Cached readings appear immediately after unlock with their saved timestamp.",
      ],
    },
    {
      icon: <Camera className="h-5 w-5 text-[#141413]" aria-hidden="true" focusable="false" />,
      title: "Camera & Event 4625 alerts",
      summary: "On-demand webcam snapshots plus automatic capture after a wrong Windows password.",
      bullets: [
        "Camera captures attempt to display a visible Windows toast notification (subject to Windows Focus/notification settings and lock-screen restrictions).",
        "Encrypted at rest with AES-256-GCM; 30-second cooldown prevents duplicate Event 4625 bursts.",
        "Date-grouped gallery, pinch-zoom swipe viewer, multi-select delete, and offline Pending delete queue.",
      ],
    },
    {
      icon: (
        <Fingerprint className="h-5 w-5 text-[#141413]" aria-hidden="true" focusable="false" />
      ),
      title: "Android Keystore & Single-Phone Lock",
      summary: "One paired phone only, Argon2id PIN lock on Windows, and biometric verification on Android.",
      bullets: [
        "ECDSA P-256 signing key stays in Android Keystore (hardware-backed when supported by the device); replay nonces block reused requests.",
        "60-second QR codes invalidate old tokens immediately on rotation.",
        "Backend rejects extra pairings (409 ALREADY_PAIRED) and locks PIN after 5 wrong tries.",
      ],
    },
  ];

  return (
    <div className="space-y-14">
      <section className="hero-enter space-y-4">
        <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
          FEATURES &amp; ARCHITECTURE · {RELEASE_VERSION}
        </div>
        <h1
          id="page-heading"
          tabIndex={-1}
          className="max-w-3xl text-3xl sm:text-4xl tracking-tight leading-[1.15] outline-none"
        >
          <span className="font-sans font-bold">Built for control.</span>{" "}
          <span className="font-serif font-normal">
            Every command is signed by your phone and verified on your laptop.
          </span>
        </h1>
      </section>

      {/* Animated Architecture Diagram */}
      <section className="hero-enter-delay leash-card p-6 space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#dedcd1] pb-3">
          <div>
            <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
              CONNECTION TOPOLOGY
            </div>
            <h2 className="text-base font-semibold text-[#141413]">
              TLS-encrypted relay (WSS) or direct local Wi-Fi
            </h2>
          </div>
          <button
            type="button"
            onClick={() => setPulseActive((v) => !v)}
            className="inline-flex min-h-[32px] items-center gap-1.5 rounded-full border border-[#7a7970] bg-[#faf9f5] px-3 py-1.5 text-xs font-medium text-[#141413] hover:border-[#30302e] hover:bg-[#e8e6dc] transition cursor-pointer"
          >
            {pulseActive ? (
              <Pause className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
            ) : (
              <Play className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
            )}
            {pulseActive ? "Pause diagram" : "Resume diagram"}
          </button>
        </div>

        <div className="grid gap-4 md:grid-cols-[1fr_auto_1fr_auto_1fr] items-center">
          <div className="rounded-xl border border-[#dedcd1] bg-[#faf9f5] p-4 space-y-1.5">
            <div className="flex items-center gap-2 text-sm font-semibold text-[#141413]">
              <Smartphone className="h-4 w-4 shrink-0" aria-hidden="true" focusable="false" />
              Android App
            </div>
            <p className="text-xs text-[#5e5d59]">
              Keystore ECDSA P-256 (hardware-backed when supported) + fingerprint prompt before sensitive commands.
            </p>
          </div>

          <div className="flex md:flex-col items-center justify-center gap-1.5 text-xs text-[#5e5d59]">
            <span
              aria-hidden="true"
              className={`h-2 w-2 rounded-full bg-[#1f6e43] signal-dot ${
                pulseActive ? "" : "paused"
              }`}
            />
            <span className="leash-mono-upper">HTTPS / WSS</span>
          </div>

          <div className="rounded-xl border border-[#dedcd1] bg-[#e8e6dc] p-4 space-y-1.5">
            <div className="flex items-center gap-2 text-sm font-semibold text-[#141413]">
              <Cloud className="h-4 w-4 shrink-0" aria-hidden="true" focusable="false" />
              Cloudflare Worker
            </div>
            <p className="text-xs text-[#30302e]">
              Durable Object relay over outbound WSS with application-layer E2EE v1 (ephemeral P-256 ECDH + AES-256-GCM) and mandatory RELAY_TOKEN (&gt;=32 chars). RELAY_TOKEN alone cannot forge signed commands.
            </p>
          </div>

          <div className="flex md:flex-col items-center justify-center gap-1.5 text-xs text-[#5e5d59]">
            <span
              aria-hidden="true"
              className={`h-2 w-2 rounded-full bg-[#141413] signal-dot ${
                pulseActive ? "" : "paused"
              }`}
            />
            <span className="leash-mono-upper">OUTBOUND WSS</span>
          </div>

          <div className="rounded-xl border border-[#dedcd1] bg-[#faf9f5] p-4 space-y-1.5">
            <div className="flex items-center gap-2 text-sm font-semibold text-[#141413]">
              <Laptop className="h-4 w-4 shrink-0" aria-hidden="true" focusable="false" />
              Windows 11
            </div>
            <p className="text-xs text-[#5e5d59]">
              LeashService.exe verifies signatures + nonces; Leash.exe handles session UI &amp; camera.
            </p>
          </div>
        </div>

        <div className="flex items-start gap-2 rounded-xl border border-[#dedcd1] bg-[#faf9f5] px-4 py-2.5 text-xs text-[#5e5d59]">
          <Wifi
            className="h-4 w-4 mt-0.5 shrink-0 text-[#141413]"
            aria-hidden="true"
            focusable="false"
          />
          <span>
            <strong className="text-[#141413]">Local Wi-Fi fallback:</strong> discovers{" "}
            <code className="text-[#141413]">_laptopcontrol._tcp.local.</code> via mDNS and connects directly over pinned TLS port 8443 without internet.
          </span>
        </div>
      </section>

      <section className="scroll-reveal grid gap-6 md:grid-cols-2">
        {pillars.map((item) => (
          <div key={item.title} className="leash-card p-6 space-y-4">
            <div className="flex items-center gap-2.5">
              {item.icon}
              <h2 className="text-lg font-semibold text-[#141413]">{item.title}</h2>
            </div>
            <p className="text-sm text-[#30302e] font-medium">{item.summary}</p>
            <ul className="list-disc pl-5 space-y-2 border-t border-[#dedcd1] pt-3 text-sm text-[#5e5d59]">
              {item.bullets.map((b) => (
                <li key={b} className="leading-relaxed">
                  {b}
                </li>
              ))}
            </ul>
          </div>
        ))}
      </section>

      <div className="scroll-reveal leash-card p-6 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <ShieldCheck
            className="h-5 w-5 shrink-0 text-[#141413]"
            aria-hidden="true"
            focusable="false"
          />
          <span className="text-sm text-[#30302e]">
            Ready to install Leash {RELEASE_VERSION} on your laptop and phone?
          </span>
        </div>
        <a
          href="/guide"
          onClick={(e) => handleLinkNav(e, "/guide")}
          className="leash-btn-primary"
        >
          Open 5-step setup guide
        </a>
      </div>
    </div>
  );
}
