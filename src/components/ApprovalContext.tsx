import { agentLabels } from "../agents";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { SessionSummary } from "../tauri";
import { useChatHistory } from "./ChatHistory";

function Excerpt({ session }: { session: SessionSummary }) {
  const { t } = useTranslation();
  const local = session.agent === "dsh" || session.agent === "antigravity";
  const { status, messages } = useChatHistory({
    path: local ? null : session.transcriptPath, sessionId: session.sessionId, poll: false,
  });
  const recent = messages.filter(message => message.role !== "system" && !message.toolName && message.content.trim()).slice(-3);
  return <div>
    {!recent.length && t(status === "loading" ? "chat.loading" : status === "failed" ? "chat.transcriptUnavailable" : "chat.noHistory")}
    {recent.map((message, index) => <p key={index}>
      <strong>{message.role === "user" ? t("workspace.user") : agentLabels[session.agent]} · </strong>
      {message.content.length > 420 ? message.content.slice(0, 420) + "…" : message.content}
    </p>)}
  </div>;
}

export function ApprovalContext({ session }: { session: SessionSummary }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return <details className="approval-context" data-no-drag onToggle={event => setOpen(event.currentTarget.open)}>
    <summary>{t("workspace.context")}</summary>
    {open && <Excerpt session={session} />}
  </details>;
}
