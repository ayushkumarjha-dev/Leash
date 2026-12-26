export function FaqPage() {
  const faqs = [
    {
      q: "Can the Cloudflare relay token control my laptop?",
      a: "No. RELAY_TOKEN only authenticates the outbound WebSocket tunnel between your laptop and your Cloudflare Worker. Every actual command (Lock, Sleep, Restart, Shutdown, Camera) must be signed by your paired phone's Android Keystore ECDSA P-256 key and verified against replay nonces.",
    },
    {
      q: "Does Leash work without internet?",
      a: "Yes. When your phone and laptop are on the same Wi-Fi network or phone hotspot, Leash discovers your laptop via mDNS and connects directly over pinned TLS without using the Cloudflare relay.",
    },
    {
      q: "Does Leash pop up on screen every time I open my laptop?",
      a: "No. At Windows sign-in, Leash starts silently in the background (--background) inside your system tray. It only opens a window when you click the tray icon.",
    },
    {
      q: "Where are captured photos stored?",
      a: "All photos are encrypted at rest with AES-256-GCM inside C:\\ProgramData\\LaptopControl\\photos\\ on your laptop and auto-pruned after your retention setting (default 14 days). On Android, photos stay in RAM while viewing and are only saved to Pictures/LaptopControl if you tap Save.",
    },
    {
      q: "What happens if I lose my phone?",
      a: "Open Leash from your Windows system tray, go to Devices (or Paired phones), and click Revoke. That phone's public key is invalidated immediately.",
    },
    {
      q: "What are the current limitations?",
      a: "A sleeping or powered-off laptop cannot receive commands; Windows may block camera access while the lock screen is active; and some laptop motherboards do not expose CPU temperature sensors.",
    },
  ];

  return (
    <div className="space-y-12">
      <section className="space-y-4">
        <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">SECURITY &amp; FAQ</div>
        <h1 className="max-w-3xl text-3xl sm:text-4xl tracking-tight leading-[1.15]">
          <span className="font-sans font-bold">Frequently asked questions.</span>{" "}
          <span className="font-serif font-normal">
            Security model, offline behavior, and known limitations.
          </span>
        </h1>
      </section>

      <div className="divide-y divide-[#dedcd1] border-t border-b border-[#dedcd1]">
        {faqs.map((item) => (
          <div key={item.q} className="py-6 grid gap-3 md:grid-cols-[300px_1fr]">
            <h2 className="text-sm font-semibold text-[#141413]">{item.q}</h2>
            <p className="text-sm text-[#5e5d59] leading-relaxed">{item.a}</p>
          </div>
        ))}
      </div>
    </div>
  );
}
