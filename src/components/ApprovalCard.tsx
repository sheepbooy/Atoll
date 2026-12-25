import { ApprovalContext } from "./ApprovalContext";
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  CSSProperties,
} from "react";
import {
  Check,
  CheckCheck,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Clock,
  FolderClosed,
  MessageSquarePlus,
  Pencil,
  TriangleAlert,
  X,
} from "lucide-react";
import {
  useTranslation,
} from "react-i18next";
import {
  type ApprovalRuleScope,
  type PermissionRequest,
  type SessionSummary,
} from "../tauri";
import {
  AgentMascot,
} from "../AgentMascot";
import {
  type ClawdMood,
} from "../ClawdMascot";
import {
  getSessionColor,
} from "../subagentIdentity";
import {
  type Decision,
} from "../appTypes";
import {
  agentLabels,
} from "../agents";
import {
  agentSupportsUpdatedInput,
} from "../agentCatalog";
import {
  assessRequestRisk,
  localizedRiskLabel,
} from "../riskAssess";
import {
  DECISION_SHORTCUTS,
} from "../platform";
import { DiffPreview } from "./DiffPreview";

const DANGER_CONFIRM_MS = 4000;
const HOOK_TIMEOUT_SECS = 30 * 60;
const WAIT_WARN_SECS = 25 * 60;

function formatElapsed(secs: number): string {
  const safe = Math.max(0, Math.floor(secs));
  const m = Math.floor(safe / 60);
  const s = safe % 60;
  if (m === 0) return `${s}s`;
  return `${m}m ${String(s).padStart(2, "0")}s`;
}

function editableCommandFromInput(toolInput: unknown): string | null {
  if (!toolInput || typeof toolInput !== "object") return null;
  const cmd = (toolInput as Record<string, unknown>).command;
  return typeof cmd === "string" ? cmd : null;
}

export interface ApprovalCardProps {
  request: PermissionRequest;
  busyDecision: Decision | null;
  sessions: SessionSummary[];
  onApprove: () => void;
  onApproveWithInput?: (updatedInput: unknown) => void;
  onDeny: (note?: string) => void;
  onAlwaysApprove: () => void;
  /** Quick-pick a persistent rule from this request, then approve it. */
  onCreateRule?: (scope: ApprovalRuleScope) => void;
  onViewSession: (sessionId: string) => void;
  queueIndex?: number;
  queueLength?: number;
  safeQueueCount?: number;
  onSelectPrev?: () => void;
  onSelectNext?: () => void;
  onApproveAllSafe?: () => void;
}

