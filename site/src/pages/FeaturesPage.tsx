import {
  Activity,
  Camera,
  Cloud,
  Fingerprint,
  Lock,
  Power,
  ShieldCheck,
  Wifi,
} from "lucide-react";
import { PageRoute } from "../components/Layout";

export function FeaturesPage({ navigate }: { navigate: (to: PageRoute) => void }) {
  const pillars = [
    {
      icon: <Power className="h-5 w-5 text-[#141413]" />,
      title: "Power controls",
      summary: "Immediate Lock and Sleep, plus press-and-hold Restart, Shutdown, and cancellable Timers.",
      bullets: [
        "Strict allow-list in Rust — no arbitrary shell commands are ever accepted.",
        "Workstation lock executes in the signed-in desktop session over loopback IPC.",
        "Timed Restart or Shutdown shows a live countdown on your phone and can be cancelled anytime.",
      ],
    },
    {
      icon: <Activity className="h-5 w-5 text-[#141413]" />,
      title: "Performance monitoring",
      summary: "Real-time CPU, RAM, battery percentage, charging state, and CPU temperature.",
      bullets: [
        "2-second live updates streamed over WebSocket from sysinfo on Windows 11.",
        "Smooth line charts across 1, 5, and 15 minute windows.",
        "Missing temperature sensors are reported honestly as unavailable rather than a fake zero.",
      ],
    },
    {
      icon: <Camera className="h-5 w-5 text-[#141413]" />,
      title: "Camera & Event 4625 alerts",
      summary: "On-demand webcam snapshots plus automatic capture after a wrong Windows password.",
      bullets: [
        "Every capture displays a visible Windows toast notification.",
        "Photos are encrypted at rest on your laptop with AES-256-GCM (photo.key).",
        "30-second cooldown prevents duplicate Event ID 4625 captures.",
      ],
    },
    {
      icon: <Fingerprint className="h-5 w-5 text-[#141413]" />,
      title: "Hardware Keystore & Fingerprint",
      summary: "Every remote command is gated by Android biometric verification and signed.",
      bullets: [
        "ECDSA P-256 private key lives inside Android Keystore hardware.",
        "Every request carries a timestamp and unique nonce to block replay attacks.",
        "Fingerprint unlock required on app launch and before sensitive actions.",
      ],
    },
  ];

  return (
    <div className="space-y-14">
      <section className="space-y-4">
        <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">FEATURES &amp; ARCHITECTURE</div>
        <h1 className="max-w-3xl text-3xl sm:text-4xl tracking-tight leading-[1.15]">
          <span className="font-sans font-bold">Built for control.</span>{" "}
          <span className="font-serif font-normal">
            Every command is signed by your phone and verified on your laptop.
          </span>
        </h1>
      </section>

      <section className="grid gap-6 md:grid-cols-2">
        {pillars.map((item) => (
          <div key={item.title} className="leash-card p-6 space-y-4">
            <div className="flex items-center gap-2.5">
              {item.icon}
              <h2 className="text-lg font-semibold text-[#141413]">{item.title}</h2>
            </div>
            <p className="text-sm text-[#30302e] font-medium">{item.summary}</p>
            <ul className="space-y-2 border-t border-[#dedcd1] pt-3 text-sm text-[#5e5d59]">
              {item.bullets.map((b) => (
                <li key={b} className="leading-relaxed">• {b}</li>
              ))}
            </ul>
          </div>
        ))}
      </section>

      {/* Connection Modes */}
      <section className="space-y-6">
        <h2 className="text-2xl tracking-tight">
          <span className="font-sans font-bold">Two connection paths.</span>{" "}
          <span className="font-serif font-normal">Automatic switching with zero port forwarding.</span>
        </h2>

        <div className="grid gap-6 md:grid-cols-2">
          <div className="border-t border-[#dedcd1] pt-4 space-y-2">
            <div className="flex items-center gap-2 font-semibold text-sm">
              <Wifi className="h-4 w-4" />
              Local Wi-Fi or Hotspot
            </div>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Discovers your laptop via mDNS (<code className="text-[#141413]">_laptopcontrol._tcp.local.</code>) and connects directly over HTTPS port 8443 using SHA-256 certificate pinning — works without internet.
            </p>
          </div>
          <div className="border-t border-[#dedcd1] pt-4 space-y-2">
            <div className="flex items-center gap-2 font-semibold text-sm">
              <Cloud className="h-4 w-4" />
              Cloudflare Worker Relay
            </div>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Your laptop opens an outbound WebSocket to a Cloudflare Worker + Durable Object. When you are on mobile data or away from home, your phone connects through the relay seamlessly.
            </p>
          </div>
        </div>

        <div className="leash-card p-6 flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <ShieldCheck className="h-5 w-5 text-[#141413]" />
            <span className="text-sm text-[#30302e]">
              Ready to set up Leash on your laptop and phone?
            </span>
          </div>
          <button
            type="button"
            onClick={() => navigate("/guide")}
            className="leash-btn-primary cursor-pointer"
          >
            Open 5-step setup guide
          </button>
        </div>
      </section>
    </div>
  );
}
