import {
  ArrowRight,
  CheckCircle2,
  Download,
  Expand,
  Fingerprint,
  KeyRound,
  LayoutGrid,
  ShieldCheck,
  Smartphone,
} from "lucide-react";
import { useState } from "react";
import type { MouseEvent } from "react";
import { ImageLightbox, LightboxImage } from "../components/ImageLightbox";
import {
  ANDROID_DOWNLOAD_URL,
  ANDROID_SIZE,
  isModifiedClick,
  PageRoute,
  RELEASE_SCREENSHOTS,
  RELEASE_VERSION,
  WINDOWS_DOWNLOAD_URL,
  WINDOWS_SIZE,
} from "../components/Layout";
import { ReleaseShowcase } from "../components/ReleaseShowcase";

export function HomePage({ navigate }: { navigate: (to: PageRoute) => void }) {
  const [lightboxImage, setLightboxImage] = useState<LightboxImage | null>(null);

  const handleLinkNav = (e: MouseEvent<HTMLAnchorElement>, to: PageRoute) => {
    if (isModifiedClick(e)) return;
    e.preventDefault();
    navigate(to);
  };

  const highlights = [
    {
      icon: (
        <LayoutGrid className="h-4 w-4 text-[#141413]" aria-hidden="true" focusable="false" />
      ),
      title: "Proper Windows App",
      body: "Installs to C:\\Program Files\\Leash with embedded icon, Start Menu entry, Desktop shortcut, and App Paths — search “Leash”, not an .exe.",
    },
    {
      icon: (
        <KeyRound className="h-4 w-4 text-[#141413]" aria-hidden="true" focusable="false" />
      ),
      title: "60s QR & Argon2id PIN",
      body: "One-time QR codes rotate every 60 seconds, invalidating old ones immediately. Desktop launches lock behind an Argon2id PIN with 5-try delays.",
    },
    {
      icon: (
        <ShieldCheck className="h-4 w-4 text-[#141413]" aria-hidden="true" focusable="false" />
      ),
      title: "One Phone Only",
      body: "Backend enforces a single paired phone per laptop (409 ALREADY_PAIRED). To switch phones or reset a forgotten PIN, uninstall and reinstall.",
    },
    {
      icon: (
        <Fingerprint className="h-4 w-4 text-[#141413]" aria-hidden="true" focusable="false" />
      ),
      title: "Upgraded Android Flows",
      body: "Device info consent, full-screen QR scanner with torch, fingerprint unlock before data shows, date-grouped camera gallery, and offline Pending delete.",
    },
  ];

  const realScreenshots = [
    { label: "STEP 1 · TERMS", image: RELEASE_SCREENSHOTS.terms },
    { label: "STEP 2 · RELAY & PIN", image: RELEASE_SCREENSHOTS.cloudPin },
    { label: "INSTALLER · UNINSTALL", image: RELEASE_SCREENSHOTS.installer },
  ];

  return (
    <div className="space-y-20">
      {/* Hero */}
      <section className="hero-enter space-y-6">
        <div className="inline-flex items-center gap-2 rounded-full bg-[#e8e6dc] px-3.5 py-1 text-xs font-medium text-[#141413]">
          <CheckCircle2
            className="h-3.5 w-3.5 shrink-0 text-[#1f6e43]"
            aria-hidden="true"
            focusable="false"
          />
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
          Lock, sleep, restart, shut down, monitor live CPU &amp; RAM, and capture webcam alerts — backed by Android Keystore ECDSA P-256 signing (hardware-backed when supported), Argon2id PIN protection, and a TLS-encrypted Cloudflare Worker relay or direct local Wi-Fi.
        </p>

        <div className="flex flex-wrap items-center gap-3 pt-1">
          <a href={WINDOWS_DOWNLOAD_URL} className="leash-btn-primary w-full sm:w-auto">
            <Download className="h-4 w-4 shrink-0" aria-hidden="true" focusable="false" />
            Download {RELEASE_VERSION} Leash-Setup.exe ({WINDOWS_SIZE})
          </a>
          <a href={ANDROID_DOWNLOAD_URL} className="leash-btn-secondary w-full sm:w-auto">
            <Smartphone className="h-4 w-4 shrink-0" aria-hidden="true" focusable="false" />
            Download {RELEASE_VERSION} Leash-Android.apk ({ANDROID_SIZE})
          </a>
          <a
            href="/download"
            onClick={(e) => handleLinkNav(e, "/download")}
            className="inline-flex min-h-[24px] items-center gap-1.5 px-2 py-1 text-xs font-medium text-[#5e5d59] hover:text-[#141413] hover:underline transition"
          >
            Checksums &amp; release notes
            <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
          </a>
        </div>
      </section>

      {/* Interactive animated Laptop + Phone showcase */}
      <section className="hero-enter-delay space-y-4">
        <div className="flex flex-wrap items-end justify-between gap-2">
          <div>
            <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
              INTERACTIVE {RELEASE_VERSION} PREVIEW
            </div>
            <h2 className="text-2xl tracking-tight">
              <span className="font-sans font-bold">Laptop &amp; phone, together.</span>{" "}
              <span className="font-serif font-normal">Walk through every new screen.</span>
            </h2>
          </div>
          <p className="text-xs text-[#5e5d59]">
            Windows frames show real v2.1.0 captures; Android frames show faithful UI previews.
          </p>
        </div>
        <ReleaseShowcase priorityHero />
      </section>

      {/* What's new in v2.1.0 */}
      <section className="scroll-reveal space-y-6">
        <div className="space-y-1">
          <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
            WHAT&apos;S NEW IN {RELEASE_VERSION}
          </div>
          <h2 className="text-2xl tracking-tight">
            <span className="font-sans font-bold">Refined end to end.</span>{" "}
            <span className="font-serif font-normal">
              Built around one-phone security and calm motion.
            </span>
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
            <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
              REAL WINDOWS CAPTURES · {RELEASE_VERSION}
            </div>
            <h2 className="text-2xl tracking-tight">
              <span className="font-sans font-bold">Screenshots from Windows 11.</span>{" "}
              <span className="font-serif font-normal">Native Rust UI, zero WebView.</span>
            </h2>
          </div>
          <a
            href="/guide"
            onClick={(e) => handleLinkNav(e, "/guide")}
            className="inline-flex min-h-[24px] items-center gap-1.5 py-1 text-xs font-medium text-[#141413] hover:underline"
          >
            Open step-by-step guide
            <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
          </a>
        </div>

        <div className="grid gap-5 md:grid-cols-3">
          {realScreenshots.map((shot) => (
            <figure key={shot.image.src} className="leash-card overflow-hidden flex flex-col">
              <button
                type="button"
                onClick={() => setLightboxImage(shot.image)}
                aria-label={`Enlarge screenshot: ${shot.image.title}`}
                className="group relative flex aspect-[4/3] w-full items-center justify-center border-b border-[#7a7970] bg-[#e8e6dc] p-2 hover:bg-[#dedcd1] transition cursor-pointer"
              >
                <img
                  src={shot.image.src}
                  alt={shot.image.alt}
                  width={shot.image.width}
                  height={shot.image.height}
                  loading="lazy"
                  className="h-full w-full object-contain"
                />
                <span className="inline-flex items-center gap-1 rounded-full border border-[#7a7970] bg-[#faf9f5]/95 px-2.5 py-1 text-xs font-medium text-[#141413] absolute right-2.5 bottom-2.5 group-hover:bg-[#e8e6dc]">
                  <Expand className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
                  Enlarge
                </span>
              </button>
              <figcaption className="p-4 space-y-1">
                <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
                  {shot.label}
                </div>
                <div className="text-sm font-semibold text-[#141413]">{shot.image.title}</div>
                <p className="text-xs text-[#5e5d59] leading-relaxed">{shot.image.caption}</p>
              </figcaption>
            </figure>
          ))}
        </div>
      </section>

      {/* Explore pages */}
      <section className="scroll-reveal space-y-6">
        <h2 className="text-2xl tracking-tight">
          <span className="font-sans font-bold">Explore Leash.</span>{" "}
          <span className="font-serif font-normal">
            Dedicated pages for every part of the system.
          </span>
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
              body: "Direct v2.2.0 downloads with one-click SHA-256 copy and changelog details.",
            },
            {
              to: "/faq" as PageRoute,
              eyebrow: "ANSWERS",
              title: "Security & FAQ",
              body: "Expandable answers on single-phone limits, forgotten PINs, offline mode, and storage.",
            },
          ].map((card) => (
            <a
              key={card.to}
              href={card.to}
              onClick={(e) => handleLinkNav(e, card.to)}
              className="leash-interactive-card p-5 text-left space-y-2.5 transition flex flex-col justify-between"
            >
              <div className="space-y-2">
                <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
                  {card.eyebrow}
                </div>
                <h3 className="text-sm font-semibold text-[#141413]">{card.title}</h3>
                <p className="text-xs text-[#5e5d59] leading-relaxed">{card.body}</p>
              </div>
              <div className="inline-flex min-h-[24px] items-center gap-1.5 pt-2 text-xs font-medium text-[#141413]">
                Open page
                <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
              </div>
            </a>
          ))}
        </div>
      </section>

      <ImageLightbox image={lightboxImage} onClose={() => setLightboxImage(null)} />
    </div>
  );
}
