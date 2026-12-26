import {
  ArrowRight,
  CheckCircle2,
  Download,
  Monitor,
  Smartphone,
} from "lucide-react";
import { ANDROID_DOWNLOAD_URL, PageRoute, WINDOWS_DOWNLOAD_URL } from "../components/Layout";

export function HomePage({ navigate }: { navigate: (to: PageRoute) => void }) {
  return (
    <div className="space-y-20">
      {/* Hero */}
      <section className="grid gap-10 lg:grid-cols-[1.15fr_0.85fr] items-center">
        <div className="space-y-6">
          <div className="inline-flex items-center gap-1.5 rounded-full bg-[#e8e6dc] px-3 py-1 text-xs font-medium text-[#141413]">
            <CheckCircle2 className="h-3.5 w-3.5" />
            Cloudflare Relay &amp; Local Wi-Fi
          </div>

          <h1 className="text-3xl sm:text-5xl tracking-tight leading-[1.15] text-[#141413]">
            <span className="font-sans font-bold">Your laptop, always within reach.</span>{" "}
            <span className="font-serif font-normal">
              Control your Windows 11 laptop from your Android phone, nearby or far away.
            </span>
          </h1>

          <p className="max-w-xl text-sm sm:text-base text-[#5e5d59] leading-relaxed">
            Lock, sleep, restart, monitor live CPU &amp; RAM, and capture security snapshots — protected by Android Keystore ECDSA P-256 signing and fingerprint verification.
          </p>

          <div className="flex flex-wrap gap-3 pt-1">
            <a href={WINDOWS_DOWNLOAD_URL} className="leash-btn-primary w-full sm:w-auto">
              <Download className="h-4 w-4" />
              Download for Windows
            </a>
            <a href={ANDROID_DOWNLOAD_URL} className="leash-btn-secondary w-full sm:w-auto">
              <Smartphone className="h-4 w-4" />
              Download for Android
            </a>
          </div>
        </div>

        {/* Visual preview card */}
        <div className="leash-card p-5 space-y-4">
          <div className="flex items-center justify-between border-b border-[#dedcd1] pb-3">
            <span className="leash-mono-upper text-[11px] font-medium text-[#5e5d59]">
              WINDOWS 11 + ANDROID
            </span>
            <button
              type="button"
              onClick={() => navigate("/guide")}
              className="inline-flex items-center gap-1 text-xs font-medium text-[#141413] hover:underline cursor-pointer"
            >
              Read setup guide
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          </div>
          <img
            src="/guide/step1-desktop-setup.png"
            alt="Leash Windows setup wizard"
            className="w-full rounded-xl border border-[#dedcd1]"
          />
          <div className="flex items-center justify-between text-xs text-[#5e5d59]">
            <span>Starts silently in system tray at boot</span>
            <span className="leash-mono-upper">ECDSA P-256</span>
          </div>
        </div>
      </section>

      {/* Explore sections */}
      <section className="space-y-6">
        <h2 className="text-2xl tracking-tight">
          <span className="font-sans font-bold">Explore Leash.</span>{" "}
          <span className="font-serif font-normal">Dedicated pages for every part of the system.</span>
        </h2>

        <div className="grid gap-6 sm:grid-cols-2 lg:grid-cols-4">
          {[
            {
              to: "/features" as PageRoute,
              eyebrow: "CAPABILITIES",
              title: "Features & Architecture",
              body: "Power controls, live telemetry charts, Event 4625 camera alerts, and end-to-end signing.",
            },
            {
              to: "/guide" as PageRoute,
              eyebrow: "WALKTHROUGH",
              title: "5-Step Setup Guide",
              body: "Illustrated instructions from downloading both installers to scanning the QR code.",
            },
            {
              to: "/download" as PageRoute,
              eyebrow: "RELEASES",
              title: "Download & Checksums",
              body: "Windows 11 installer and Android APK with SHA-256 verification hashes.",
            },
            {
              to: "/faq" as PageRoute,
              eyebrow: "ANSWERS",
              title: "Security & FAQ",
              body: "Offline Wi-Fi mode, Cloudflare relay isolation, photo storage, and limitations.",
            },
          ].map((card) => (
            <button
              key={card.to}
              type="button"
              onClick={() => navigate(card.to)}
              className="leash-card p-6 text-left space-y-2.5 hover:bg-[#e8e6dc] transition cursor-pointer flex flex-col justify-between"
            >
              <div className="space-y-2">
                <div className="leash-mono-upper text-[11px] font-medium text-[#5e5d59]">{card.eyebrow}</div>
                <h3 className="text-base font-semibold text-[#141413]">{card.title}</h3>
                <p className="text-sm text-[#5e5d59] leading-relaxed">{card.body}</p>
              </div>
              <div className="inline-flex items-center gap-1.5 pt-3 text-xs font-medium text-[#141413]">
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
