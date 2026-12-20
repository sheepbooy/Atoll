import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { agentLabels } from "../agents";
import type { AgentKind, TurnSummaryEvent } from "../tauri";

export interface TurnSummaryToastProps {
  event: TurnSummaryEvent;
  onOpen: (event: TurnSummaryEvent) => void;
  onDismiss: () => void;
}

function formatDuration(secs: number): string {
  if (secs < 60) return `${secs}s`;
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return s > 0 ? `${m}m ${s}s` : `${m}m`;
}

function formatTokensShort(tokens: number): string {
  if (tokens >= 1_000_000) return `${(tokens / 1_000_000).toFixed(1)}M`;
  if (tokens >= 1_000) return `${(tokens / 1_000).toFixed(1)}k`;
  return String(tokens);
}

export function TurnSummaryToast({
  event,
  onOpen,
  onDismiss,
}: TurnSummaryToastProps) {
  const { t } = useTranslation();
  const agentLabel =
    agentLabels[event.agent as AgentKind] ?? event.agent;
  const statusKey =
    event.status === "failed"
      ? "turnSummary.failed"
      : event.status === "stalled"
        ? "turnSummary.stalled"
        : "turnSummary.completed";

  const metrics: string[] = [formatDuration(event.durationSecs)];
  if (event.deltaTokens > 0) {
    metrics.push(`${formatTokensShort(event.deltaTokens)} tok`);
  }
  if (event.deltaCostUsd >= 0.001) {
    metrics.push(`$${event.deltaCostUsd.toFixed(3)}`);
  }

  return (
    <div
      className={`turn-summary-toast is-${event.status}`}
      role="status"
      data-no-drag
    >
      <button
        type="button"
        className="turn-summary-toast-body"
        onClick={() => onOpen(event)}
      >
        <span className="turn-summary-toast-title">
          {t(statusKey, { agent: agentLabel })}
        </span>
        <span className="turn-summary-toast-meta">{metrics.join(" · ")}</span>
      </button>
      <button
        type="button"
        className="turn-summary-toast-close"
        aria-label={t("turnSummary.dismiss")}
        onClick={onDismiss}
      >
        <X size={12} />
      </button>
    </div>
  );
}
