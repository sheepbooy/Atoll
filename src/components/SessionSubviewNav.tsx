import {
  ArrowLeft,
  ExternalLink,
} from "lucide-react";
import {
  useTranslation,
} from "react-i18next";
import {
  type SessionHost,
} from "../tauri";
import i18n from "../i18n";
import {
  type AgentKind,
} from "../appTypes";

export function sessionJumpLabel(agent?: AgentKind, sessionHost?: SessionHost): string {
  if (agent === "claude") {
    if (sessionHost === "claudeCli") return i18n.t("nav.terminal");
    return i18n.t("nav.openClaude");
  }
  if (agent === "codex") {
    if (sessionHost === "codexCli") return i18n.t("nav.terminal");
    return i18n.t("nav.openCodex");
  }
  if (agent === "cursor") {
    return i18n.t("nav.openCursor");
  }
  if (agent === "zcode") {
    if (sessionHost === "zcodeCli") return i18n.t("nav.terminal");
    return i18n.t("nav.openZcode");
  }
  return i18n.t("nav.terminal");
}

export function SessionSubviewBackButton({ onBack }: { onBack: () => void }) {
  const { t } = useTranslation();
  return (
    <button type="button" className="back-button" onClick={onBack} data-no-drag>
      <ArrowLeft size={13} />
      <span>{t("nav.back")}</span>
    </button>
  );
}

export function SessionSubviewOpenButton({
  agent,
  sessionHost,
  onOpenExternal,
}: {
  agent?: AgentKind;
  sessionHost?: SessionHost;
  onOpenExternal: () => void;
}) {
  return (
    <button
      type="button"
      className="open-terminal-button session-detail-open-button"
      onClick={onOpenExternal}
      data-no-drag
    >
      <ExternalLink size={13} />
      <span>{sessionJumpLabel(agent, sessionHost)}</span>
    </button>
  );
}
