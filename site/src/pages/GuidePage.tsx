import { ArrowRight, Camera, Download, Fingerprint, Smartphone } from "lucide-react";
import {
  ANDROID_DOWNLOAD_URL,
  PageRoute,
  RELEASE_VERSION,
  WINDOWS_DOWNLOAD_URL,
} from "../components/Layout";

export function GuidePage({ navigate }: { navigate: (to: PageRoute) => void }) {
  return (
    <div className="space-y-12">
      <section className="hero-enter space-y-4">
        <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">
          STEP-BY-STEP GUIDE · {RELEASE_VERSION}
        </div>
        <h1
          id="page-heading"
          tabIndex={-1}
          className="max-w-3xl text-3xl sm:text-4xl tracking-tight leading-[1.15] outline-none"
        >
          <span className="font-sans font-bold">Setup guide.</span>{" "}
          <span className="font-serif font-normal">
            From downloading both {RELEASE_VERSION} apps to pairing in 5 simple steps.
          </span>
        </h1>
        <p className="max-w-2xl text-sm text-[#5e5d59] leading-relaxed">
          Complete this once. After pairing, Leash runs silently in the background and opens as a proper Windows app whenever you search <strong className="text-[#141413]">Leash</strong> in Start Menu.
        </p>
      </section>

      <div className="space-y-6">
        {/* Step 1 */}
        <div className="hero-enter-delay leash-card p-6 space-y-4">
          <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 01 · DOWNLOAD</div>
          <h2 className="text-lg font-semibold text-[#141413]">Download the Windows installer &amp; Android APK</h2>
          <p className="text-sm text-[#5e5d59] leading-relaxed">
            Download <code className="text-[#141413]">Leash-Setup.exe</code> (24.48 MB) on your Windows 11 laptop and <code className="text-[#141413]">Leash-Android.apk</code> (41.72 MB) on your Android 8+ phone. Enable <strong className="text-[#141413]">Install unknown apps</strong> on Android when prompted.
          </p>
          <div className="flex flex-wrap gap-3">
            <a href={WINDOWS_DOWNLOAD_URL} className="leash-btn-primary">
              <Download className="h-4 w-4" />
              Download Leash-Setup.exe
            </a>
            <a href={ANDROID_DOWNLOAD_URL} className="leash-btn-secondary">
              <Smartphone className="h-4 w-4" />
              Download Leash-Android.apk
            </a>
          </div>
        </div>

        {/* Step 2 */}
        <div className="scroll-reveal leash-card p-6 grid gap-6 md:grid-cols-[1fr_280px] items-center">
          <div className="space-y-2.5">
            <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 02 · INSTALL AS A WINDOWS APP</div>
            <h2 className="text-lg font-semibold text-[#141413]">Run Leash-Setup.exe &amp; click Install</h2>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Accept the Windows UAC prompt. Leash installs <code className="text-[#141413]">Leash.exe</code> and <code className="text-[#141413]">LeashService.exe</code> into <code className="text-[#141413]">C:\Program Files\Leash</code>, adds a proper <strong className="text-[#141413]">Leash</strong> Start Menu entry and Desktop shortcut, configures the private firewall rule, and enables complete Uninstall in Windows Installed apps. Click <strong className="text-[#141413]">Open Leash</strong> when done.
            </p>
            <p className="text-xs text-[#5e5d59]">
              Upgrading from an older build? Choose <strong className="text-[#141413]">Uninstall</strong> first (shown right in the capture), then run the installer again to install cleanly.
            </p>
          </div>
          <img
            src="/releases/win-installer.png"
            alt="Real Leash-Setup.exe v2.1.0 installer screenshot"
            width={668}
            height={748}
            loading="lazy"
            className="mx-auto w-full max-w-[260px] rounded-xl border border-[#dedcd1]"
          />
        </div>

        {/* Step 3 */}
        <div className="scroll-reveal leash-card p-6 grid gap-6 md:grid-cols-[1fr_360px] items-center">
          <div className="space-y-2.5">
            <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 03 · TERMS &amp; CONDITIONS</div>
            <h2 className="text-lg font-semibold text-[#141413]">Review the draft terms &amp; confirm ownership</h2>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Read the terms covering remote power control, live performance data, webcam capture notices, encrypted storage, single-phone binding, and full uninstall deletion. Check <strong className="text-[#141413]">I accept</strong> and click <strong className="text-[#141413]">Continue</strong>.
            </p>
          </div>
          <img
            src="/releases/win-terms.png"
            alt="Real Leash v2.1.0 Windows Terms & conditions screenshot"
            width={1218}
            height={872}
            loading="lazy"
            className="w-full rounded-xl border border-[#dedcd1]"
          />
        </div>

        {/* Step 4 */}
        <div className="scroll-reveal leash-card p-6 grid gap-6 md:grid-cols-[1fr_360px] items-center">
          <div className="space-y-2.5">
            <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 04 · CLOUDFLARE RELAY &amp; 6-DIGIT PIN</div>
            <h2 className="text-lg font-semibold text-[#141413]">Verify your relay and protect Leash with a PIN</h2>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Paste your Cloudflare Worker URL and <code className="text-[#141413]">RELAY_TOKEN</code>, pick a <strong className="text-[#141413]">6-digit PIN</strong>, and click <strong className="text-[#141413]">Continue</strong>. Leash tests the relay live before hashing your PIN with Argon2id and displaying your 60-second rotating QR code.
            </p>
          </div>
          <img
            src="/releases/win-cloud-pin.png"
            alt="Real Leash v2.1.0 Windows Cloudflare relay and PIN setup screenshot"
            width={1218}
            height={872}
            loading="lazy"
            className="w-full rounded-xl border border-[#dedcd1]"
          />
        </div>

        {/* Step 5 */}
        <div className="scroll-reveal leash-card p-6 space-y-4">
          <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 05 · SCAN &amp; UNLOCK ON ANDROID</div>
          <h2 className="text-lg font-semibold text-[#141413]">Confirm device info, scan the 60s QR, and verify fingerprint</h2>
          <div className="grid gap-4 md:grid-cols-3 text-xs text-[#5e5d59]">
            <div className="rounded-xl border border-[#dedcd1] bg-[#faf9f5] p-4 space-y-1.5">
              <div className="flex items-center gap-1.5 font-semibold text-[#141413]">
                <Smartphone className="h-4 w-4" />
                Device info
              </div>
              <p className="leading-relaxed">
                Review your phone model and Android version, check the confirmation box, and tap Continue.
              </p>
            </div>
            <div className="rounded-xl border border-[#dedcd1] bg-[#faf9f5] p-4 space-y-1.5">
              <div className="flex items-center gap-1.5 font-semibold text-[#141413]">
                <Fingerprint className="h-4 w-4" />
                Scan + Fingerprint
              </div>
              <p className="leading-relaxed">
                Use the full-screen scanner (with torch toggle). Pairing finishes only after fingerprint or screen-lock succeeds.
              </p>
            </div>
            <div className="rounded-xl border border-[#dedcd1] bg-[#faf9f5] p-4 space-y-1.5">
              <div className="flex items-center gap-1.5 font-semibold text-[#141413]">
                <Camera className="h-4 w-4" />
                Dashboard &amp; Camera
              </div>
              <p className="leading-relaxed">
                Subsequent launches ask only for your fingerprint/PIN. Control power, view live metrics, and manage encrypted photos.
              </p>
            </div>
          </div>
        </div>
      </div>

      <div className="flex justify-end">
        <button type="button" onClick={() => navigate("/faq")} className="leash-btn-secondary cursor-pointer">
          Read security &amp; troubleshooting FAQ
          <ArrowRight className="h-4 w-4" />
        </button>
      </div>
    </div>
  );
}
