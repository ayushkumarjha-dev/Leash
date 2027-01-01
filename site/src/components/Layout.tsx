import React from "react";
import type { LightboxImage } from "./ImageLightbox";

export type PageRoute = "/" | "/features" | "/guide" | "/download" | "/faq";

export const RELEASE_VERSION = "v2.2.0";
export const WINDOWS_DOWNLOAD_URL =
  "https://github.com/ayushkumarjha-dev/Leash/releases/download/v2.2.0/Leash-Setup.exe";
export const ANDROID_DOWNLOAD_URL =
  "https://github.com/ayushkumarjha-dev/Leash/releases/download/v2.2.0/Leash-Android.apk";
export const WINDOWS_SIZE = "25.54 MB";
export const ANDROID_SIZE = "24.51 MB";
export const WINDOWS_SHA256 = "81FFB42D2298EF7E7B091EDF1A745BAD8C37607A6EF39FA1AFBCD9D451092D8F";
export const ANDROID_SHA256 = "3341954AEE03A81A5B588A1456B3936BBAEC5096535389B02C87E99ED676C171";

export const ROUTE_TITLES: Record<PageRoute, string> = {
  "/": "Leash: Laptop Control — Your laptop, in your hand.",
  "/features": "Features & Security — Leash: Laptop Control",
  "/guide": "Setup Guide — Leash: Laptop Control",
  "/download": "Download & SHA-256 — Leash: Laptop Control",
  "/faq": "Security & FAQ — Leash: Laptop Control",
};

export const RELEASE_SCREENSHOTS = {
  terms: {
    src: "/releases/win-terms.png",
    title: "Draft Terms & conditions (Step 1 of 3)",
    caption:
      "Scrollable owner-only use, remote power, and performance data notice marked DRAFT FOR REVIEW before Continue unlocks.",
    alt: "Leash v2.1.0 Windows desktop app, Step 1 of 3: Terms & conditions screen with DRAFT FOR REVIEW badge, Service running pill, scrollable owner-only use, remote power control, and performance data clauses, unchecked 'I accept these terms and confirm I own this laptop' checkbox, and disabled Continue button.",
    width: 1218,
    height: 872,
  } satisfies LightboxImage,
  cloudPin: {
    src: "/releases/win-cloud-pin.png",
    title: "Cloudflare relay & 6-digit PIN (Step 2 of 3)",
    caption:
      "Verifies your Worker URL and RELAY_TOKEN live before saving your Argon2id PIN (shown with placeholder values).",
    alt: "Leash v2.1.0 Windows desktop app, Step 2 of 3: Connect & protect screen showing Service running pill, Cloudflare Relay URL placeholder, Relay token field with Show button, 6-digit PIN placeholder (000000) and Confirm PIN fields with Show buttons, and disabled Continue button at the bottom.",
    width: 1218,
    height: 872,
  } satisfies LightboxImage,
  installer: {
    src: "/releases/win-installer.png",
    title: "Already installed / Uninstall dialog (Leash-Setup.exe)",
    caption:
      "When Leash is already installed, running Leash-Setup.exe offers a single Uninstall action that removes the service, pairing, PIN, token, certificates, and stored photos.",
    alt: "Leash Installer v2.1.0 dialog reading 'Already installed. Leash is on this laptop.' with a note explaining that uninstalling removes the background service, paired phone, PIN, relay token, certificates, and all captured photos stored on this laptop, and a full-width red Uninstall button.",
    width: 668,
    height: 748,
  } satisfies LightboxImage,
} as const;

export function isModifiedClick(e: React.MouseEvent): boolean {
  return e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey;
}

export function LeashMark({ size = 28 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      aria-hidden="true"
      focusable="false"
    >
      <rect width="64" height="64" rx="14" fill="#141413" />
      <path
        d="M21 18V42C21 44.2091 22.7909 46 25 46H43"
        stroke="#FAF9F5"
        strokeWidth="5.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <circle cx="43" cy="22" r="4.5" stroke="#FAF9F5" strokeWidth="3.5" />
      <path
        d="M21 30C28 30 33 26 39 23.5"
        stroke="#FAF9F5"
        strokeWidth="3"
        strokeLinecap="round"
        opacity="0.65"
      />
    </svg>
  );
}

