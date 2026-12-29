import { useEffect, useRef, useState } from "react";
import { Layout, PageRoute, ROUTE_TITLES } from "./components/Layout";
import { DownloadPage } from "./pages/DownloadPage";
import { FaqPage } from "./pages/FaqPage";
import { FeaturesPage } from "./pages/FeaturesPage";
import { GuidePage } from "./pages/GuidePage";
import { HomePage } from "./pages/HomePage";

function parseRoute(pathname: string): PageRoute {
  const clean = pathname.replace(/\/+$/, "") || "/";
  if (clean === "/features") return "/features";
  if (clean === "/guide") return "/guide";
  if (clean === "/download") return "/download";
  if (clean === "/faq") return "/faq";
  return "/";
}

function focusPageHeading() {
  window.requestAnimationFrame(() => {
    document.getElementById("page-heading")?.focus();
  });
}

export function App() {
  const [route, setRoute] = useState<PageRoute>(() => parseRoute(window.location.pathname));
  const [announcement, setAnnouncement] = useState("");
  const hasMountedRef = useRef(false);

  // Sync per-route document.title and announce route changes to screen readers
  useEffect(() => {
    const title = ROUTE_TITLES[route];
    document.title = title;
    if (!hasMountedRef.current) {
      hasMountedRef.current = true;
      return;
    }
    setAnnouncement(`Navigated to ${title}`);
  }, [route]);

  useEffect(() => {
    const onPop = () => {
      setRoute(parseRoute(window.location.pathname));
      focusPageHeading();
    };
    window.addEventListener("popstate", onPop);
    return () => window.removeEventListener("popstate", onPop);
  }, []);

  // Fallback for scroll-reveal when scroll-driven animations aren't supported
  useEffect(() => {
    const supportsNative =
      typeof CSS !== "undefined" &&
      CSS.supports("(animation-timeline: view()) and (animation-range: entry)");
    const prefersMotion = window.matchMedia("(prefers-reduced-motion: no-preference)").matches;
    if (supportsNative || !prefersMotion) return;

    const elements = Array.from(document.querySelectorAll<HTMLElement>(".scroll-reveal"));
    elements.forEach((el) => el.classList.add("scroll-reveal-pending"));

    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add("scroll-reveal-visible");
            entry.target.classList.remove("scroll-reveal-pending");
            observer.unobserve(entry.target);
          }
        }
      },
      { threshold: 0 },
    );

    elements.forEach((el) => observer.observe(el));
    return () => observer.disconnect();
  }, [route]);

  const navigate = (to: PageRoute) => {
    if (to === route) return;

    const applyUpdate = () => {
      window.history.pushState({}, "", to);
      setRoute(to);
      window.scrollTo({ top: 0, behavior: "auto" });
    };

    const docWithVT = document as Document & {
      startViewTransition?: (cb: () => void) => { finished: Promise<void> };
    };

    if (
      docWithVT.startViewTransition &&
      window.matchMedia("(prefers-reduced-motion: no-preference)").matches
    ) {
      const vt = docWithVT.startViewTransition(() => applyUpdate());
      vt.finished.finally(focusPageHeading);
    } else {
      applyUpdate();
      focusPageHeading();
    }
  };

  return (
    <Layout route={route} navigate={navigate}>
      <div role="status" aria-live="polite" aria-atomic="true" className="sr-only">
        {announcement}
      </div>
      {route === "/" && <HomePage navigate={navigate} />}
      {route === "/features" && <FeaturesPage navigate={navigate} />}
      {route === "/guide" && <GuidePage navigate={navigate} />}
      {route === "/download" && <DownloadPage />}
      {route === "/faq" && <FaqPage />}
    </Layout>
  );
}

export default App;
