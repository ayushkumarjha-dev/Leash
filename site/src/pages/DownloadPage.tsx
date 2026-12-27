import { Check, Copy, Download, Monitor, ShieldCheck, Smartphone } from "lucide-react";
import { useState } from "react";
import {
  ANDROID_DOWNLOAD_URL,
  ANDROID_SHA256,
  RELEASE_VERSION,
  WINDOWS_DOWNLOAD_URL,
  WINDOWS_SHA256,
} from "../components/Layout";

export function DownloadPage() {
  const [copied, setCopied] = useState<"win" | "android" | null>(null);

  const copyHash = async (which: "win" | "android", hash: string) => {
    try {
      await navigator.clipboard.writeText(hash);
      setCopied(which);
      window.setTimeout(() => setCopied((prev) => (prev === which ? null : prev)), 2000);
    } catch {
      // Clipboard API unavailable
    }
  };

  return (
    <div className="space-y-12">
      <section className="hero-enter space-y-4">
        <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
          RELEASES · {RELEASE_VERSION}
        </div>
        <h1
          id="page-heading"
          tabIndex={-1}
          className="max-w-3xl text-3xl sm:text-4xl tracking-tight leading-[1.15] outline-none"
        >
          <span className="font-sans font-bold">Download Leash.</span>{" "}
          <span className="font-serif font-normal">
            Verify every installer and APK with its SHA-256 checksum.
          </span>
        </h1>
      </section>

      <div className="hero-enter-delay grid gap-6 md:grid-cols-2">
        <div className="leash-card p-6 space-y-4 flex flex-col justify-between">
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <h2 className="text-lg font-semibold text-[#141413]">Leash for Windows 11</h2>
                <p className="text-xs text-[#5e5d59]">
                  {RELEASE_VERSION} · 24.48 MB · Windows 11 x64 (Native Rust UI + Service)
                </p>
              </div>
              <Monitor className="h-5 w-5 text-[#30302e]" />
            </div>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Installs <code className="text-[#141413]">Leash.exe</code> and the 24/7 background service (<code className="text-[#141413]">LeashService.exe</code>), adds Start Menu &amp; Desktop shortcuts with embedded multi-resolution icon, configures Event ID 4625 auditing, and registers full uninstall in Windows Installed apps.
            </p>
            <div className="border-t border-[#dedcd1] pt-3 space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="leash-mono-upper text-[10px] font-medium text-[#5e5d59]">
                  SHA-256
                </span>
                <button
                  type="button"
                  onClick={() => copyHash("win", WINDOWS_SHA256)}
                  className="inline-flex items-center gap-1 text-[11px] font-medium text-[#141413] hover:underline cursor-pointer"
                >
                  {copied === "win" ? <Check className="h-3 w-3 text-[#1f6e43]" /> : <Copy className="h-3 w-3" />}
                  {copied === "win" ? "Copied" : "Copy"}
                </button>
              </div>
              <div className="leash-mono-upper text-[11px] text-[#5e5d59] break-all">
                {WINDOWS_SHA256}
              </div>
            </div>
          </div>
          <a href={WINDOWS_DOWNLOAD_URL} className="leash-btn-primary w-full">
            <Download className="h-4 w-4" />
            Download Leash-Setup.exe
          </a>
        </div>

        <div className="leash-card p-6 space-y-4 flex flex-col justify-between">
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <h2 className="text-lg font-semibold text-[#141413]">Leash for Android</h2>
                <p className="text-xs text-[#5e5d59]">
                  {RELEASE_VERSION} · 41.72 MB · Android 8+ (API 26+) with Biometrics
                </p>
              </div>
              <Smartphone className="h-5 w-5 text-[#30302e]" />
            </div>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Native Kotlin &amp; Jetpack Compose app with device-info consent, full-screen QR scanner with torch, fingerprint unlock, cached telemetry timestamps, swipe/pinch-zoom Camera gallery, and offline Pending delete queue. Currently debug-signed.
            </p>
            <div className="border-t border-[#dedcd1] pt-3 space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="leash-mono-upper text-[10px] font-medium text-[#5e5d59]">
                  SHA-256
                </span>
                <button
                  type="button"
                  onClick={() => copyHash("android", ANDROID_SHA256)}
                  className="inline-flex items-center gap-1 text-[11px] font-medium text-[#141413] hover:underline cursor-pointer"
                >
                  {copied === "android" ? <Check className="h-3 w-3 text-[#1f6e43]" /> : <Copy className="h-3 w-3" />}
                  {copied === "android" ? "Copied" : "Copy"}
                </button>
              </div>
              <div className="leash-mono-upper text-[11px] text-[#5e5d59] break-all">
                {ANDROID_SHA256}
              </div>
            </div>
          </div>
          <a href={ANDROID_DOWNLOAD_URL} className="leash-btn-secondary w-full">
            <Download className="h-4 w-4" />
            Download Leash-Android.apk
          </a>
        </div>
      </div>

      {/* Release Notes Summary */}
      <section className="scroll-reveal leash-card p-6 space-y-4">
        <div className="flex items-center justify-between flex-wrap gap-2 border-b border-[#dedcd1] pb-3">
          <h2 className="text-base font-semibold text-[#141413]">Highlights in {RELEASE_VERSION}</h2>
          <a
            href="https://github.com/ayushkumarjha-dev/Leash/releases/tag/v2.1.0"
            target="_blank"
            rel="noreferrer"
            className="text-xs font-medium text-[#141413] hover:underline"
          >
            View full GitHub release →
          </a>
        </div>
        <div className="grid gap-4 md:grid-cols-2 text-xs text-[#5e5d59] leading-relaxed">
          <ul className="space-y-1.5">
            <li>• Proper Start Menu &amp; Desktop app entry (search “Leash”, not an .exe)</li>
            <li>• Multi-resolution Leash icon and PE metadata embedded in all binaries</li>
            <li>• Scrollable draft Terms, live Cloudflare relay check, and Argon2id 6-digit PIN</li>
            <li>• Complete Uninstall deletes service, shortcuts, secrets, and encrypted photos</li>
          </ul>
          <ul className="space-y-1.5">
            <li>• 60-second auto-rotating QR codes invalidating old tokens immediately</li>
            <li>• One-phone-only backend lock (409 ALREADY_PAIRED, 403 ONE_PHONE_ONLY)</li>
            <li>• Android fingerprint-only lock screen &amp; timestamped cached dashboard values</li>
            <li>• Date-grouped Camera gallery, swipe/zoom viewer &amp; offline Pending delete queue</li>
          </ul>
        </div>
      </section>

      <div className="scroll-reveal leash-card p-6 space-y-3">
        <div className="flex items-center gap-2 text-sm font-semibold text-[#141413]">
          <ShieldCheck className="h-4 w-4" />
          Verify checksum in PowerShell
        </div>
        <pre className="overflow-x-auto rounded-xl border border-[#dedcd1] bg-[#faf9f5] p-4 font-mono text-xs text-[#30302e]">
          Get-FileHash .\Leash-Setup.exe -Algorithm SHA256
        </pre>
      </div>
    </div>
  );
}
