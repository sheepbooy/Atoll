import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  CSSProperties,
  KeyboardEvent as ReactKeyboardEvent,
  PointerEvent as ReactPointerEvent,
} from "react";
import {
  Archive,
  Check,
  ChevronRight,
  Layers,
  Pin,
  PinOff,
  Pencil,
} from "lucide-react";
import {
  useTranslation,
} from "react-i18next";
import {
  onIslandHoverChanged,
  archiveCompletedSubagents,
  type PermissionRequest,
  type SessionSummary,
  type SubagentSummary,
} from "../tauri";
import {
  AgentMascot,
} from "../AgentMascot";
import {
  getSessionColor,
  getSubagentColor,
  getSubagentMood,
} from "../subagentIdentity";
import {
  manageAsyncUnlisten,
} from "../asyncUnlisten";
import {
  agentLabels,
} from "../agents";
import {
  deriveSessionMood,
} from "../riskAssess";
import { RenameSession } from "./RenameSession";
import { sessionTitle, readDraft } from "../sessionWorkspace";
import {
  timeAgo,
} from "../sessionDisplay";

export function sessionIdAtClientPoint(
  x: number,
  y: number,
  listEl: HTMLElement | null,
): string | null {
  if (!listEl) return null;
  if (typeof document.elementFromPoint === "function") {
    const hit = document.elementFromPoint(x, y);
    if (hit) {
      if (!listEl.contains(hit)) return null;
      const item = (hit as HTMLElement).closest<HTMLElement>("[data-session-id]");
      return item?.dataset.sessionId ?? null;
    }
  }
  for (const item of listEl.querySelectorAll<HTMLElement>("[data-session-id]")) {
    const rect = item.getBoundingClientRect();
    if (x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom) {
      return item.dataset.sessionId ?? null;
    }
  }
  return null;
}

export interface SessionListViewProps {
  sessions: SessionSummary[];
  activeRequest: PermissionRequest | null;
  justResolved: boolean;
  isExpanded: boolean;
  maxSubagentDisplay: number;
  onSelectSession: (sessionId: string) => void;
  onSelectSubagent: (sessionId: string, agentId: string) => void;
  onArchiveSession: (sessionId: string) => void;
  onArchiveCompletedSubagents: (sessionId: string) => void;
  onPinSession: (sessionId: string, pinned: boolean) => void;
  onViewSubagentList: (sessionId: string) => void;
}

export function partitionSubagents(subagents: SubagentSummary[], limit: number) {
  const sorted = [...subagents].sort((a, b) => {
    const aDone = Boolean(a.completedAt);
    const bDone = Boolean(b.completedAt);
    if (aDone !== bDone) {
      return aDone ? 1 : -1;
    }
    return a.startedAt.localeCompare(b.startedAt);
  });
  const visible = sorted.slice(0, limit);
  const overflowCount = sorted.length - visible.length;
  return { visible, overflowCount, hidden: sorted.slice(limit) };
}

interface SessionItemRowProps {
  session: SessionSummary;
  sessionIndex: number;
  isHovered: boolean;
  activeRequest: PermissionRequest | null;
  justResolved: boolean;
  maxSubagentDisplay: number;
  onSelectSession: (sessionId: string) => void;
  onSelectSubagent: (sessionId: string, agentId: string) => void;
  onArchiveSession: (sessionId: string) => void;
  onArchiveCompletedSubagents: (sessionId: string) => void;
  onPinSession: (sessionId: string, pinned: boolean) => void;
  onViewSubagentList: (sessionId: string) => void;
  onKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>, sessionId: string) => void;
}

