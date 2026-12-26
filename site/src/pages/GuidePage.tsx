import { ArrowRight } from "lucide-react";
import { ANDROID_DOWNLOAD_URL, PageRoute, WINDOWS_DOWNLOAD_URL } from "../components/Layout";

export function GuidePage({ navigate }: { navigate: (to: PageRoute) => void }) {
  return (
    <div className="space-y-12">
      <section className="space-y-4">
        <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP-BY-STEP GUIDE</div>
        <h1 className="max-w-3xl text-3xl sm:text-4xl tracking-tight leading-[1.15]">
          <span className="font-sans font-bold">Setup guide.</span>{" "}
          <span className="font-serif font-normal">
            From downloading both apps to controlling your laptop in 5 simple steps.
          </span>
        </h1>
        <p className="max-w-2xl text-sm text-[#5e5d59] leading-relaxed">
          Follow this once. After pairing, Leash runs silently in the background every time you open your laptop and stays accessible from your Windows system tray.
        </p>
      </section>

      <div className="space-y-6">
        {/* Step 1 */}
        <div className="leash-card p-6 space-y-4">
          <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 01 · DOWNLOAD</div>
          <h2 className="text-lg font-semibold text-[#141413]">Download the Windows installer &amp; Android APK</h2>
          <p className="text-sm text-[#5e5d59] leading-relaxed">
            Download <code className="text-[#141413]">Leash-Setup.exe</code> on your Windows 11 laptop and <code className="text-[#141413]">Leash-Android.apk</code> on your Android phone. On Android, enable <strong className="text-[#141413]">Install unknown apps</strong> when prompted.
          </p>
          <div className="flex flex-wrap gap-3">
            <a href={WINDOWS_DOWNLOAD_URL} className="leash-btn-primary">
              Download for Windows
            </a>
            <a href={ANDROID_DOWNLOAD_URL} className="leash-btn-secondary">
              Download for Android
            </a>
          </div>
        </div>

        {/* Step 2 */}
        <div className="leash-card p-6 space-y-2">
          <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 02 · INSTALL ON WINDOWS 11</div>
          <h2 className="text-lg font-semibold text-[#141413]">Run the installer &amp; click Install</h2>
          <p className="text-sm text-[#5e5d59] leading-relaxed">
            Double-click <code className="text-[#141413]">Leash-Setup.exe</code>, click <strong className="text-[#141413]">Install</strong>, and accept the Windows UAC prompt. Leash installs to <code className="text-[#141413]">C:\Program Files\Leash</code>, adds a proper <strong className="text-[#141413]">Leash</strong> entry to Windows Start Menu and Search, configures the private firewall rule, and sets up the background service. Click <strong className="text-[#141413]">Open Leash</strong> when finished.
          </p>
        </div>

        {/* Step 3 */}
        <div className="leash-card p-6 grid gap-6 md:grid-cols-[1fr_360px] items-center">
          <div className="space-y-2">
            <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 03 · TERMS, RELAY &amp; PIN</div>
            <h2 className="text-lg font-semibold text-[#141413]">Accept terms, verify Cloudflare relay &amp; set a 6-digit PIN</h2>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Accept the draft terms, then paste your Cloudflare Worker URL and <code className="text-[#141413]">RELAY_TOKEN</code>, choose a 6-digit PIN, and click <strong className="text-[#141413]">Continue</strong>. Leash verifies the relay connection before displaying your 60-second rotating QR code.
            </p>
          </div>
          <img
            src="/guide/step1-desktop-setup.png"
            alt="Leash Windows setup wizard"
            className="w-full rounded-xl border border-[#dedcd1]"
          />
        </div>

        {/* Step 4 */}
        <div className="leash-card p-6 grid gap-6 md:grid-cols-[1fr_220px] items-center">
          <div className="space-y-2">
            <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 04 · SCAN QR CODE</div>
            <h2 className="text-lg font-semibold text-[#141413]">Scan the QR code from your Android phone</h2>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Open <strong className="text-[#141413]">Leash</strong> on Android, tap <strong className="text-[#141413]">Scan laptop QR</strong>, and point your camera at the QR code shown in the Windows window. Approve the phone on Windows if prompted — your phone generates a hardware Keystore key locked to your fingerprint.
            </p>
          </div>
          <img
            src="/guide/step2-phone-welcome.png"
            alt="Leash Android QR pairing welcome screen"
            className="mx-auto w-44 rounded-2xl border border-[#dedcd1]"
          />
        </div>

        {/* Step 5 */}
        <div className="leash-card p-6 space-y-5">
          <div className="space-y-2">
            <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 05 · UNLOCK &amp; CONTROL</div>
            <h2 className="text-lg font-semibold text-[#141413]">Control power, performance, and camera anywhere</h2>
            <p className="text-sm text-[#5e5d59] leading-relaxed">
              Unlock with your fingerprint whenever you open Leash. Trigger <strong className="text-[#141413]">Lock</strong>, <strong className="text-[#141413]">Sleep</strong>, <strong className="text-[#141413]">Restart</strong>, or <strong className="text-[#141413]">Shutdown</strong>, monitor live CPU/RAM/battery, and view manual or wrong-password photos.
            </p>
          </div>
          <div className="grid gap-4 sm:grid-cols-2 max-w-md">
            <img
              src="/guide/step3-phone-home.png"
              alt="Leash Android Home screen"
              className="w-full rounded-2xl border border-[#dedcd1]"
            />
            <img
              src="/guide/step4-phone-camera.png"
              alt="Leash Android Camera screen"
              className="w-full rounded-2xl border border-[#dedcd1]"
            />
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
