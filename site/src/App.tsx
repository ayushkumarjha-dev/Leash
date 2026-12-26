import {
  Activity,
  Camera,
  CheckCircle2,
  Download,
  Fingerprint,
  Monitor,
  Power,
  Smartphone,
} from "lucide-react";

const WINDOWS_SHA256 = "FB0E08D8B55EA50A5B129D3698E04A822F079E53BFC7A0A6E29D18FBB7179DD2";
const ANDROID_SHA256 = "D57B6D6F0062C2F666806D2CADB3BD85E5B59ECB5C59049E19CE2F5D437E345B";

export function App() {
  return (
    <div className="min-h-screen overflow-x-hidden bg-[#faf9f5] text-[#141413] flex flex-col">
      {/* Header with logo and pills */}
      <header className="border-b border-[#dedcd1] bg-[#faf9f5]">
        <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-4 px-5 py-4">
          <a href="#top" className="flex items-center gap-2.5">
            <svg width="28" height="28" viewBox="0 0 64 64" fill="none" aria-hidden="true">
              <rect width="64" height="64" rx="14" fill="#141413" />
              <path d="M21 18V42C21 44.2091 22.7909 46 25 46H43" stroke="#FAF9F5" strokeWidth="5.5" strokeLinecap="round" strokeLinejoin="round" />
              <circle cx="43" cy="22" r="4.5" stroke="#FAF9F5" strokeWidth="3.5" />
              <path d="M21 30C28 30 33 26 39 23.5" stroke="#FAF9F5" strokeWidth="3" strokeLinecap="round" opacity="0.65" />
            </svg>
            <span className="text-sm font-semibold text-[#141413]">Leash</span>
          </a>

          <nav aria-label="Primary" className="flex flex-wrap items-center gap-1.5">
            {[
              { href: "#features", label: "Features", active: true },
              { href: "#guide", label: "Setup guide", active: false },
              { href: "#download", label: "Download", active: false },
              { href: "#faq", label: "FAQ", active: false },
            ].map((link) => (
              <a
                key={link.href}
                href={link.href}
                className={`rounded-full px-3.5 py-1.5 text-xs font-medium transition ${
                  link.active
                    ? "bg-[#e8e6dc] text-[#141413]"
                    : "text-[#5e5d59] hover:bg-[#f5f4ed] hover:text-[#141413]"
                }`}
              >
                {link.label}
              </a>
            ))}
          </nav>
        </div>
      </header>

      <main id="top" className="mx-auto w-full max-w-5xl flex-1 px-5 py-16 space-y-20">
        {/* Hero */}
        <section className="space-y-6">
          <div className="inline-flex items-center gap-1.5 rounded-full bg-[#e8e6dc] px-3 py-1 text-xs font-medium text-[#141413]">
            <CheckCircle2 className="h-3.5 w-3.5" />
            Cloudflare Relay &amp; Local Wi-Fi
          </div>

          <h1 className="max-w-3xl text-2xl sm:text-5xl tracking-tight leading-[1.2] text-[#141413]">
            <span className="font-sans font-bold">Your laptop, in your hand.</span>{" "}
            <span className="font-serif font-normal">
              Lock, monitor, and capture security snapshots on Windows 11 from your Android phone.
            </span>
          </h1>

          <div className="flex flex-wrap gap-3 pt-2">
            <a
              href="https://github.com/ayushkumarjha-dev/Leash/releases/latest/download/laptopcontrol-installer.exe"
              className="leash-btn-primary w-full sm:w-auto"
            >
              <Monitor className="h-4 w-4" />
              Download for Windows
            </a>
            <a
              href="https://github.com/ayushkumarjha-dev/Leash/releases/latest/download/app-debug.apk"
              className="leash-btn-secondary w-full sm:w-auto"
            >
              <Smartphone className="h-4 w-4" />
              Download for Android
            </a>
          </div>
        </section>

        {/* Four ruled feature columns */}
        <section id="features" className="space-y-6">
          <h2 className="text-2xl tracking-tight">
            <span className="font-sans font-bold">Built for control.</span>{" "}
            <span className="font-serif font-normal">Every action is signed by your phone.</span>
          </h2>

          <div className="grid gap-8 sm:grid-cols-2 lg:grid-cols-4">
            {[
              {
                icon: <Power className="h-4 w-4 text-[#141413]" />,
                title: "Power controls",
                body: "Instant Lock and Sleep, plus press-and-hold Restart, Shutdown, and Timer.",
              },
              {
                icon: <Activity className="h-4 w-4 text-[#141413]" />,
                title: "Performance",
                body: "Live CPU, RAM, battery, and temperature cards with 1, 5, and 15 minute charts.",
              },
              {
                icon: <Camera className="h-4 w-4 text-[#141413]" />,
                title: "Camera & alerts",
                body: "Manual webcam capture and automatic wrong-password snapshots with Windows notice.",
              },
              {
                icon: <Fingerprint className="h-4 w-4 text-[#141413]" />,
                title: "Fingerprint security",
                body: "Android Keystore ECDSA P-256 signing gated by biometric unlock and replay protection.",
              },
            ].map((item) => (
              <div key={item.title} className="border-t border-[#dedcd1] pt-4 space-y-2">
                <div className="flex items-center gap-2">
                  {item.icon}
                  <h3 className="text-sm font-semibold text-[#141413]">{item.title}</h3>
                </div>
                <p className="text-sm text-[#5e5d59] leading-relaxed">{item.body}</p>
              </div>
            ))}
          </div>
        </section>

        {/* Step-by-step Setup Guide with Screenshots */}
        <section id="guide" className="space-y-8">
          <div className="space-y-2">
            <h2 className="text-2xl tracking-tight">
              <span className="font-sans font-bold">Setup guide.</span>{" "}
              <span className="font-serif font-normal">From download to connected in 5 simple steps.</span>
            </h2>
            <p className="text-sm text-[#5e5d59]">
              Follow these steps once — after pairing, your laptop runs quietly in the background every time you turn it on.
            </p>
          </div>

          <div className="space-y-6">
            {/* Step 1 */}
            <div className="leash-card p-6 space-y-2">
              <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 01 · DOWNLOAD</div>
              <h3 className="text-base font-semibold text-[#141413]">Download the Windows installer &amp; Android APK</h3>
              <p className="text-sm text-[#5e5d59] leading-relaxed">
                On your Windows 11 laptop, click <strong className="text-[#141413]">Download for Windows</strong> (<code className="text-[#141413]">laptopcontrol-installer.exe</code>). On your Android phone, click <strong className="text-[#141413]">Download for Android</strong> (<code className="text-[#141413]">app-debug.apk</code>) and allow &ldquo;Install unknown apps&rdquo; if prompted.
              </p>
            </div>

            {/* Step 2 */}
            <div className="leash-card p-6 space-y-2">
              <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 02 · INSTALL ON WINDOWS 11</div>
              <h3 className="text-base font-semibold text-[#141413]">Run the installer &amp; click Install 24/7</h3>
              <p className="text-sm text-[#5e5d59] leading-relaxed">
                Open <code className="text-[#141413]">laptopcontrol-installer.exe</code>, click <strong className="text-[#141413]">Install 24/7</strong>, and accept the Windows UAC prompt. Leash installs its background service, adds a private firewall rule, and starts silently in your system tray when Windows boots.
              </p>
            </div>

            {/* Step 3 */}
            <div className="leash-card p-6 grid gap-6 md:grid-cols-[1fr_340px] items-center">
              <div className="space-y-2">
                <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 03 · CONNECT RELAY OR WI-FI</div>
                <h3 className="text-base font-semibold text-[#141413]">Enter your Cloudflare Relay (or use local Wi-Fi)</h3>
                <p className="text-sm text-[#5e5d59] leading-relaxed">
                  Click the Leash icon in your Windows system tray. Paste your Cloudflare Worker URL and <code className="text-[#141413]">RELAY_TOKEN</code>, then click <strong className="text-[#141413]">Connect</strong> — or choose <strong className="text-[#141413]">Use local network only</strong> if you only control your laptop on the same Wi-Fi or hotspot.
                </p>
              </div>
              <img
                src="/guide/step1-desktop-setup.png"
                alt="Leash Windows setup wizard showing Cloudflare relay details"
                className="w-full rounded-xl border border-[#dedcd1]"
                loading="lazy"
              />
            </div>

            {/* Step 4 */}
            <div className="leash-card p-6 grid gap-6 md:grid-cols-[1fr_220px] items-center">
              <div className="space-y-2">
                <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 04 · SCAN QR CODE</div>
                <h3 className="text-base font-semibold text-[#141413]">Pair your Android phone in one scan</h3>
                <p className="text-sm text-[#5e5d59] leading-relaxed">
                  Open <strong className="text-[#141413]">Leash</strong> on Android, tap <strong className="text-[#141413]">Scan laptop QR</strong>, and point your camera at the QR code shown on Windows. Approve the phone on your laptop if prompted — your phone generates a hardware Keystore key locked to your fingerprint.
                </p>
              </div>
              <img
                src="/guide/step2-phone-welcome.png"
                alt="Leash Android welcome and QR pairing screen"
                className="mx-auto w-44 rounded-2xl border border-[#dedcd1]"
                loading="lazy"
              />
            </div>

            {/* Step 5 */}
            <div className="leash-card p-6 space-y-5">
              <div className="space-y-2">
                <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP 05 · CONTROL ANYWHERE</div>
                <h3 className="text-base font-semibold text-[#141413]">Unlock with fingerprint &amp; manage your laptop</h3>
                <p className="text-sm text-[#5e5d59] leading-relaxed">
                  Every time you open Leash on Android, unlock with your fingerprint. View live CPU, RAM, and battery, trigger <strong className="text-[#141413]">Lock</strong>, <strong className="text-[#141413]">Sleep</strong>, <strong className="text-[#141413]">Restart</strong>, or <strong className="text-[#141413]">Shutdown</strong>, and capture or review webcam photos.
                </p>
              </div>
              <div className="grid gap-4 sm:grid-cols-2 max-w-md">
                <img
                  src="/guide/step3-phone-home.png"
                  alt="Leash Android Home screen with live telemetry and power controls"
                  className="w-full rounded-2xl border border-[#dedcd1]"
                  loading="lazy"
                />
                <img
                  src="/guide/step4-phone-camera.png"
                  alt="Leash Android Camera screen with manual and wrong-password photos"
                  className="w-full rounded-2xl border border-[#dedcd1]"
                  loading="lazy"
                />
              </div>
            </div>
          </div>
        </section>

        {/* Download details */}
        <section id="download" className="space-y-6">
          <h2 className="text-2xl tracking-tight">
            <span className="font-sans font-bold">Download.</span>{" "}
            <span className="font-serif font-normal">Verify every build with SHA-256.</span>
          </h2>

          <div className="grid gap-6 md:grid-cols-2">
            <div className="leash-card p-6 space-y-4">
              <div className="flex items-center justify-between">
                <div>
                  <h3 className="text-base font-semibold text-[#141413]">Leash for Windows 11</h3>
                  <p className="text-xs text-[#5e5d59]">v2.0.0 · 20.96 MB · Windows 11 x64</p>
                </div>
                <Monitor className="h-5 w-5 text-[#30302e]" />
              </div>
              <div className="leash-mono-upper border-t border-[#dedcd1] pt-3 text-[11px] text-[#5e5d59] break-all">
                SHA-256: {WINDOWS_SHA256}
              </div>
              <a
                href="https://github.com/ayushkumarjha-dev/Leash/releases/latest/download/laptopcontrol-installer.exe"
                className="leash-btn-primary w-full"
              >
                <Download className="h-4 w-4" />
                Download for Windows
              </a>
            </div>

            <div className="leash-card p-6 space-y-4">
              <div className="flex items-center justify-between">
                <div>
                  <h3 className="text-base font-semibold text-[#141413]">Leash for Android</h3>
                  <p className="text-xs text-[#5e5d59]">v2.0.0 · 40.97 MB · Android 9+ with Biometrics</p>
                </div>
                <Smartphone className="h-5 w-5 text-[#30302e]" />
              </div>
              <div className="leash-mono-upper border-t border-[#dedcd1] pt-3 text-[11px] text-[#5e5d59] break-all">
                SHA-256: {ANDROID_SHA256}
              </div>
              <a
                href="https://github.com/ayushkumarjha-dev/Leash/releases/latest/download/app-debug.apk"
                className="leash-btn-secondary w-full"
              >
                <Download className="h-4 w-4" />
                Download for Android
              </a>
            </div>
          </div>
        </section>

        {/* FAQ */}
        <section id="faq" className="space-y-6">
          <h2 className="text-2xl tracking-tight">
            <span className="font-sans font-bold">FAQ.</span>{" "}
            <span className="font-serif font-normal">Security and connection details.</span>
          </h2>

          <div className="divide-y divide-[#dedcd1] border-t border-b border-[#dedcd1]">
            {[
              {
                q: "Can the Cloudflare relay token control my laptop?",
                a: "No. Every command must be signed by your paired phone's Android Keystore ECDSA P-256 key, checked against replay nonces, and encrypted end to end.",
              },
              {
                q: "Does Leash work without internet?",
                a: "Yes. When your phone and laptop share local Wi-Fi or a hotspot, Leash connects directly over pinned TLS without using the relay.",
              },
              {
                q: "Where are wrong-password photos stored?",
                a: "Photos are encrypted at rest with AES-256-GCM on your laptop and always show a visible Windows notice when captured.",
              },
            ].map((item) => (
              <div key={item.q} className="py-5 grid gap-2 md:grid-cols-[280px_1fr]">
                <h3 className="text-sm font-semibold text-[#141413]">{item.q}</h3>
                <p className="text-sm text-[#5e5d59] leading-relaxed">{item.a}</p>
              </div>
            ))}
          </div>
        </section>
      </main>

      {/* Ink footer */}
      <footer className="bg-[#141413] text-[#faf9f5]">
        <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-4 px-5 py-8 text-xs">
          <div className="flex items-center gap-2">
            <span className="font-semibold">Leash: Laptop Control</span>
            <span className="text-[#c2c0b6]">·</span>
            <span className="text-[#c2c0b6]">Windows 11, Android, Cloudflare Workers</span>
          </div>
          <span className="leash-mono-upper text-[11px] text-[#c2c0b6]">END-TO-END SIGNED</span>
        </div>
      </footer>
    </div>
  );
}

export default App;
