import {
  ArrowRight,
  CheckCircle2,
  Download,
  Fingerprint,
  KeyRound,
  LayoutGrid,
  ShieldCheck,
  Smartphone,
} from "lucide-react";
import {
  ANDROID_DOWNLOAD_URL,
  PageRoute,
  RELEASE_VERSION,
  WINDOWS_DOWNLOAD_URL,
} from "../components/Layout";
import { ReleaseShowcase } from "../components/ReleaseShowcase";

export function HomePage({ navigate }: { navigate: (to: PageRoute) => void }) {
  const highlights = [
    {
      icon: <LayoutGrid className="h-4 w-4 text-[#141413]" />,
      title: "Proper Windows App",
      body: "Installs to C:\\Program Files\\Leash with embedded icon, Start Menu entry, Desktop shortcut, and App Paths — search “Leash”, not an .exe.",
    },
    {
      icon: <KeyRound className="h-4 w-4 text-[#141413]" />,
      title: "60s QR & Argon2id PIN",
      body: "One-time QR codes rotate every 60 seconds, invalidating old ones immediately. Desktop launches lock behind an Argon2id PIN with 5-try delays.",
    },
    {
      icon: <ShieldCheck className="h-4 w-4 text-[#141413]" />,
      title: "One Phone Only",
      body: "Backend enforces a single paired phone per laptop (409 ALREADY_PAIRED). To switch phones or reset a forgotten PIN, uninstall and reinstall.",
    },
    {
      icon: <Fingerprint className="h-4 w-4 text-[#141413]" />,
      title: "Upgraded Android Flows",
      body: "Device info consent, full-screen QR scanner with torch, fingerprint unlock before data shows, date-grouped camera gallery, and offline Pending delete.",
    },
  ];

  const realScreenshots = [
    {
      src: "/releases/win-terms.png",
      label: "STEP 1 · TERMS",
      title: "Draft Terms & conditions",
      note: "Scrollable owner-only use, power, camera, and deletion notice before Continue unlocks.",
      width: 1218,
      height: 872,
    },
    {
      src: "/releases/win-cloud-pin.png",
      label: "STEP 2 · RELAY & PIN",
      title: "Cloudflare check & 6-digit PIN",
      note: "Verifies your Worker URL and RELAY_TOKEN live before saving your Argon2id PIN.",
      width: 1218,
      height: 872,
    },
    {
      src: "/releases/win-installer.png",
      label: "INSTALLER · V2.1.0",
      title: "Clean install & full uninstall",
      note: "Uninstall removes the service, Start Menu entry, PIN, relay token, certificates, and photos.",
      width: 668,
      height: 748,
    },
  ];

  return (
    <div className="space-y-20">
      {/* Hero */}
      <section className="hero-enter space-y-6">
        <div className="inline-flex items-center gap-2 rounded-full bg-[#e8e6dc] px-3.5 py-1 text-xs font-medium text-[#141413]">
          <CheckCircle2 className="h-3.5 w-3.5 text-[#1f6e43]" />
          <span>{RELEASE_VERSION} Released · Proper Windows App &amp; Redesigned Flows</span>
        </div>

        <h1
          id="page-heading"
          tabIndex={-1}
          className="max-w-4xl text-3xl sm:text-5xl tracking-tight leading-[1.12] text-[#141413] outline-none"
        >
          <span className="font-sans font-bold">Your laptop, in your hand.</span>{" "}
          <span className="font-serif font-normal">
            Control your Windows 11 laptop from your Android phone, nearby or far away.
          </span>
        </h1>

        <p className="max-w-2xl text-sm sm:text-base text-[#5e5d59] leading-relaxed">
          Lock, sleep, restart, shut down, monitor live CPU &amp; RAM, and capture webcam alerts — backed by Android Keystore ECDSA P-256 signing, Argon2id PIN protection, and Cloudflare Worker relay or local Wi-Fi.
        </p>

        <div className="flex flex-wrap items-center gap-3 pt-1">
          <a href={WINDOWS_DOWNLOAD_URL} className="leash-btn-primary w-full sm:w-auto">
            <Download className="h-4 w-4" />
            Download for Windows (24.48 MB)
          </a>
          <a href={ANDROID_DOWNLOAD_URL} className="leash-btn-secondary w-full sm:w-auto">
            <Smartphone className="h-4 w-4" />
            Download for Android (41.72 MB)
          </a>
          <button
            type="button"
            onClick={() => navigate("/download")}
            className="inline-flex items-center gap-1.5 px-2 text-xs font-medium text-[#5e5d59] hover:text-[#141413] transition cursor-pointer"
          >
            Checksums &amp; release notes
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>
      </section>

      {/* Interactive animated Laptop + Phone showcase */}
      <section className="hero-enter-delay space-y-4">
        <div className="flex flex-wrap items-end justify-between gap-2">
          <div>
            <div className="leash-mono-upper text-[11px] font-medium text-[#5e5d59]">
              INTERACTIVE {RELEASE_VERSION} PREVIEW
            </div>
            <h2 className="text-2xl tracking-tight">
              <span className="font-sans font-bold">Laptop &amp; phone, together.</span>{" "}
              <span className="font-serif font-normal">Walk through every new screen.</span>
            </h2>
          </div>
          <p className="text-[11px] text-[#5e5d59]">
            Windows frames show real v2.1.0 captures; Android frames show faithful UI previews.
          </p>
        </div>
        <ReleaseShowcase priorityHero />
      </section>

      {/* What's new in v2.1.0 */}
      <section className="scroll-reveal space-y-6">
        <div className="space-y-1">
          <div className="leash-mono-upper text-[11px] font-medium text-[#5e5d59]">
            WHAT&apos;S NEW IN {RELEASE_VERSION}
          </div>
          <h2 className="text-2xl tracking-tight">
            <span className="font-sans font-bold">Refined end to end.</span>{" "}
            <span className="font-serif font-normal">Built around one-phone security and calm motion.</span>
          </h2>
        </div>

        <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-4">
          {highlights.map((item) => (
            <div key={item.title} className="leash-card p-5 space-y-2.5">
              <div className="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-[#e8e6dc]">
                {item.icon}
              </div>
              <h3 className="text-sm font-semibold text-[#141413]">{item.title}</h3>
              <p className="text-xs text-[#5e5d59] leading-relaxed">{item.body}</p>
            </div>
          ))}
        </div>
      </section>

      {/* Real Windows screenshots gallery */}
      <section className="scroll-reveal space-y-6">
        <div className="flex flex-wrap items-end justify-between gap-2">
          <div>
            <div className="leash-mono-upper text-[11px] font-medium text-[#5e5d59]">
              REAL WINDOWS CAPTURES · {RELEASE_VERSION}
            </div>
            <h2 className="text-2xl tracking-tight">
              <span className="font-sans font-bold">Screenshots from Windows 11.</span>{" "}
              <span className="font-serif font-normal">Native Rust UI, zero WebView.</span>
            </h2>
          </div>
          <button
            type="button"
            onClick={() => navigate("/guide")}
            className="inline-flex items-center gap-1.5 text-xs font-medium text-[#141413] hover:underline cursor-pointer"
          >
            Open step-by-step guide
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>

        <div className="grid gap-5 md:grid-cols-3">
          {realScreenshots.map((shot) => (
            <figure key={shot.src} className="leash-card overflow-hidden flex flex-col">
              <div className="bg-[#e8e6dc] border-b border-[#dedcd1] flex items-center justify-center aspect-[4/3] overflow-hidden">
                <img
                  src={shot.src}
                  alt={shot.title}
                  width={shot.width}
                  height={shot.height}
                  loading="lazy"
                  className="h-full w-full object-cover object-top"
                />
              </div>
              <figcaption className="p-4 space-y-1">
                <div className="leash-mono-upper text-[10px] font-medium text-[#5e5d59]">
                  {shot.label}
                </div>
                <div className="text-sm font-semibold text-[#141413]">{shot.title}</div>
                <p className="text-xs text-[#5e5d59] leading-relaxed">{shot.note}</p>
              </figcaption>
            </figure>
          ))}
        </div>
      </section>

      {/* Explore pages */}
      <section className="scroll-reveal space-y-6">
        <h2 className="text-2xl tracking-tight">
          <span className="font-sans font-bold">Explore Leash.</span>{" "}
          <span className="font-serif font-normal">Dedicated pages for every part of the system.</span>
        </h2>

        <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-4">
          {[
            {
              to: "/features" as PageRoute,
              eyebrow: "ARCHITECTURE",
              title: "Features & Security",
              body: "Animated connection flow, power allow-list, live metrics, and AES-256-GCM camera alerts.",
            },
            {
              to: "/guide" as PageRoute,
              eyebrow: "WALKTHROUGH",
              title: "5-Step Setup Guide",
              body: "Follow from downloading Leash-Setup.exe to scanning the 60s QR code on Android.",
            },
            {
              to: "/download" as PageRoute,
              eyebrow: "RELEASES",
              title: "Downloads & SHA-256",
              body: "Direct v2.1.0 downloads with one-click SHA-256 copy and changelog details.",
            },
            {
              to: "/faq" as PageRoute,
              eyebrow: "ANSWERS",
              title: "Security & FAQ",
              body: "Expandable answers on single-phone limits, forgotten PINs, offline mode, and storage.",
            },
          ].map((card) => (
            <button
              key={card.to}
              type="button"
              onClick={() => navigate(card.to)}
              className="leash-card p-5 text-left space-y-2.5 hover:bg-[#e8e6dc] transition cursor-pointer flex flex-col justify-between"
            >
              <div className="space-y-2">
                <div className="leash-mono-upper text-[10px] font-medium text-[#5e5d59]">
                  {card.eyebrow}
                </div>
                <h3 className="text-sm font-semibold text-[#141413]">{card.title}</h3>
                <p className="text-xs text-[#5e5d59] leading-relaxed">{card.body}</p>
              </div>
              <div className="inline-flex items-center gap-1.5 pt-2 text-xs font-medium text-[#141413]">
                Open page
                <ArrowRight className="h-3.5 w-3.5" />
              </div>
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}
