import { useState } from "react";
import { ArrowRightLeft } from "lucide-react";
import { useTranslation } from "react-i18next";
import { agentLabels } from "../agents";
import { readDraft, sessionKey, sessionTitle, writeDraft } from "../sessionWorkspace";
import type { ChatMessage, SessionSummary } from "../tauri";

export function Handoff({ source, sessions, messages, onOpen }: {
  source: SessionSummary;
  sessions: SessionSummary[];
  messages: ChatMessage[];
  onOpen: (id: string) => void;
}) {
  const { t } = useTranslation();
  const [text, setText] = useState<string | null>(null);
  const [key, setKey] = useState("");
  const targets = sessions.filter(s => s.sessionId !== source.sessionId);
  const target = targets.find(s => sessionKey(s) === key);
  const hasDraft = target && Boolean(readDraft(target));
  if (!targets.length && text === null) return null;

  function start() {
    const recent = messages.filter(m => m.role !== "system" && !m.toolName && m.content.trim()).slice(-4);
    setKey("");
    setText([t("workspace.from", { agent: agentLabels[source.agent], project: sessionTitle(source) }),
      ...recent.map(m => (m.role === "user" ? t("workspace.user") : agentLabels[source.agent]) +
        "\n" + (m.content.length > 1600 ? m.content.slice(0, 1600) + "…" : m.content)),
    ].join("\n\n"));
  }

  return <>
    <button type="button" className="work-action" onClick={start}><ArrowRightLeft size={13}/>{t("workspace.handoff")}</button>
    {text !== null && <div className="handoff" role="dialog" aria-label={t("workspace.handoff")}
      onKeyDown={e => { if (e.key === "Escape" && !e.nativeEvent.isComposing) setText(null); e.stopPropagation(); }}>
      <strong>{t("workspace.handoff")}</strong>
      <select autoFocus className="settings-select" aria-label={t("workspace.target")} value={key} onChange={e => setKey(e.target.value)}>
        <option value="">{t("workspace.target")}</option>
        {targets.map(s => <option key={sessionKey(s)} value={sessionKey(s)}>
          {agentLabels[s.agent]} · {sessionTitle(s)} · {s.sessionId.slice(-6)}
        </option>)}
      </select>
      <textarea aria-label={t("workspace.handoff")} value={text} onChange={e => setText(e.target.value)}/>
      <span>{t(hasDraft ? "workspace.appendHint" : "workspace.handoffHint")}</span>
      <div className="work-tools">
        <button className="work-action" type="button" onClick={() => setText(null)}>{t("workspace.cancel")}</button>
        <button className="work-action is-active" type="button" disabled={!target || !text.trim()} onClick={() => {
          if (!target) return;
          writeDraft(target, [readDraft(target), text.trim()].filter(Boolean).join("\n\n"));
          onOpen(target.sessionId);
        }}>{t(hasDraft ? "workspace.append" : "workspace.toDraft")}</button>
      </div>
    </div>}
  </>;
}
