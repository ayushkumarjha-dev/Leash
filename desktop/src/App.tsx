import { useCallback, useEffect, useState } from "react";
import { SetupWizard } from "./components/SetupWizard";
import { Dashboard } from "./components/Dashboard";
import { fetchState, HelperStateDto, isTauriRuntime } from "./api/backend";

export function App() {
  const params = new URLSearchParams(window.location.search);
  const screenParam = params.get("screen");
  const initialView: "wizard" | "dashboard" =
    screenParam === "dashboard" ? "dashboard" : isTauriRuntime() ? "dashboard" : "wizard";
  const initialStage =
    screenParam === "connecting" || screenParam === "qr" ? screenParam : "cloud";

  const [view, setView] = useState<"wizard" | "dashboard">(initialView);
  const [liveState, setLiveState] = useState<HelperStateDto | null>(null);
  const [serviceError, setServiceError] = useState<string | null>(null);
  const [autoRouted, setAutoRouted] = useState(false);

  const poll = useCallback(async () => {
    try {
      const s = await fetchState();
      setLiveState(s);
      setServiceError(null);
      if (isTauriRuntime() && !autoRouted && !screenParam) {
        setAutoRouted(true);
        if (!s.relay_url && s.paired_devices.length === 0) {
          setView("wizard");
        } else {
          setView("dashboard");
        }
      }
    } catch (err) {
      setServiceError(err instanceof Error ? err.message : String(err));
    }
  }, [autoRouted, screenParam]);

  useEffect(() => {
    poll();
    const id = setInterval(poll, 2000);
    return () => clearInterval(id);
  }, [poll]);

  return (
    <div className="min-h-screen w-full bg-[#faf9f5] text-[#141413] p-6 flex flex-col">
      <header className="mx-auto mb-6 flex w-full max-w-5xl items-center justify-between border-b border-[#dedcd1] pb-4">
        <div className="flex items-center gap-2.5">
          <svg width="28" height="28" viewBox="0 0 64 64" fill="none" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#141413" />
            <path d="M21 18V42C21 44.2091 22.7909 46 25 46H43" stroke="#FAF9F5" strokeWidth="5.5" strokeLinecap="round" strokeLinejoin="round" />
            <circle cx="43" cy="22" r="4.5" stroke="#FAF9F5" strokeWidth="3.5" />
            <path d="M21 30C28 30 33 26 39 23.5" stroke="#FAF9F5" strokeWidth="3" strokeLinecap="round" opacity="0.65" />
          </svg>
          <span className="text-sm font-semibold text-[#141413]">Leash: Laptop Control</span>
        </div>
        <div className="flex gap-1.5">
          <button
            type="button"
            onClick={() => setView("wizard")}
            className={`rounded-full px-3.5 py-1.5 text-xs font-medium cursor-pointer ${
              view === "wizard" ? "bg-[#e8e6dc] text-[#141413]" : "text-[#5e5d59] hover:text-[#141413]"
            }`}
          >
            Setup Wizard
          </button>
          <button
            type="button"
            onClick={() => setView("dashboard")}
            className={`rounded-full px-3.5 py-1.5 text-xs font-medium cursor-pointer ${
              view === "dashboard" ? "bg-[#e8e6dc] text-[#141413]" : "text-[#5e5d59] hover:text-[#141413]"
            }`}
          >
            Dashboard
          </button>
        </div>
      </header>

      <main className="mx-auto w-full max-w-5xl flex-1">
        {view === "wizard" ? (
          <SetupWizard
            liveState={liveState}
            onStateUpdate={setLiveState}
            initialStage={initialStage}
            onComplete={() => setView("dashboard")}
          />
        ) : (
          <Dashboard
            liveState={liveState}
            serviceError={serviceError}
            onStateUpdate={setLiveState}
            onRetry={poll}
            onOpenWizard={() => setView("wizard")}
          />
        )}
      </main>
    </div>
  );
}

export default App;
