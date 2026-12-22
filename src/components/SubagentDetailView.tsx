import { ChatHistory, useChatHistory } from "./ChatHistory";
import { useState } from "react";
import {
  Archive,
  Check,
} from "lucide-react";
import {
  useTranslation,
} from "react-i18next";
import {
  AgentMascot,
} from "../AgentMascot";
import {
  getSubagentColor,
  getSubagentMood,
} from "../subagentIdentity";
import {
  type AgentKind,
} from "../appTypes";
import {
  timeAgo,
} from "../sessionDisplay";

export interface SubagentDetailViewProps {
  agentId: string;
  agent: AgentKind;
  agentType: string;
  startedAt: string;
  completedAt: string | null;
  lastMessage: string | null;
  transcriptPath: string | null;
  onArchive: () => void | Promise<void>;
}

export function SubagentDetailView({
  agentId,
  agent,
  agentType,
  startedAt,
  completedAt,
  lastMessage,
  transcriptPath,
  onArchive,
}: SubagentDetailViewProps) {
  const { t } = useTranslation();
  const subagentColor = getSubagentColor(agentId);
  const subagentMood = getSubagentMood(agentId, Boolean(completedAt));
  const [archiveBusy, setArchiveBusy] = useState(false);
  const history = useChatHistory({ path: transcriptPath, poll: !completedAt });

  async function handleArchive() {
    if (archiveBusy) return;
    setArchiveBusy(true);
    try {
      await onArchive();
    } finally {
      setArchiveBusy(false);
    }
  }

  return (
    <div className="subagent-detail-view">
      <div className="subagent-detail-header">
        <div className="subagent-detail-title-row">
          <AgentMascot
            agent={agent}
            instanceKey={agentId}
            activity={completedAt ? "rest" : "working"}
            size={20}
            mood={subagentMood}
            accent={subagentColor.accent}
            accentDark={subagentColor.accentDark}
          />
          <h2 className={`subagent-detail-title ${subagentColor.tone}`}>{agentType}</h2>
          {completedAt ? (
            <span className="subagent-status-badge done">
              <Check size={10} /> {t("subagent.done")}
            </span>
          ) : (
            <span className="subagent-status-badge running">{t("subagent.running")}</span>
          )}
        </div>
        <p className="subagent-detail-subtitle">
          {t("subagent.started", { timeAgo: timeAgo(startedAt) })}
          {completedAt
            ? ` ${t("subagent.finished", { timeAgo: timeAgo(completedAt) })}`
            : ""}
        </p>
        {lastMessage && history.messages.length === 0 ? (
          <p className="subagent-last-message">{lastMessage}</p>
        ) : null}
      </div>
      <div className="session-chat">
        <ChatHistory history={history} empty={lastMessage ? "" : !transcriptPath
          ? t("subagent.noTranscriptPath") : !completedAt ? t("subagent.loading") : undefined} />
      </div>
      {completedAt ? (
        <div className="subagent-detail-footer">
          <button
            type="button"
            className="subagent-archive-btn"
            onClick={handleArchive}
            disabled={archiveBusy}
          >
            <Archive size={14} />
            <span>{archiveBusy ? t("subagent.archiving") : t("subagent.archive")}</span>
          </button>
        </div>
      ) : null}
    </div>
  );
}

