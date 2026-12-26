import { Download, Monitor, ShieldCheck, Smartphone } from "lucide-react";
import { ANDROID_DOWNLOAD_URL, WINDOWS_DOWNLOAD_URL } from "../components/Layout";

const WINDOWS_SHA256 = "462496B50D4E96868C8D2264B1A3205195B5C54EAFBF30FC53EE1516500481F9";
const ANDROID_SHA256 = "ECF0CF1168FE5F156D002694494E8FC7D079EB1CA8D48674D3A22BC58423F76E";

export function DownloadPage() {
  return (
    <div className="space-y-12">
      <section className="space-y-4">
        <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">RELEASES</div>
        <h1 className="max-w-3xl text-3xl sm:text-4xl tracking-tight leading-[1.15]">
          <span className="font-sans font-bold">Download Leash.</span>{" "}
          <span className="font-serif font-normal">
            Verify every installer and APK with its SHA-256 checksum.
          </span>
        </h1>
      </section>

      <div className="grid gap-6 md:grid-cols-2">
        <div className="leash-card p-6 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="text-lg font-semibold text-[#141413]">Leash for Windows 11</h2>
              <p className="text-xs text-[#5e5d59]">v2.0.0 · 21.13 MB · Windows 11 x64 (Native Rust UI + Service)</p>
            </div>
            <Monitor className="h-5 w-5 text-[#30302e]" />
          </div>
          <p className="text-sm text-[#5e5d59] leading-relaxed">
            Includes the 24/7 Rust background service (<code className="text-[#141413]">agent-service</code>), system tray app (<code className="text-[#141413]">agent-helper</code>), Event ID 4625 audit setup, and Apps &amp; Features uninstaller.
          </p>
          <div className="leash-mono-upper border-t border-[#dedcd1] pt-3 text-[11px] text-[#5e5d59] break-all">
            SHA-256: {WINDOWS_SHA256}
          </div>
          <a href={WINDOWS_DOWNLOAD_URL} className="leash-btn-primary w-full">
            <Download className="h-4 w-4" />
            Download Windows Installer (.exe)
          </a>
        </div>

        <div className="leash-card p-6 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="text-lg font-semibold text-[#141413]">Leash for Android</h2>
              <p className="text-xs text-[#5e5d59]">v2.0.0 · 41.72 MB · Android 9+ with Biometrics</p>
            </div>
            <Smartphone className="h-5 w-5 text-[#30302e]" />
          </div>
          <p className="text-sm text-[#5e5d59] leading-relaxed">
            Native Kotlin &amp; Jetpack Compose app with CameraX QR scanner, Android Keystore ECDSA P-256 signing, fingerprint unlock, and Gallery export.
          </p>
          <div className="leash-mono-upper border-t border-[#dedcd1] pt-3 text-[11px] text-[#5e5d59] break-all">
            SHA-256: {ANDROID_SHA256}
          </div>
          <a href={ANDROID_DOWNLOAD_URL} className="leash-btn-secondary w-full">
            <Download className="h-4 w-4" />
            Download Android APK (.apk)
          </a>
        </div>
      </div>

      <div className="leash-card p-6 space-y-3">
        <div className="flex items-center gap-2 text-sm font-semibold text-[#141413]">
          <ShieldCheck className="h-4 w-4" />
          Verify checksum in PowerShell
        </div>
        <pre className="overflow-x-auto rounded-xl border border-[#dedcd1] bg-[#faf9f5] p-4 font-mono text-xs text-[#30302e]">
          Get-FileHash .\LaptopControl-Setup.exe -Algorithm SHA256
        </pre>
      </div>
    </div>
  );
}