export function Layout({
  route,
  navigate,
  children,
}: {
  route: PageRoute;
  navigate: (to: PageRoute) => void;
  children: React.ReactNode;
}) {
  const navLinks: { to: PageRoute; label: string }[] = [
    { to: "/", label: "Home" },
    { to: "/features", label: "Features" },
    { to: "/guide", label: "Setup guide" },
    { to: "/download", label: "Download" },
    { to: "/faq", label: "FAQ" },
  ];

  const handleNav = (e: React.MouseEvent<HTMLAnchorElement>, to: PageRoute) => {
    if (isModifiedClick(e)) return;
    e.preventDefault();
    navigate(to);
  };

  return (
    <div className="min-h-screen overflow-x-clip bg-[#faf9f5] text-[#141413] flex flex-col">
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-lg focus:bg-[#141413] focus:px-4 focus:py-2 focus:text-xs focus:font-medium focus:text-[#faf9f5]"
      >
        Skip to content
      </a>

      <header className="leash-header border-b border-[#dedcd1] bg-[#faf9f5]/95 backdrop-blur-sm">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 px-5 py-3.5">
          <a
            href="/"
            onClick={(e) => handleNav(e, "/")}
            className="flex min-h-[28px] items-center gap-2.5 cursor-pointer"
          >
            <LeashMark size={28} />
            <span className="text-sm font-semibold text-[#141413]">Leash</span>
            <span className="leash-mono-upper hidden sm:inline-flex items-center rounded-full bg-[#e8e6dc] px-2.5 py-0.5 text-xs font-medium text-[#30302e]">
              {RELEASE_VERSION}
            </span>
          </a>

          <nav aria-label="Primary" className="flex flex-wrap items-center gap-1">
            {navLinks.map((link) => {
              const active = route === link.to;
              return (
                <a
                  key={link.to}
                  href={link.to}
                  onClick={(e) => handleNav(e, link.to)}
                  aria-current={active ? "page" : undefined}
                  className={`inline-flex min-h-[24px] items-center rounded-full px-3.5 py-1.5 text-xs transition cursor-pointer ${
                    active
                      ? "border border-[#7a7970] bg-[#e8e6dc] font-semibold text-[#141413] underline decoration-2 underline-offset-4"
                      : "border border-transparent font-medium text-[#5e5d59] hover:border-[#7a7970] hover:bg-[#f5f4ed] hover:text-[#141413]"
                  }`}
                >
                  {link.label}
                </a>
              );
            })}
          </nav>
        </div>
      </header>

      <main
        id="main-content"
        tabIndex={-1}
        className="mx-auto w-full max-w-6xl flex-1 px-5 py-12 sm:py-16 focus:outline-none"
      >
        {children}
      </main>

      <footer className="bg-[#141413] text-[#faf9f5]">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-5 py-8 text-xs">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="font-semibold">Leash: Laptop Control</span>
            <span className="text-[#c2c0b6]" aria-hidden="true">
              ·
            </span>
            <span className="text-[#c2c0b6]">
              {RELEASE_VERSION} · Windows 11, Android &amp; Cloudflare Workers
            </span>
          </div>
          <nav aria-label="Footer" className="flex flex-wrap items-center gap-4 text-[#c2c0b6]">
            {navLinks.map((link) => {
              const active = route === link.to;
              return (
                <a
                  key={link.to}
                  href={link.to}
                  onClick={(e) => handleNav(e, link.to)}
                  aria-current={active ? "page" : undefined}
                  className={`inline-flex min-h-[24px] items-center py-1 transition ${
                    active
                      ? "font-semibold text-[#faf9f5] underline decoration-2 underline-offset-4"
                      : "hover:text-[#faf9f5]"
                  }`}
                >
                  {link.label}
                </a>
              );
            })}
            <a
              href="https://github.com/ayushkumarjha-dev/Leash"
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex min-h-[24px] items-center py-1 hover:text-[#faf9f5] transition"
            >
              GitHub
              <span className="sr-only"> (opens in a new tab)</span>
            </a>
          </nav>
        </div>
      </footer>
    </div>
  );
}
