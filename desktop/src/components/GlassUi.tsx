import React from "react";
import { AlertCircle, CheckCircle2, CloudOff, Inbox, Loader2 } from "lucide-react";

export type ScreenDataState = "online" | "loading" | "empty" | "error" | "offline";

export function OatCard({
  children,
  className = "",
}: {
  children: React.ReactNode;
  className?: string;
}) {
  return <div className={`leash-card p-6 ${className}`}>{children}</div>;
}

export function EditorialHeading({
  lead,
  statement,
  size = "text-2xl",
}: {
  lead: string;
  statement: string;
  size?: string;
}) {
  return (
    <h1 className={`${size} tracking-tight text-[#141413]`}>
      <span className="font-sans font-bold">{lead}</span>{" "}
      <span className="font-serif font-normal">{statement}</span>
    </h1>
  );
}

export function StatusPill({
  label,
  icon,
  active = false,
}: {
  label: string;
  icon?: React.ReactNode;
  active?: boolean;
}) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium ${
        active ? "bg-[#e8e6dc] text-[#141413]" : "bg-[#f5f4ed] border border-[#dedcd1] text-[#30302e]"
      }`}
    >
      {icon}
      {label}
    </span>
  );
}

export function StatePanel({
  mode,
  title,
  message,
  onRetry,
}: {
  mode: Exclude<ScreenDataState, "online">;
  title: string;
  message: string;
  onRetry?: () => void;
}) {
  const icon = {
    loading: <Loader2 className="h-6 w-6 animate-spin text-[#141413]" />,
    empty: <Inbox className="h-6 w-6 text-[#5e5d59]" />,
    error: <AlertCircle className="h-6 w-6 text-[#141413]" />,
    offline: <CloudOff className="h-6 w-6 text-[#5e5d59]" />,
  }[mode];

  return (
    <OatCard className="flex flex-col items-center justify-center py-12 text-center">
      <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-full bg-[#e8e6dc]">
        {icon}
      </div>
      <h3 className="text-base font-semibold text-[#141413]">{title}</h3>
      <p className="mt-1 max-w-md text-sm text-[#5e5d59]">{message}</p>
      {onRetry && (
        <button type="button" onClick={onRetry} className="leash-btn-primary mt-5">
          Retry connection
        </button>
      )}
    </OatCard>
  );
}

export function SuccessBanner({ title, detail }: { title: string; detail: string }) {
  return (
    <div className="flex items-center gap-3 rounded-2xl border border-[#dedcd1] bg-[#f5f4ed] px-4 py-3 text-sm">
      <CheckCircle2 className="h-4 w-4 shrink-0 text-[#141413]" />
      <div>
        <div className="font-medium text-[#141413]">{title}</div>
        <div className="text-xs text-[#5e5d59]">{detail}</div>
      </div>
    </div>
  );
}