export function ApprovalCard({
  request,
  busyDecision,
  sessions,
  onApprove,
  onApproveWithInput,
  onDeny,
  onAlwaysApprove,
  onCreateRule,
  onViewSession,
  queueIndex = 0,
  queueLength = 1,
  safeQueueCount = 0,
  onSelectPrev,
  onSelectNext,
  onApproveAllSafe,
}: ApprovalCardProps) {
  const { t } = useTranslation();
  const [ruleMenuOpen, setRuleMenuOpen] = useState(false);
  const [denyOpen, setDenyOpen] = useState(false);
  const [denyNote, setDenyNote] = useState("");
  const [confirmingDanger, setConfirmingDanger] = useState(false);
  const [editingCommand, setEditingCommand] = useState(false);
  const [editedCommand, setEditedCommand] = useState("");
  const [nowMs, setNowMs] = useState(() => Date.now());
  const denyInputRef = useRef<HTMLInputElement>(null);
  const dangerTimerRef = useRef<number | null>(null);

  const session = sessions.find((s) => s.sessionId === request.session);
  const sessionColor = getSessionColor(request.session);
  const tone = sessionColor.tone;
  const risk = useMemo(() => assessRequestRisk(request), [request]);
  const mascotMood: ClawdMood = risk === "danger" ? "worried" : "alert";
  const resolvingClass =
    busyDecision === "approved"
      ? " is-resolving-approve"
      : busyDecision === "denied"
        ? " is-resolving-deny"
        : "";

  const editableCmd = useMemo(() => {
    if (!onApproveWithInput || !agentSupportsUpdatedInput(request.agent)) return null;
    return editableCommandFromInput(request.toolInput);
  }, [onApproveWithInput, request.agent, request.toolInput]);

  useEffect(() => {
    setRuleMenuOpen(false);
    setDenyOpen(false);
    setDenyNote("");
    setConfirmingDanger(false);
    setEditingCommand(false);
    setEditedCommand("");
    if (dangerTimerRef.current !== null) {
      window.clearTimeout(dangerTimerRef.current);
      dangerTimerRef.current = null;
    }
  }, [request.id]);

  useEffect(() => {
    if (denyOpen) {
      denyInputRef.current?.focus();
    }
  }, [denyOpen]);

  useEffect(() => {
    if (queueLength <= 1) return;
    const id = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [queueLength]);

  useEffect(() => {
    return () => {
      if (dangerTimerRef.current !== null) {
        window.clearTimeout(dangerTimerRef.current);
      }
    };
  }, []);

  const waitedSecs = useMemo(() => {
    const parsed = Date.parse(request.requestedAt);
    if (!Number.isFinite(parsed)) return 0;
    return Math.min(HOOK_TIMEOUT_SECS, Math.max(0, Math.floor((nowMs - parsed) / 1000)));
  }, [nowMs, request.requestedAt]);

  function handleApproveClick() {
    if (editingCommand && editableCmd !== null && onApproveWithInput) {
      const baseInput =
        request.toolInput && typeof request.toolInput === "object"
          ? (request.toolInput as Record<string, unknown>)
          : {};
      onApproveWithInput({ ...baseInput, command: editedCommand });
      return;
    }
    if (risk === "danger" && !confirmingDanger) {
      setConfirmingDanger(true);
      if (dangerTimerRef.current !== null) {
        window.clearTimeout(dangerTimerRef.current);
      }
      dangerTimerRef.current = window.setTimeout(() => {
        setConfirmingDanger(false);
        dangerTimerRef.current = null;
      }, DANGER_CONFIRM_MS);
      return;
    }
    setConfirmingDanger(false);
    onApprove();
  }

  function submitDenyWithNote(noteText: string) {
    setDenyOpen(false);
    onDeny(noteText.trim());
  }

  const quickReasons = [
    t("approval.denyQuickReadOnly"),
    t("approval.denyQuickNoModify"),
    t("approval.denyQuickRunTests"),
  ];

  return (
    <div
      className={`approval-view is-arrive ${risk ? `is-${risk}` : ""}${resolvingClass}`}
      style={
        {
          "--approval-glow": sessionColor.accent
            ? `${sessionColor.accent}59`
            : "rgba(111, 220, 255, 0.35)",
        } as CSSProperties
      }
    >
      {queueLength > 1 ? (
        <div className="approval-queue-bar" data-no-drag>
          <div className="approval-queue-nav">
            <button
              type="button"
              className="approval-queue-btn"
              onClick={onSelectPrev}
              aria-label={t("approval.queuePrev")}
            >
              <ChevronLeft size={12} />
            </button>
            <span className="approval-queue-index">
              {t("approval.queueIndex", { current: queueIndex + 1, total: queueLength })}
            </span>
            <button
              type="button"
              className="approval-queue-btn"
              onClick={onSelectNext}
              aria-label={t("approval.queueNext")}
            >
              <ChevronRight size={12} />
            </button>
            <span
              className={`approval-queue-timer${waitedSecs >= WAIT_WARN_SECS ? " is-warn" : ""}`}
            >
              <Clock size={10} />
              {t("approval.queueWaiting", { elapsed: formatElapsed(waitedSecs) })}
            </span>
          </div>
          {onApproveAllSafe && safeQueueCount >= 2 ? (
            <button
              type="button"
              className="approval-queue-safe-btn"
              disabled={busyDecision !== null}
              onClick={onApproveAllSafe}
            >
              {t("approval.approveSafeAll", { count: safeQueueCount })}
            </button>
          ) : null}
        </div>
      ) : null}

      <div className="request-main stagger-child" style={{ "--stagger-i": 0 } as CSSProperties}>
        <div className="request-kicker">
          <span className="kicker-label">
            <AgentMascot
              agent={request.agent}
              instanceKey={request.session}
              mood={mascotMood}
              accent={sessionColor.accent}
              accentDark={sessionColor.accentDark}
              size={18}
            />
            {t("approval.commandRequest")}
          </span>
          <span className="kicker-tags">
            {editableCmd !== null && !editingCommand ? (
              <button
                type="button"
                className="command-edit-toggle"
                title={t("approval.editCommand")}
                aria-label={t("approval.editCommand")}
                onClick={() => {
                  setEditedCommand(editableCmd);
                  setEditingCommand(true);
                }}
                data-no-drag
              >
                <Pencil size={10} />
              </button>
            ) : null}
            {risk ? (
              <span className={`risk-pill ${risk}`}>
                <TriangleAlert size={11} />
                {localizedRiskLabel(risk)}
              </span>
            ) : null}
            <span className={`agent-label ${tone}`}>{agentLabels[request.agent]}</span>
          </span>
        </div>
        {editingCommand ? (
          <div className="command-edit-wrap" data-no-drag>
            <textarea
              className="command-edit-input"
              value={editedCommand}
              rows={2}
              onChange={(event) => setEditedCommand(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Escape") {
                  setEditingCommand(false);
                } else if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
                  event.preventDefault();
                  handleApproveClick();
                }
              }}
            />
            <button
              type="button"
              className="rule-scope-pill"
              onClick={() => setEditingCommand(false)}
            >
              {t("approval.cancelEdit")}
            </button>
          </div>
        ) : (
          <code className={`command-block ${risk ? `risk-${risk}` : ""}`}>{request.command}</code>
        )}
        <DiffPreview toolName={request.toolName} toolInput={request.toolInput} />
        {request.detail ? <p className="request-detail">{request.detail}</p> : null}
        <div className="cwd-line" title={request.cwd}>
          <FolderClosed size={11} />
          <span className="cwd-path">{request.cwd}</span>
        </div>
        {session && <ApprovalContext key={request.id} session={session}/>}
      </div>

      <div className="approval-footer stagger-child" style={{ "--stagger-i": 1 } as CSSProperties}>
        <div className={`decision-row ${request.supportsAlways ? "has-always" : ""}`}>
          <div className="deny-wrap">
            <button
              className="decision-button deny"
              type="button"
              onClick={() => onDeny()}
              disabled={busyDecision !== null}
            >
              <X size={16} />
              <span>{busyDecision === "denied" ? t("approval.denying") : t("approval.deny")}</span>
              <kbd className="decision-kbd" aria-hidden="true">{DECISION_SHORTCUTS.deny}</kbd>
            </button>
            <button
              type="button"
              className="decision-button deny deny-note-toggle"
              title={t("approval.denyWithNote")}
              aria-label={t("approval.denyWithNote")}
              aria-expanded={denyOpen}
              disabled={busyDecision !== null}
              onClick={() => setDenyOpen((open) => !open)}
              data-no-drag
            >
              <MessageSquarePlus size={13} />
            </button>
          </div>
          <button
            className={`decision-button approve${confirmingDanger ? " is-confirm-danger" : ""}`}
            type="button"
            onClick={handleApproveClick}
            disabled={busyDecision !== null}
          >
            <Check size={16} />
            <span>
              {busyDecision === "approved"
                ? t("approval.approving")
                : editingCommand
                  ? t("approval.applyEdit")
                  : confirmingDanger
                    ? t("approval.confirmDanger")
                    : t("approval.approve")}
            </span>
            <kbd className="decision-kbd" aria-hidden="true">{DECISION_SHORTCUTS.approve}</kbd>
          </button>
          {request.supportsAlways ? (
            <div className="always-wrap">
              <button
                className="decision-button always-approve"
                type="button"
                onClick={onAlwaysApprove}
                disabled={busyDecision !== null}
                title={t("approval.alwaysTitle")}
              >
                <CheckCheck size={16} />
                <span>{t("approval.always")}</span>
                <kbd className="decision-kbd" aria-hidden="true">{DECISION_SHORTCUTS.always}</kbd>
              </button>
              {onCreateRule ? (
                <button
                  className="decision-button always-approve always-scope-toggle"
                  type="button"
                  aria-label={t("approval.ruleScopeTitle")}
                  aria-expanded={ruleMenuOpen}
                  disabled={busyDecision !== null}
                  onClick={() => setRuleMenuOpen((open) => !open)}
                >
                  <ChevronDown size={13} className={ruleMenuOpen ? "is-flipped" : ""} />
                </button>
              ) : null}
            </div>
          ) : null}
        </div>
        {denyOpen ? (
          <div className="deny-note-panel" data-no-drag>
            <input
              ref={denyInputRef}
              type="text"
              className="deny-note-input"
              value={denyNote}
              placeholder={t("approval.denyNotePlaceholder")}
              onChange={(event) => setDenyNote(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Escape") {
                  setDenyOpen(false);
                } else if (event.key === "Enter") {
                  event.preventDefault();
                  submitDenyWithNote(denyNote);
                }
              }}
            />
            <div className="deny-quick-chips">
              {quickReasons.map((reason) => (
                <button
                  key={reason}
                  type="button"
                  className="rule-scope-pill"
                  onClick={() => submitDenyWithNote(reason)}
                >
                  {reason}
                </button>
              ))}
            </div>
          </div>
        ) : null}
        {ruleMenuOpen && onCreateRule ? (
          <div className="rule-scope-menu" role="group" aria-label={t("approval.ruleScopeTitle")}>
            <button
              type="button"
              className="rule-scope-pill"
              disabled={busyDecision !== null}
              onClick={() => {
                setRuleMenuOpen(false);
                onAlwaysApprove();
              }}
            >
              {t("approval.ruleScopeSession")}
            </button>
            <button
              type="button"
              className="rule-scope-pill"
              disabled={busyDecision !== null}
              onClick={() => {
                setRuleMenuOpen(false);
                onCreateRule("command_project_15m");
              }}
            >
              {t("approval.ruleScope15m")}
            </button>
            <button
              type="button"
              className="rule-scope-pill"
              disabled={busyDecision !== null}
              onClick={() => {
                setRuleMenuOpen(false);
                onCreateRule("command_project");
              }}
            >
              {t("approval.ruleScopeCommandProject")}
            </button>
            <button
              type="button"
              className="rule-scope-pill"
              disabled={busyDecision !== null}
              onClick={() => {
                setRuleMenuOpen(false);
                onCreateRule("command_global");
              }}
            >
              {t("approval.ruleScopeCommandGlobal")}
            </button>
            <button
              type="button"
              className="rule-scope-pill"
              disabled={busyDecision !== null}
              onClick={() => {
                setRuleMenuOpen(false);
                onCreateRule("all_project");
              }}
            >
              {t("approval.ruleScopeAllProject")}
            </button>
          </div>
        ) : null}
        {session ? (
          <button
            type="button"
            className="view-session-link"
            onClick={() => onViewSession(request.session)}
          >
            {t("approval.viewSession")}
            <ChevronRight size={12} />
          </button>
        ) : null}
      </div>
    </div>
  );
}
