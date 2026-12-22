import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight, Pencil, Search } from "lucide-react";
import { agentLabels } from "../agents";
import { byModelCostUsd, type ModelRate } from "../pricing";
import { groupOrder, readDraft, sessionKey, sessionTitle, taskGroup, type ObservedTurn } from "../sessionWorkspace";
import { getTokenHistory, type SessionSummary, type TokenHistoryDay } from "../tauri";
import { localDayKey, tokenTotal } from "../tokenHeatmap";
import { CopyButton } from "./CopyButton";
import { RenameSession } from "./RenameSession";

type Data = { turns: ObservedTurn[]; rates: Record<string, ModelRate> };
type BoardProps = Data & {
  sessions: SessionSummary[];
  working: ReadonlySet<string>;
  onOpen: (id: string) => void;
  reviewFor: (session: SessionSummary) => (() => void) | undefined;
};

function TurnInfo({ turn }: { turn: ObservedTurn }) {
  const { t } = useTranslation();
  return <div className="turn-info">
    <span>{t("workspace." + turn.status)} · {turn.durationSecs}s · {turn.deltaTokens.toLocaleString()} tok
      {turn.deltaCostUsd > 0 && " · $" + turn.deltaCostUsd.toFixed(3)}</span>
    {Boolean(turn.testsPassed || turn.testsFailed) && <span>
      {t("workspace.tests", { pass: turn.testsPassed ?? 0, fail: turn.testsFailed ?? 0 })}
    </span>}
    {!!turn.files?.length && <details>
      <summary>{t("workspace.files", { count: turn.files.length })}</summary>
      {turn.files.map(file => <code key={file}>{file}</code>)}
    </details>}
  </div>;
}

function DailyReport({ turns, rates }: Data) {
  const { t } = useTranslation();
  const [day, setDay] = useState<TokenHistoryDay>();
  const [status, setStatus] = useState<"loading" | "ready" | "failed">("loading");
  const [refresh, setRefresh] = useState(0);
  const date = localDayKey(new Date());
  useEffect(() => {
    let active = true;
    setDay(undefined);
    setStatus("loading");
    getTokenHistory(1).then(result => {
      if (!active) return;
      setDay(result.days.find(item => item.date === date));
      setStatus("ready");
    }).catch(() => { if (active) setStatus("failed"); });
    return () => { active = false; };
  }, [date, refresh]);
  const today = turns.filter(turn => localDayKey(new Date(turn.receivedAt)) === date && turn.status !== "stalled");
  const projects = Object.entries(day?.byProject ?? {}).sort((a, b) => tokenTotal(b[1]) - tokenTotal(a[1]));
  const lines = [date + " · " + t("workspace.report"), t("workspace.reportScope"), ""];
  if (day) lines.push(t("workspace.usage") + " · " + tokenTotal(day).toLocaleString() + " tok");
  if (status === "failed") lines.push(t("workspace.usageFailed"));
  for (const [name, usage] of projects) {
    const models = day?.byProjectModel?.[name];
    const partial = !models || !Object.keys(models).length || Object.keys(models).some(id => !rates[id]);
    const cost = byModelCostUsd(models, rates);
    lines.push(name + " · " + tokenTotal(usage).toLocaleString() + " tok · " +
      (partial ? t("workspace.unpriced") : "~$" + cost.toFixed(3)));
  }
  lines.push("", t("workspace.turns", { count: today.length }));
  for (const turn of today) {
    lines.push([new Date(turn.receivedAt).toLocaleTimeString(), turn.agent, turn.cwd, t("workspace." + turn.status),
      turn.durationSecs + "s", turn.deltaTokens.toLocaleString() + " tok", turn.deltaCostUsd > 0 && "~$" + turn.deltaCostUsd.toFixed(3),
      (turn.testsPassed || turn.testsFailed) ? t("workspace.tests", { pass: turn.testsPassed ?? 0, fail: turn.testsFailed ?? 0 }) : "",
    ].filter(Boolean).join(" · "));
    if (turn.files?.length) lines.push("  " + turn.files.join(", "));
  }
  return <div className="daily-report">
    <div className="work-tools">
      <button className="work-action" disabled={status === "loading"} onClick={() => setRefresh(n => n + 1)}>{t("workspace.refresh")}</button>
      {status !== "loading" && <CopyButton value={() => lines.join("\n")} label={t("workspace.copyReport")}/> }
    </div>
    <pre>{status === "loading" ? t("chat.loading") : lines.join("\n")}</pre>
  </div>;
}

export default function TaskBoard({ sessions, turns, working, rates, onOpen, reviewFor }: BoardProps) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const [report, setReport] = useState(false);
  const [editing, setEditing] = useState("");
  const recent = new Map<string, ObservedTurn>();
  for (const turn of turns) {
    const key = turn.agent + ":" + turn.sessionId;
    if (!turn.superseded && !recent.has(key)) recent.set(key, turn);
  }
  const visible = sessions.filter(s => [sessionTitle(s), s.cwd, s.gitBranch, agentLabels[s.agent], s.sessionId]
    .some(value => value?.toLowerCase().includes(query.trim().toLowerCase())));
  return <div className="task-board" data-no-drag>
    <div className="work-tools">
      <button className="work-action" aria-pressed={!report} onClick={() => setReport(false)}>{t("workspace.board")} · {sessions.length}</button>
      <button className="work-action" aria-pressed={report} onClick={() => setReport(true)}>{t("workspace.report")}</button>
      {!report && <label className="work-search"><Search size={14}/><input type="search" aria-label={t("workspace.findSession")}
        placeholder={t("workspace.findSession")} value={query} onChange={event => setQuery(event.target.value)}/></label>}
    </div>
    {report ? <DailyReport turns={turns} rates={rates}/> :
      <div className="board-list">
        {!visible.length && <div className="chat-empty">{t(query ? "workspace.noResults" : "workspace.emptyBoard")}</div>}
        {groupOrder.map(group => {
          const items = visible.filter(s => taskGroup(s, working, recent.get(sessionKey(s))) === group);
          return items.length > 0 && <section key={group} data-group={group}>
            <h3>{t("workspace." + group)} · {items.length}</h3>
            {items.map(s => {
              const key = sessionKey(s);
              const turn = recent.get(key);
              const review = reviewFor(s);
              return <article key={key}>
                {editing === key ? <RenameSession session={s} done={() => setEditing("")}/> :
                  <div className="work-tools">
                    <button className="board-open" onClick={() => onOpen(s.sessionId)}>
                      <strong>{sessionTitle(s)}</strong>
                      <span>{agentLabels[s.agent]} · {s.cwd}{s.gitBranch && " · " + s.gitBranch}</span>
                    </button>
                    {readDraft(s) && <small>{t("workspace.draft")}</small>}
                    {review && <button className="work-action is-active" onClick={review}>
                      {t("workspace.review")} · {s.pendingCount}</button>}
                    <button className="session-action-btn" title={t("workspace.rename")} onClick={() => setEditing(key)}><Pencil size={13}/></button>
                    <button className="session-action-btn" aria-label={t("approval.viewSession")} onClick={() => onOpen(s.sessionId)}><ChevronRight size={15}/></button>
                  </div>}
                {turn && <TurnInfo turn={turn}/>}
              </article>;
            })}
          </section>;
        })}
      </div>}
  </div>;
}
