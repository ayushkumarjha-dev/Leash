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
              { href: "#how-it-works", label: "How it works", active: false },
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

        {/* Three numbered steps */}
        <section id="how-it-works" className="space-y-6">
          <h2 className="text-2xl tracking-tight">
            <span className="font-sans font-bold">How it works.</span>{" "}
            <span className="font-serif font-normal">Pair once in under two minutes.</span>
          </h2>

          <div className="grid gap-6 md:grid-cols-3">
            {[
              {
                num: "01",
                title: "Install on Windows 11",
                body: "Run the Leash installer to start the 24/7 Rust background service and desktop app.",
              },
              {
                num: "02",
                title: "Enter relay details",
                body: "Connect your Cloudflare Worker relay URL and token, or choose local network only.",
              },
              {
                num: "03",
                title: "Scan the QR code",
                body: "Scan the 2-minute pairing code from Leash on Android and approve your phone.",
              },
            ].map((step) => (
              <div key={step.num} className="leash-card p-6 space-y-2">
                <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">STEP {step.num}</div>
                <h3 className="text-base font-semibold text-[#141413]">{step.title}</h3>
                <p className="text-sm text-[#5e5d59] leading-relaxed">{step.body}</p>
              </div>
            ))}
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
