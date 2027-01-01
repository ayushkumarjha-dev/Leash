import {
  AlertCircle,
  Check,
  Copy,
  Download,
  Monitor,
  ShieldCheck,
  Smartphone,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import {
  ANDROID_DOWNLOAD_URL,
  ANDROID_SHA256,
  ANDROID_SIZE,
  RELEASE_VERSION,
  WINDOWS_DOWNLOAD_URL,
  WINDOWS_SHA256,
  WINDOWS_SIZE,
} from "../components/Layout";

type CopyTarget = "win" | "android";

export function DownloadPage() {
  const [copyState, setCopyState] = useState<{
    which: CopyTarget;
    status: "copied" | "error";
  } | null>(null);
  const timerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) window.clearTimeout(timerRef.current);
    };
  }, []);

  const copyHash = async (which: CopyTarget, hash: string) => {
    if (timerRef.current !== null) window.clearTimeout(timerRef.current);
    try {
      if (!navigator.clipboard?.writeText) {
        throw new Error("Clipboard API unavailable");
      }
      await navigator.clipboard.writeText(hash);
      setCopyState({ which, status: "copied" });
    } catch {
      setCopyState({ which, status: "error" });
    }
    timerRef.current = window.setTimeout(() => {
      setCopyState(null);
      timerRef.current = null;
    }, 4500);
  };

  const statusMessage =
    copyState === null
      ? ""
      : copyState.status === "copied"
        ? `${copyState.which === "win" ? "Windows" : "Android"} SHA-256 checksum copied to clipboard.`
        : `Failed to copy ${copyState.which === "win" ? "Windows" : "Android"} SHA-256 checksum. Select and copy it manually.`;

  return (
    <div className="space-y-12">
      <div role="status" aria-live="polite" aria-atomic="true" className="sr-only">
        {statusMessage}
      </div>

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
        <p className="max-w-2xl rounded-xl border border-[#7a7970] bg-[#f5f4ed] px-4 py-3 text-xs text-[#30302e] leading-relaxed">
          <strong className="text-[#141413]">Release verification &amp; signing status:</strong>{" "}
          Published checksums and file sizes below apply to the tagged GitHub Release{" "}
          <code className="text-[#141413]">{RELEASE_VERSION}</code> assets. The Android APK is release-signed and R8-minified; Windows binaries are currently unsigned (Authenticode code signing is on the roadmap).
        </p>
      </section>

      <div className="hero-enter-delay grid gap-6 md:grid-cols-2">
        <div className="leash-card p-6 space-y-4 flex flex-col justify-between min-w-0">
          <div className="space-y-4 min-w-0">
            <div className="flex items-center justify-between gap-2">
              <div className="min-w-0">
                <h2 className="text-lg font-semibold text-[#141413]">Leash for Windows 11</h2>
                <p className="text-xs text-[#5e5d59]">
                  {RELEASE_VERSION} · {WINDOWS_SIZE} · Windows 11 x64 (Native Rust UI + Service)
                </p>
              </div>
              <Monitor
                className="h-5 w-5 shrink-0 text-[#30302e]"
                aria-hidden="true"
                focusable="false"
              />
            </div>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Installs <code className="text-[#141413]">Leash.exe</code> and the 24/7 background service (<code className="text-[#141413]">LeashService.exe</code>), adds Start Menu &amp; Desktop shortcuts with embedded multi-resolution icon, configures Event ID 4625 auditing, and registers full uninstall in Windows Installed apps. Currently unsigned.
            </p>
            <div className="border-t border-[#dedcd1] pt-3 space-y-1.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
                  SHA-256
                </span>
                <button
                  type="button"
                  onClick={() => copyHash("win", WINDOWS_SHA256)}
                  aria-label={
                    copyState?.which === "win" && copyState.status === "copied"
                      ? "Windows SHA-256 checksum copied"
                      : copyState?.which === "win" && copyState.status === "error"
                        ? "Failed to copy Windows SHA-256 checksum"
                        : "Copy Windows SHA-256 checksum"
                  }
                  className={`inline-flex min-h-[24px] items-center gap-1 rounded-md border px-2 py-1 text-xs font-medium transition cursor-pointer ${
                    copyState?.which === "win" && copyState.status === "error"
                      ? "border-[#b3261e] bg-[#f5e8e6] text-[#b3261e]"
                      : "border-[#7a7970] bg-[#faf9f5] text-[#141413] hover:border-[#30302e] hover:bg-[#e8e6dc]"
                  }`}
                >
                  {copyState?.which === "win" && copyState.status === "copied" ? (
                    <Check
                      className="h-3.5 w-3.5 text-[#1f6e43]"
                      aria-hidden="true"
                      focusable="false"
                    />
                  ) : copyState?.which === "win" && copyState.status === "error" ? (
                    <AlertCircle className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
                  )}
                  {copyState?.which === "win" && copyState.status === "copied"
                    ? "Copied"
                    : copyState?.which === "win" && copyState.status === "error"
                      ? "Copy failed"
                      : "Copy"}
                </button>
              </div>
              <div className="leash-mono-upper leash-wrap-anywhere text-xs text-[#30302e]">
                {WINDOWS_SHA256}
              </div>
              {copyState?.which === "win" && copyState.status === "error" && (
                <p className="text-xs text-[#b3261e]">
                  Clipboard unavailable. Select and copy the checksum above manually.
                </p>
              )}
            </div>
          </div>
          <a href={WINDOWS_DOWNLOAD_URL} className="leash-btn-primary w-full">
            <Download className="h-4 w-4 shrink-0" aria-hidden="true" focusable="false" />
            Download {RELEASE_VERSION} Leash-Setup.exe ({WINDOWS_SIZE})
          </a>
        </div>

        <div className="leash-card p-6 space-y-4 flex flex-col justify-between min-w-0">
          <div className="space-y-4 min-w-0">
            <div className="flex items-center justify-between gap-2">
              <div className="min-w-0">
                <h2 className="text-lg font-semibold text-[#141413]">Leash for Android</h2>
                <p className="text-xs text-[#5e5d59]">
                  {RELEASE_VERSION} · {ANDROID_SIZE} · Android 8+ (API 26+) with Biometrics
                </p>
              </div>
              <Smartphone
                className="h-5 w-5 shrink-0 text-[#30302e]"
                aria-hidden="true"
                focusable="false"
              />
            </div>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Native Kotlin &amp; Jetpack Compose app (release-signed &amp; R8-minified) with Keystore-encrypted preferences, fail-closed biometrics, FLAG_SECURE, manual pairing-link fallback, E2EE v1 relay support, swipe/pinch-zoom Camera gallery, and offline Pending delete queue.
            </p>
            <div className="border-t border-[#dedcd1] pt-3 space-y-1.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
                  SHA-256
                </span>
                <button
                  type="button"
                  onClick={() => copyHash("android", ANDROID_SHA256)}
                  aria-label={
                    copyState?.which === "android" && copyState.status === "copied"
                      ? "Android SHA-256 checksum copied"
                      : copyState?.which === "android" && copyState.status === "error"
                        ? "Failed to copy Android SHA-256 checksum"
                        : "Copy Android SHA-256 checksum"
                  }
                  className={`inline-flex min-h-[24px] items-center gap-1 rounded-md border px-2 py-1 text-xs font-medium transition cursor-pointer ${
                    copyState?.which === "android" && copyState.status === "error"
                      ? "border-[#b3261e] bg-[#f5e8e6] text-[#b3261e]"
                      : "border-[#7a7970] bg-[#faf9f5] text-[#141413] hover:border-[#30302e] hover:bg-[#e8e6dc]"
                  }`}
                >
                  {copyState?.which === "android" && copyState.status === "copied" ? (
                    <Check
                      className="h-3.5 w-3.5 text-[#1f6e43]"
                      aria-hidden="true"
                      focusable="false"
                    />
                  ) : copyState?.which === "android" && copyState.status === "error" ? (
                    <AlertCircle className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" aria-hidden="true" focusable="false" />
                  )}
                  {copyState?.which === "android" && copyState.status === "copied"
                    ? "Copied"
                    : copyState?.which === "android" && copyState.status === "error"
                      ? "Copy failed"
                      : "Copy"}
                </button>
              </div>
              <div className="leash-mono-upper leash-wrap-anywhere text-xs text-[#30302e]">
                {ANDROID_SHA256}
              </div>
              {copyState?.which === "android" && copyState.status === "error" && (
                <p className="text-xs text-[#b3261e]">
                  Clipboard unavailable. Select and copy the checksum above manually.
                </p>
              )}
            </div>
          </div>
          <a href={ANDROID_DOWNLOAD_URL} className="leash-btn-secondary w-full">
            <Download className="h-4 w-4 shrink-0" aria-hidden="true" focusable="false" />
            Download {RELEASE_VERSION} Leash-Android.apk ({ANDROID_SIZE})
          </a>
        </div>
      </div>

      {/* Release Notes Summary */}
      <section className="scroll-reveal leash-card p-6 space-y-4">
        <div className="flex items-center justify-between flex-wrap gap-2 border-b border-[#dedcd1] pb-3">
          <h2 className="text-base font-semibold text-[#141413]">Highlights in {RELEASE_VERSION}</h2>
          <a
            href="https://github.com/ayushkumarjha-dev/Leash/releases/tag/v2.2.0"
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex min-h-[24px] items-center py-1 text-xs font-medium text-[#141413] hover:underline"
          >
            View full GitHub release →
            <span className="sr-only"> (opens in a new tab)</span>
          </a>
        </div>
        <div className="grid gap-4 md:grid-cols-2 text-xs text-[#5e5d59] leading-relaxed">
          <ul className="list-disc pl-5 space-y-1.5">
            <li>End-to-end encryption v1 over Cloudflare relay (ephemeral P-256 ECDH + AES-256-GCM)</li>
            <li>Fail-closed RELAY_TOKEN (&gt;=32 chars), per-device room isolation &amp; non-evicting /relay/probe</li>
            <li>Protected ProgramData DACLs, DPAPI-wrapped secrets, and server-side X-Unlock-Token IPC</li>
            <li>De-elevated helper launch, scoped firewall rules &amp; System32 executable resolution</li>
          </ul>
          <ul className="list-disc pl-5 space-y-1.5">
            <li>Release-signed, R8-minified Android APK with FLAG_SECURE &amp; encrypted DataStore</li>
            <li>Fail-closed biometric unlock, re-lock back-stack protection &amp; strict QR/link parsing</li>
            <li>Fixed laptopcontrol://pair? QR &amp; manual pairing fallback with direct port support</li>
            <li>WCAG 2.2 AA contrast tokens (#7A7970), UIA labels &amp; accessible hold-to-confirm</li>
          </ul>
        </div>
      </section>

      <div className="scroll-reveal leash-card p-6 space-y-4">
        <div className="flex items-center gap-2 text-sm font-semibold text-[#141413]">
          <ShieldCheck className="h-4 w-4 shrink-0" aria-hidden="true" focusable="false" />
          Verify checksums before installing
        </div>
        <div className="space-y-2">
          <p className="text-xs font-medium text-[#30302e]">Windows PowerShell (Windows installer &amp; APK)</p>
          <pre
            tabIndex={0}
            role="region"
            aria-label="PowerShell SHA-256 verification commands for Windows installer and Android APK"
            className="overflow-x-auto rounded-xl border border-[#7a7970] bg-[#faf9f5] p-4 font-mono text-xs text-[#30302e]"
          >
            {`Get-FileHash .\\Leash-Setup.exe -Algorithm SHA256\nGet-FileHash .\\Leash-Android.apk -Algorithm SHA256`}
          </pre>
        </div>
        <div className="space-y-2">
          <p className="text-xs font-medium text-[#30302e]">
            Command Prompt (certutil) or Linux / macOS / Termux (sha256sum)
          </p>
          <pre
            tabIndex={0}
            role="region"
            aria-label="certutil and sha256sum verification commands for Android APK"
            className="overflow-x-auto rounded-xl border border-[#7a7970] bg-[#faf9f5] p-4 font-mono text-xs text-[#30302e]"
          >
            {`certutil -hashfile Leash-Android.apk SHA256\nsha256sum Leash-Android.apk`}
          </pre>
        </div>
      </div>
    </div>
  );
}
