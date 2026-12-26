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
  Smartphone,
  Wifi,
} from "lucide-react";
import { QRCodeSVG } from "qrcode.react";
import { EditorialHeading, OatCard, StatusPill } from "./GlassUi";
import { MOCK_DEVICE_NAME, MOCK_QR_PAYLOAD } from "../mock/mockData";

type WizardStage = "cloud" | "connecting" | "qr" | "approve" | "expired" | "offline";

export function SetupWizard({
  onComplete,
  initialStage = "cloud",
}: {
  onComplete: (mode: "cloud" | "local") => void;
  initialStage?: WizardStage;
}) {
  const [stage, setStage] = useState<WizardStage>(initialStage);
  const [relayUrl, setRelayUrl] = useState("https://leash-relay.example.workers.dev");
  const [relayToken, setRelayToken] = useState("");
  const [showToken, setShowToken] = useState(false);
  const [touchedUrl, setTouchedUrl] = useState(false);
  const [touchedToken, setTouchedToken] = useState(false);

  const [connectStep, setConnectStep] = useState(0);
  const [failedStep, setFailedStep] = useState<number | null>(null);
  const [simulateFailure, setSimulateFailure] = useState(false);

  const [countdown, setCountdown] = useState(119); // 2 minutes (01:59)
  const [qrPayload, setQrPayload] = useState(MOCK_QR_PAYLOAD);

  const urlValid = /^https:\/\/[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}/.test(relayUrl.trim());
  const tokenValid = relayToken.trim().length >= 12;
  const canConnect = urlValid && tokenValid;

  const activePill =
    stage === "cloud" ? 0 : stage === "connecting" ? 1 : 2;

  useEffect(() => {
    if (stage !== "connecting") return;
    setFailedStep(null);
    setConnectStep(0);
    const t1 = setTimeout(() => setConnectStep(1), 600);
    const t2 = setTimeout(() => {
      if (simulateFailure) {
        setFailedStep(1);
      } else {
        setConnectStep(2);
      }
    }, 1200);
    const t3 = setTimeout(() => {
      if (!simulateFailure) {
        setCountdown(119);
        setStage("qr");
      }
    }, 1800);
    return () => {
      clearTimeout(t1);
      clearTimeout(t2);
      clearTimeout(t3);
    };
  }, [stage, simulateFailure]);

  useEffect(() => {
    if (stage !== "qr") return;
    const timer = setInterval(() => {
      setCountdown((c) => {
        if (c <= 1) {
          setStage("expired");
          return 0;
        }
        return c - 1;
      });
    }, 1000);
    return () => clearInterval(timer);
  }, [stage]);

  const mins = String(Math.floor(countdown / 60)).padStart(2, "0");
  const secs = String(countdown % 60).padStart(2, "0");

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-6 py-4">
      {/* Step Pills */}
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

      {/* Step 1: Cloud details */}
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
                  Relay token must be at least 12 characters.
                </p>
              )}
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-[#dedcd1] pt-4">
            <button
              type="button"
              onClick={() => onComplete("local")}
              className="leash-btn-secondary"
            >
              <Wifi className="h-3.5 w-3.5" />
              Use local network only
            </button>
            <div className="flex items-center gap-3">
              <label className="flex items-center gap-1.5 text-xs text-[#5e5d59] cursor-pointer">
                <input
                  type="checkbox"
                  checked={simulateFailure}
                  onChange={(e) => setSimulateFailure(e.target.checked)}
                  className="accent-[#141413]"
                />
                Preview failure
              </label>
              <button
                type="button"
                disabled={!canConnect}
                onClick={() => setStage("connecting")}
                className="leash-btn-primary"
              >
                Connect
              </button>
            </div>
          </div>
        </OatCard>
      )}

      {/* Step 2: Connecting */}
      {stage === "connecting" && (
        <OatCard className="space-y-6">
          <EditorialHeading
            lead={failedStep !== null ? "Connection failed." : "Connecting."}
            statement={
              failedStep !== null
                ? "Check your relay details and try again."
                : "Establishing an outbound WebSocket to your Cloudflare relay."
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
              <button
                type="button"
                onClick={() => {
                  setSimulateFailure(false);
                  setStage("connecting");
                }}
                className="leash-btn-primary"
              >
                Retry
              </button>
              <button
                type="button"
                onClick={() => setStage("cloud")}
                className="leash-btn-secondary"
              >
                Edit details
              </button>
            </div>
          )}
        </OatCard>
      )}

      {/* Step 3: QR pairing */}
      {stage === "qr" && (
        <OatCard className="flex flex-col items-center gap-5 text-center py-8">
          <EditorialHeading
            lead="Device connected."
            statement="Scan with the Leash app."
          />

          <div className="rounded-2xl bg-white p-4 border border-[#dedcd1]">
            <QRCodeSVG value={qrPayload} size={220} level="M" />
          </div>

          <div className="leash-mono-upper text-xs font-medium text-[#30302e]">
            EXPIRES IN {mins}:{secs}
          </div>

          <div className="flex flex-wrap justify-center gap-3">
            <button
              type="button"
              onClick={() => {
                setCountdown(119);
                setQrPayload(`${MOCK_QR_PAYLOAD}&r=${Date.now()}`);
              }}
              className="leash-btn-secondary"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              Refresh code
            </button>
            <button
              type="button"
              onClick={() => setStage("approve")}
              className="leash-btn-primary"
            >
              Simulate phone scan
            </button>
            <button
              type="button"
              onClick={() => setStage("expired")}
              className="leash-btn-secondary"
            >
              Preview expired
            </button>
            <button
              type="button"
              onClick={() => setStage("offline")}
              className="leash-btn-secondary"
            >
              Preview offline
            </button>
          </div>
        </OatCard>
      )}

      {stage === "approve" && (
        <OatCard className="flex flex-col items-center gap-4 text-center py-8">
          <div className="flex h-12 w-12 items-center justify-center rounded-full bg-[#e8e6dc]">
            <Smartphone className="h-5 w-5 text-[#141413]" />
          </div>
          <EditorialHeading
            lead="Approve phone."
            statement={`Realme RMX3710 wants to pair with ${MOCK_DEVICE_NAME}.`}
          />
          <div className="flex gap-3 pt-2">
            <button type="button" onClick={() => setStage("qr")} className="leash-btn-secondary">
              Reject
            </button>
            <button type="button" onClick={() => onComplete("cloud")} className="leash-btn-primary">
              Approve
            </button>
          </div>
        </OatCard>
      )}

      {stage === "expired" && (
        <OatCard className="flex flex-col items-center gap-4 text-center py-10">
          <Clock className="h-7 w-7 text-[#5e5d59]" />
          <EditorialHeading lead="Code expired." statement="Generate a fresh pairing QR code." />
          <button
            type="button"
            onClick={() => {
              setCountdown(119);
              setStage("qr");
            }}
            className="leash-btn-primary"
          >
            Refresh code
          </button>
        </OatCard>
      )}

      {stage === "offline" && (
        <OatCard className="flex flex-col items-center gap-4 text-center py-10">
          <CloudOff className="h-7 w-7 text-[#5e5d59]" />
          <EditorialHeading lead="Relay offline." statement="Could not reach Cloudflare relay." />
          <div className="flex gap-3">
            <button type="button" onClick={() => setStage("connecting")} className="leash-btn-primary">
              Retry
            </button>
            <button type="button" onClick={() => onComplete("local")} className="leash-btn-secondary">
              Use local network only
            </button>
          </div>
        </OatCard>
      )}
    </div>
  );
}
