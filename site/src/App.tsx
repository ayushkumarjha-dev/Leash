import { useEffect, useState } from "react";
import { Layout, PageRoute } from "./components/Layout";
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

export function App() {
  const [route, setRoute] = useState<PageRoute>(() => parseRoute(window.location.pathname));

  useEffect(() => {
    const onPop = () => setRoute(parseRoute(window.location.pathname));
    window.addEventListener("popstate", onPop);
    return () => window.removeEventListener("popstate", onPop);
  }, []);

  const navigate = (to: PageRoute) => {
    if (to !== route) {
      window.history.pushState({}, "", to);
      setRoute(to);
      window.scrollTo({ top: 0, behavior: "smooth" });
    }
  };

  return (
    <Layout route={route} navigate={navigate}>
      {route === "/" && <HomePage navigate={navigate} />}
      {route === "/features" && <FeaturesPage navigate={navigate} />}
      {route === "/guide" && <GuidePage navigate={navigate} />}
      {route === "/download" && <DownloadPage />}
      {route === "/faq" && <FaqPage />}
    </Layout>
  );
}

export default App;