const SessionItemRow = memo(function SessionItemRow({
  session,
  sessionIndex,
  isHovered,
  activeRequest,
  justResolved,
  maxSubagentDisplay,
  onSelectSession,
  onSelectSubagent,
  onArchiveSession,
  onArchiveCompletedSubagents,
  onPinSession,
  onViewSubagentList,
  onKeyDown,
}: SessionItemRowProps) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState(false);
  const sessionColor = getSessionColor(session.sessionId);
  const subagents = session.activeSubagents;
  const subagentPartition = useMemo(
    () =>
      subagents && subagents.length > 0
        ? partitionSubagents(subagents, maxSubagentDisplay)
        : null,
    [subagents, maxSubagentDisplay],
  );
  const hasCompletedSubagents = useMemo(
    () => Boolean(subagents?.some((sub) => Boolean(sub.completedAt))),
    [subagents],
  );

  if (editing) return <RenameSession session={session} done={() => setEditing(false)} />;
  return (
    <div
      data-session-id={session.sessionId}
      className={`session-item ${session.pinned ? "is-pinned" : ""} ${isHovered ? "is-hovered" : ""}`}
      style={{ "--stagger-i": Math.min(sessionIndex, 8) } as CSSProperties}
    >
      <div
        className="session-item-main"
        role="button"
        tabIndex={0}
        onClick={() => onSelectSession(session.sessionId)}
        onKeyDown={(event) => onKeyDown(event, session.sessionId)}
      >
        <div className="session-item-left">
          <span className="session-clawd">
            <AgentMascot
              agent={session.agent}
              instanceKey={session.sessionId}
              size={30}
              mood={deriveSessionMood(session, activeRequest, justResolved)}
              accent={sessionColor.accent}
              accentDark={sessionColor.accentDark}
            />
          </span>
          <div className="session-item-info">
            <span className="session-item-name">
              {session.pinned ? <Pin size={10} className="pin-indicator" /> : null}
              {sessionTitle(session)}
              {readDraft(session) && <small className="draft-mark">{t("workspace.draft")}</small>}
            </span>
            <span className="session-item-meta">
              {session.cwd}
              <span className="meta-divider">·</span>
              <span className={`session-agent-pill ${sessionColor.tone}`}>
                {agentLabels[session.agent]}
              </span>
              {session.gitBranch ? (
                <>
                  <span className="meta-divider">·</span>
                  <span className="session-git-pill" title={session.gitBranch}>
                    <span className="session-git-branch">{session.gitBranch}</span>
                    {session.gitDirtyCount && session.gitDirtyCount > 0 ? (
                      <span className="session-git-dirty">*{session.gitDirtyCount}</span>
                    ) : null}
                  </span>
                </>
              ) : null}
              <span className="meta-divider">·</span>
              {timeAgo(session.lastActivity)}
            </span>
            {subagents && subagents.length > 0 && subagentPartition ? (
              <div className="session-subagents">
                <div className="session-subagents-chips">
                  {subagentPartition.visible.map((sub) => {
                    const subagentColor = getSubagentColor(sub.agentId);
                    const subagentMood = getSubagentMood(sub.agentId, Boolean(sub.completedAt));
                    return (
                      <button
                        key={sub.agentId}
                        className={`subagent-chip ${subagentColor.tone} ${sub.completedAt ? "is-completed" : ""}`}
                        type="button"
                        title={
                          sub.completedAt
                            ? t("session.subagentDone", {
                                agentType: sub.agentType,
                              })
                            : sub.agentType
                        }
                        onClick={(e) => {
                          e.stopPropagation();
                          onSelectSubagent(session.sessionId, sub.agentId);
                        }}
                      >
                        <AgentMascot
                          agent={session.agent}
                          size={14}
                          instanceKey={sub.agentId}
                          activity={sub.completedAt ? "rest" : "working"}
                          mood={subagentMood}
                          accent={subagentColor.accent}
                          accentDark={subagentColor.accentDark}
                        />
                        <span className="subagent-chip-label">{sub.agentType}</span>
                        {sub.completedAt ? <Check size={10} /> : null}
                      </button>
                    );
                  })}
                  {subagentPartition.overflowCount > 0 ? (
                    <span
                      className="subagent-chip-overflow"
                      title={subagentPartition.hidden.map((sub) => sub.agentType).join(", ")}
                    >
                      +{subagentPartition.overflowCount}
                    </span>
                  ) : null}
                </div>
                <div className="session-subagents-actions">
                  {subagents.length >= 2 ? (
                    <button
                      type="button"
                      className="subagent-view-all-btn"
                      title={t("session.viewAllSubagents")}
                      onClick={(e) => {
                        e.stopPropagation();
                        onViewSubagentList(session.sessionId);
                      }}
                    >
                      <Layers size={12} />
                    </button>
                  ) : null}
                  <button
                    type="button"
                    className="subagent-bulk-archive-btn"
                    title={t("session.archiveCompletedSubagents")}
                    disabled={!hasCompletedSubagents}
                    onClick={(e) => {
                      e.stopPropagation();
                      onArchiveCompletedSubagents(session.sessionId);
                    }}
                  >
                    <Archive size={12} />
                  </button>
                </div>
              </div>
            ) : null}
          </div>
        </div>
        <div className="session-item-trail">
          {session.pendingCount > 0 ? (
            <span className="session-pending-badge">{session.pendingCount}</span>
          ) : null}
          <ChevronRight size={14} />
        </div>
      </div>
      <div className="session-item-actions">
        <button type="button" className="session-action-btn" title={t("workspace.rename")}
          onClick={() => setEditing(true)}><Pencil size={12} /></button>
        <button
          type="button"
          className="session-action-btn"
          title={session.pinned ? t("session.unpin") : t("session.pin")}
          onClick={(e) => {
            e.stopPropagation();
            onPinSession(session.sessionId, !session.pinned);
          }}
        >
          {session.pinned ? <PinOff size={12} /> : <Pin size={12} />}
        </button>
        <button
          type="button"
          className="session-action-btn"
          title={t("session.archive")}
          onClick={(e) => {
            e.stopPropagation();
            onArchiveSession(session.sessionId);
          }}
        >
          <Archive size={12} />
        </button>
      </div>
    </div>
  );
});

