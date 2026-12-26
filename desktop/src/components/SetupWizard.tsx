import { useEffect, useState } from "react";
import {
  AlertTriangle,
  Check,
  Clock,
  CloudOff,
  Eye,
  EyeOff,
  Loader2,
  RefreshCw,
  Wifi,
} from "lucide-react";
import { QRCodeSVG } from "qrcode.react";
import { EditorialHeading, OatCard, StatusPill } from "./GlassUi";
import {
  HelperStateDto,
  isTauriRuntime,
  refreshQr,
  saveRelay,
} from "../api/backend";
import { MOCK_QR_PAYLOAD } from "../mock/mockData";

type WizardStage = "cloud" | "connecting" | "qr" | "expired" | "offline";

export function SetupWizard({
  liveState,
  onStateUpdate,
  onComplete,
  initialStage = "cloud",
}: {
  liveState: HelperStateDto | null;
  onStateUpdate: (s: HelperStateDto) => void;
  onComplete: (mode: "cloud" | "local") => void;
  initialStage?: WizardStage;
}) {
  const [stage, setStage] = useState<WizardStage>(initialStage);
  const [relayUrl, setRelayUrl] = useState(
    liveState?.relay_url || "https://leash-relay.example.workers.dev",
  );
  const [relayToken, setRelayToken] = useState("");
  const [showToken, setShowToken] = useState(false);
  const [touchedUrl, setTouchedUrl] = useState(false);
  const [touchedToken, setTouchedToken] = useState(false);

  const [connectStep, setConnectStep] = useState(0);
  const [failedStep, setFailedStep] = useState<number | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [countdown, setCountdown] = useState(119);
  const qrPayload = liveState?.qr_payload || MOCK_QR_PAYLOAD;

  const urlValid = /^https:\/\/[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}/.test(relayUrl.trim());
  const tokenValid = relayToken.trim().length >= 8;
  const canConnect = urlValid && tokenValid;

  const activePill = stage === "cloud" ? 0 : stage === "connecting" ? 1 : 2;

  useEffect(() => {
    if (stage !== "qr" || !liveState?.qr_expires_at) return;
    const sync = () => {
      const rem = Math.max(0, liveState.qr_expires_at - Math.floor(Date.now() / 1000));
      setCountdown(rem);
      if (rem === 0 && isTauriRuntime()) {
        setStage("expired");
      }
    };
    sync();
    const timer = setInterval(sync, 1000);
    return () => clearInterval(timer);
  }, [stage, liveState?.qr_expires_at]);

  const handleConnect = async () => {
    setStage("connecting");
    setFailedStep(null);
    setErrorMsg(null);
    setConnectStep(0);
    try {
      setConnectStep(1);
      const updated = await saveRelay(relayUrl.trim(), relayToken.trim());
      onStateUpdate(updated);
      setConnectStep(2);
      setTimeout(() => setStage("qr"), 450);
    } catch (err) {
      setFailedStep(1);
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  const handleLocalOnly = async () => {
    if (isTauriRuntime()) {
      try {
        const updated = await saveRelay("", "");
        onStateUpdate(updated);
      } catch {
        // Proceed to QR even if relay was already empty
      }
    }
    setStage("qr");
  };

  const handleRefresh = async () => {
    try {
      const updated = await refreshQr();
      onStateUpdate(updated);
      setStage("qr");
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  const mins = String(Math.floor(countdown / 60)).padStart(2, "0");
  const secs = String(countdown % 60).padStart(2, "0");

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-6 py-4">
      <div className="flex flex-wrap items-center gap-2">
        {["1 Cloud details", "2 Connecting", "3 Pair phone"].map((label, idx) => (
          <span
            key={label}
            className={`rounded-full px-3.5 py-1.5 text-xs font-medium ${
              idx === activePill
                ? "bg-[#e8e6dc] text-[#141413]"
                : idx < activePill
                ? "bg-[#f5f4ed] text-[#141413] border border-[#dedcd1]"
                : "text-[#5e5d59]"
            }`}
          >
            {label}
          </span>
        ))}
      </div>

      {stage === "cloud" && (
        <OatCard className="space-y-6">
          <EditorialHeading
            lead="Connect the cloud."
            statement="Enter your Cloudflare relay details."
          />

          <div className="space-y-4">
            <div className="space-y-1.5">
              <label htmlFor="relay-url" className="block text-xs font-medium text-[#30302e]">
                Relay URL
              </label>
              <input
                id="relay-url"
                type="url"
                value={relayUrl}
                onChange={(e) => setRelayUrl(e.target.value)}
                onBlur={() => setTouchedUrl(true)}
                placeholder="https://laptopcontrol-relay.workers.dev"
                className="w-full rounded-[10px] border border-[#dedcd1] bg-[#faf9f5] px-3.5 py-2 text-sm text-[#141413] placeholder-[#5e5d59] outline-none focus:border-[#141413]"
              />
              {touchedUrl && !urlValid && (
                <p className="flex items-center gap-1.5 text-xs text-[#141413]">
                  <AlertTriangle className="h-3.5 w-3.5" />
                  Enter a valid HTTPS Cloudflare Worker URL.
                </p>
              )}
            </div>

            <div className="space-y-1.5">
              <label htmlFor="relay-token" className="block text-xs font-medium text-[#30302e]">
                Relay token
              </label>
              <div className="relative">
                <input
                  id="relay-token"
                  type={showToken ? "text" : "password"}
                  value={relayToken}
                  onChange={(e) => setRelayToken(e.target.value)}
                  onBlur={() => setTouchedToken(true)}
                  placeholder="Enter your RELAY_TOKEN secret"
                  className="w-full rounded-[10px] border border-[#dedcd1] bg-[#faf9f5] px-3.5 py-2 pr-10 text-sm text-[#141413] placeholder-[#5e5d59] outline-none focus:border-[#141413]"
                />
                <button
                  type="button"
                  onClick={() => setShowToken((s) => !s)}
                  aria-label={showToken ? "Hide token" : "Show token"}
                  className="absolute right-3 top-1/2 -translate-y-1/2 text-[#5e5d59] hover:text-[#141413] cursor-pointer"
                >
                  {showToken ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                </button>
              </div>
              {touchedToken && !tokenValid && (
                <p className="flex items-center gap-1.5 text-xs text-[#141413]">
                  <AlertTriangle className="h-3.5 w-3.5" />
                  Relay token must be at least 8 characters.
                </p>
              )}
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-[#dedcd1] pt-4">
            <button type="button" onClick={handleLocalOnly} className="niyo-btn-secondary">
              <Wifi className="h-3.5 w-3.5" />
              Use local network only
            </button>
            <button
              type="button"
              disabled={!canConnect}
              onClick={handleConnect}
              className="niyo-btn-primary"
            >
              Connect
            </button>
          </div>
        </OatCard>
      )}

      {stage === "connecting" && (
        <OatCard className="space-y-6">
          <EditorialHeading
            lead={failedStep !== null ? "Connection failed." : "Connecting."}
            statement={
              errorMsg || "Establishing an outbound WebSocket to your Cloudflare relay."
            }
          />

          <div className="divide-y divide-[#dedcd1] border-t border-[#dedcd1]">
            {["Reach relay", "Check token", "Register device"].map((label, idx) => {
              const isFailed = failedStep === idx;
              const isDone = failedStep === null ? connectStep > idx : idx < failedStep;
              const isCurrent = failedStep === null && connectStep === idx;
              return (
                <div key={label} className="flex items-center justify-between py-3.5 text-sm">
                  <span className="font-medium text-[#141413]">{label}</span>
                  {isFailed ? (
                    <StatusPill label="Failed" icon={<AlertTriangle className="h-3.5 w-3.5" />} active />
                  ) : isDone ? (
                    <StatusPill label="Done" icon={<Check className="h-3.5 w-3.5" />} active />
                  ) : isCurrent ? (
                    <StatusPill label="Waiting" icon={<Loader2 className="h-3.5 w-3.5 animate-spin" />} />
                  ) : (
                    <StatusPill label="Waiting" icon={<Clock className="h-3.5 w-3.5" />} />
                  )}
                </div>
              );
            })}
          </div>

          {failedStep !== null && (
            <div className="flex gap-3 border-t border-[#dedcd1] pt-4">
              <button type="button" onClick={handleConnect} className="niyo-btn-primary">
                Retry
              </button>
              <button type="button" onClick={() => setStage("cloud")} className="niyo-btn-secondary">
                Edit details
              </button>
            </div>
          )}
        </OatCard>
      )}

      {stage === "qr" && (
        <OatCard className="flex flex-col items-center gap-5 text-center py-8">
          <EditorialHeading lead="Device connected." statement="Scan with the Leash app." />

          <div className="rounded-2xl bg-white p-4 border border-[#dedcd1]">
            <QRCodeSVG value={qrPayload} size={220} level="M" />
          </div>

          <div className="niyo-mono-upper text-xs font-medium text-[#30302e]">
            EXPIRES IN {mins}:{secs}
          </div>

          <div className="flex flex-wrap justify-center gap-3">
            <button type="button" onClick={handleRefresh} className="niyo-btn-secondary">
              <RefreshCw className="h-3.5 w-3.5" />
              Refresh code
            </button>
            <button
              type="button"
              onClick={() => onComplete(liveState?.relay_url ? "cloud" : "local")}
              className="niyo-btn-primary"
            >
              Open dashboard
            </button>
          </div>
        </OatCard>
      )}

      {stage === "expired" && (
        <OatCard className="flex flex-col items-center gap-4 text-center py-10">
          <Clock className="h-7 w-7 text-[#5e5d59]" />
          <EditorialHeading lead="Code expired." statement="Generate a fresh pairing QR code." />
          <button type="button" onClick={handleRefresh} className="niyo-btn-primary">
            Refresh code
          </button>
        </OatCard>
      )}

      {stage === "offline" && (
        <OatCard className="flex flex-col items-center gap-4 text-center py-10">
          <CloudOff className="h-7 w-7 text-[#5e5d59]" />
          <EditorialHeading lead="Service offline." statement="Start LaptopControlService on Windows." />
          <button type="button" onClick={() => setStage("cloud")} className="niyo-btn-primary">
            Retry
          </button>
        </OatCard>
      )}
    </div>
  );
}
