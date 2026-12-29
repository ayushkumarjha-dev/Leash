import { ChevronDown } from "lucide-react";
import { useRef, useState } from "react";

const FAQS = [
  {
    q: "Why does Leash now appear in Windows Search without .exe?",
    a: "Leash-Setup.exe installs C:\\Program Files\\Leash\\Leash.exe with an embedded multi-resolution Leash icon and PE metadata, creates a Start Menu shortcut (Leash.lnk), and registers App Paths and AppUserModelId (Leash.Desktop). Typing “Leash” opens the native app directly.",
  },
  {
    q: "Can the Cloudflare relay token control my laptop?",
    a: "No. RELAY_TOKEN only authenticates the outbound WSS tunnel between your laptop and your Cloudflare Worker. Every actual command (Lock, Sleep, Restart, Shutdown, Camera) must be signed by your paired phone's Android Keystore ECDSA P-256 key (hardware-backed when supported by your device) and verified against replay nonces. In v2.1.0, relay transport uses hop-by-hop TLS (WSS) rather than app-layer end-to-end encryption (planned for v2.2), so host only your own Worker.",
  },
  {
    q: "Can I pair more than one phone or revoke my phone from the dashboard?",
    a: "No. Starting in v2.1.0, each Windows installation binds to one Android phone only — enforced directly by the backend (409 ALREADY_PAIRED on extra pairings, 403 ONE_PHONE_ONLY on revoke). To change phones, uninstall and reinstall Leash on Windows.",
  },
  {
    q: "What if I forget my 6-digit Windows PIN?",
    a: "The PIN is stored as an Argon2id hash with increasing lockout delays after 5 wrong tries (30s, 60s, 120s, 300s, 600s). There is no backdoor reset — uninstall and reinstall Leash to clear the PIN, pairing, and stored secrets.",
  },
  {
    q: "Does Leash work without internet?",
    a: "Yes. When your phone and laptop are on the same Wi-Fi network or phone hotspot, Leash discovers your laptop via mDNS and connects directly over pinned TLS port 8443 without using the Cloudflare relay.",
  },
  {
    q: "Where are captured photos stored and what happens when I delete offline?",
    a: "Captured photos are encrypted at rest with AES-256-GCM inside C:\\ProgramData\\LaptopControl\\photos\\ on your laptop and auto-pruned after your retention setting (default 14 days). Deleting a photo while offline marks it Pending delete on Android and removes it automatically when reconnected. Deletion is permanent on both devices.",
  },
  {
    q: "Does Leash pop up every time I turn on my laptop?",
    a: "No. At Windows sign-in, Leash launches silently in the background (--background) inside your system tray. It only opens a window when you open it from the Start Menu, Desktop, or tray icon.",
  },
  {
    q: "What are the current limitations?",
    a: "A sleeping or powered-off laptop cannot receive commands; Windows may block camera access and toast notifications while the lock screen or Focus Assist is active; some laptop motherboards do not expose CPU temperature sensors; relay traffic uses hop-by-hop TLS (WSS) until app-layer E2EE ships in v2.2; and the Terms text is marked DRAFT FOR REVIEW.",
  },
];

export function FaqPage() {
  const sectionRef = useRef<HTMLElement>(null);
  const [allExpanded, setAllExpanded] = useState(false);
  const [statusAnnouncement, setStatusAnnouncement] = useState("");

  const toggleAll = () => {
    const next = !allExpanded;
    sectionRef.current?.querySelectorAll<HTMLDetailsElement>("details").forEach((el) => {
      el.open = next;
    });
    setAllExpanded(next);
    setStatusAnnouncement(
      next ? `All ${FAQS.length} questions expanded.` : `All ${FAQS.length} questions collapsed.`,
    );
  };

  const syncExpanded = () => {
    const items = Array.from(
      sectionRef.current?.querySelectorAll<HTMLDetailsElement>("details") ?? [],
    );
    setAllExpanded(items.length > 0 && items.every((el) => el.open));
  };

  return (
    <div className="space-y-12">
      <div role="status" aria-live="polite" aria-atomic="true" className="sr-only">
        {statusAnnouncement}
      </div>

      <section className="hero-enter space-y-4">
        <div className="leash-mono-upper text-xs font-medium text-[#5e5d59]">SECURITY &amp; FAQ</div>
        <h1
          id="page-heading"
          tabIndex={-1}
          className="max-w-3xl text-3xl sm:text-4xl tracking-tight leading-[1.15] outline-none"
        >
          <span className="font-sans font-bold">Frequently asked questions.</span>{" "}
          <span className="font-serif font-normal">
            Security model, one-phone policy, offline behavior, and limitations.
          </span>
        </h1>
      </section>

      <section
        ref={sectionRef}
        aria-labelledby="faq-list-label"
        className="hero-enter-delay space-y-4"
      >
        <div className="flex items-center justify-between gap-2">
          <h2 id="faq-list-label" className="text-sm font-semibold text-[#5e5d59]">
            {FAQS.length} questions
          </h2>
          <button
            type="button"
            onClick={toggleAll}
            className="leash-btn-secondary !min-h-[34px] text-xs cursor-pointer"
          >
            {allExpanded ? "Collapse all" : "Expand all"}
          </button>
        </div>

        <div className="divide-y divide-[#dedcd1] border-t border-b border-[#dedcd1]">
          {FAQS.map((item) => (
            <details key={item.q} className="leash-accordion-item" onToggle={syncExpanded}>
              <summary className="py-5 text-sm font-semibold text-[#141413]">
                <ChevronDown
                  className="leash-accordion-chevron text-[#5e5d59]"
                  aria-hidden="true"
                  focusable="false"
                />
                <span>{item.q}</span>
              </summary>
              <p className="leash-wrap-anywhere pb-5 pl-6 text-sm text-[#5e5d59] leading-relaxed max-w-3xl">
                {item.a}
              </p>
            </details>
          ))}
        </div>
      </section>
    </div>
  );
}