export function SessionListView({
  sessions,
  activeRequest,
  justResolved,
  isExpanded,
  maxSubagentDisplay,
  onSelectSession,
  onSelectSubagent,
  onArchiveSession,
  onArchiveCompletedSubagents,
  onPinSession,
  onViewSubagentList,
}: SessionListViewProps) {
  const { t } = useTranslation();
  const [hoveredSessionId, setHoveredSessionId] = useState<string | null>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!isExpanded) {
      setHoveredSessionId((prev) => (prev === null ? prev : null));
      return;
    }

    const unsubscribe = manageAsyncUnlisten(
      onIslandHoverChanged(({ hovering, clientX, clientY }) => {
        if (!hovering || clientX == null || clientY == null) {
          if (!hovering) {
            setHoveredSessionId((prev) => (prev === null ? prev : null));
          }
          return;
        }
        const next = sessionIdAtClientPoint(clientX, clientY, listRef.current);
        setHoveredSessionId((prev) => (prev === next ? prev : next));
      }),
    );

    return () => {
      unsubscribe();
    };
  }, [isExpanded, sessions.length]);

  const handleListPointerMove = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    const item = (event.target as HTMLElement).closest<HTMLElement>("[data-session-id]");
    const next = item?.dataset.sessionId ?? null;
    setHoveredSessionId((prev) => (prev === next ? prev : next));
  }, []);

  const handleListPointerLeave = useCallback(() => {
    setHoveredSessionId((prev) => (prev === null ? prev : null));
  }, []);

  const handleSessionMainKeyDown = useCallback(
    (event: ReactKeyboardEvent<HTMLDivElement>, sessionId: string) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      onSelectSession(sessionId);
    },
    [onSelectSession],
  );

  return (
    <div className="session-list-view">
      <div className="session-list-header">
        <Layers size={12} />
        <span>{t("session.count", { count: sessions.length })}</span>
      </div>
      <div
        ref={listRef}
        className="session-list"
        onPointerMove={handleListPointerMove}
        onPointerLeave={handleListPointerLeave}
      >
        {sessions.map((session, sessionIndex) => (
          <SessionItemRow
            key={session.sessionId}
            session={session}
            sessionIndex={sessionIndex}
            isHovered={hoveredSessionId === session.sessionId}
            activeRequest={activeRequest}
            justResolved={justResolved}
            maxSubagentDisplay={maxSubagentDisplay}
            onSelectSession={onSelectSession}
            onSelectSubagent={onSelectSubagent}
            onArchiveSession={onArchiveSession}
            onArchiveCompletedSubagents={onArchiveCompletedSubagents}
            onPinSession={onPinSession}
            onViewSubagentList={onViewSubagentList}
            onKeyDown={handleSessionMainKeyDown}
          />
        ))}
      </div>
    </div>
  );
}
