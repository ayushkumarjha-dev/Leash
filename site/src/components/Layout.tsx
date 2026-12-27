import React from "react";

export type PageRoute = "/" | "/features" | "/guide" | "/download" | "/faq";

export const RELEASE_VERSION = "v2.1.0";
export const WINDOWS_DOWNLOAD_URL =
  "https://github.com/ayushkumarjha-dev/Leash/releases/download/v2.1.0/Leash-Setup.exe";
export const ANDROID_DOWNLOAD_URL =
  "https://github.com/ayushkumarjha-dev/Leash/releases/download/v2.1.0/Leash-Android.apk";
export const WINDOWS_SHA256 = "1CB188DF0AC08040956D6F94328B979393B6818AED683B9D8F130995454CC4A0";
export const ANDROID_SHA256 = "7CDF6FD434FF406DDB11E4D65566AFEEE49890ED9925C3F7AE0321397C0211EA";

export function LeashMark({ size = 28 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" fill="none" aria-hidden="true">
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

  const handleNav = (e: React.MouseEvent, to: PageRoute) => {
    e.preventDefault();
    navigate(to);
  };

  return (
    <div className="min-h-screen overflow-x-hidden bg-[#faf9f5] text-[#141413] flex flex-col">
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-lg focus:bg-[#141413] focus:px-4 focus:py-2 focus:text-xs focus:font-medium focus:text-[#faf9f5]"
      >
        Skip to content
      </a>

      <header className="sticky top-0 z-30 border-b border-[#dedcd1] bg-[#faf9f5]/95 backdrop-blur-sm">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 px-5 py-3.5">
          <a
            href="/"
            onClick={(e) => handleNav(e, "/")}
            className="flex items-center gap-2.5 cursor-pointer"
          >
            <LeashMark size={28} />
            <span className="text-sm font-semibold text-[#141413]">Leash</span>
            <span className="leash-mono-upper hidden sm:inline-flex items-center rounded-full bg-[#e8e6dc] px-2 py-0.5 text-[10px] font-medium text-[#30302e]">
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
                  className={`rounded-full px-3.5 py-1.5 text-xs font-medium transition cursor-pointer ${
                    active
                      ? "bg-[#e8e6dc] text-[#141413]"
                      : "text-[#5e5d59] hover:bg-[#f5f4ed] hover:text-[#141413]"
                  }`}
                >
                  {link.label}
                </a>
              );
            })}
          </nav>
        </div>
      </header>

      <main id="main-content" className="mx-auto w-full max-w-6xl flex-1 px-5 py-12 sm:py-16">
        {children}
      </main>

      <footer className="bg-[#141413] text-[#faf9f5]">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-5 py-8 text-xs">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="font-semibold">Leash: Laptop Control</span>
            <span className="text-[#c2c0b6]">·</span>
            <span className="text-[#c2c0b6]">{RELEASE_VERSION} · Windows 11, Android &amp; Cloudflare Workers</span>
          </div>
          <div className="flex flex-wrap items-center gap-4 text-[#c2c0b6]">
            {navLinks.map((link) => (
              <a
                key={link.to}
                href={link.to}
                onClick={(e) => handleNav(e, link.to)}
                className="hover:text-[#faf9f5] transition"
              >
                {link.label}
              </a>
            ))}
            <a
              href="https://github.com/ayushkumarjha-dev/Leash"
              target="_blank"
              rel="noreferrer"
              className="hover:text-[#faf9f5] transition"
            >
              GitHub
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}
