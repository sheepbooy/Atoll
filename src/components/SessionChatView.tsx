import { ChatHistory, useChatHistory } from "./ChatHistory";
import { Handoff } from "./Handoff";
import { readDraft, useDraft, writeDraft } from "../sessionWorkspace";
import {
  useEffect,
  useState,
} from "react";
import { Send } from "lucide-react";
import {
  useTranslation,
} from "react-i18next";
import {
  onFollowupCompleted,
  sendSessionFollowup,
  type PermissionRequest,
  type SessionSummary,
} from "../tauri";
import { manageAsyncUnlisten } from "../asyncUnlisten";
import {
  type AgentKind,
} from "../appTypes";

export interface SessionChatViewProps {
  sessionId: string;
  transcriptPath: string | null;
  requests: PermissionRequest[];
  agent: AgentKind;
  sessions: SessionSummary[];
  onOpen: (id: string) => void;
}

export function SessionChatView({ sessionId, transcriptPath, requests, sessions, onOpen, agent }: SessionChatViewProps) {
  const { t } = useTranslation();
  const session = { agent, sessionId };
  const source = sessions.find(s => s.sessionId === sessionId);
  const followupText = useDraft(session);
  const [sending, setSending] = useState(false);
  const [followupStatus, setFollowupStatus] = useState<{
    tone: "dispatched" | "copied" | "error";
    text: string;
  } | null>(null);
  const [reloadNonce, setReloadNonce] = useState(0);
  const usesLocalSessionLog = agent === "antigravity" || agent === "dsh";
  const pollWhileActive = usesLocalSessionLog || agent === "cursor" || agent === "zcode";
  const path = usesLocalSessionLog ? null : transcriptPath;
  const history = useChatHistory({
    path, sessionId, poll: pollWhileActive, reload: reloadNonce,
  });

  useEffect(() => {
    const dispose = manageAsyncUnlisten(
      onFollowupCompleted((event) => {
        if (event.sessionId !== sessionId) return;
        setFollowupStatus({
          tone: event.ok ? "dispatched" : "error",
          text: event.message,
        });
        setReloadNonce((n) => n + 1);
      }),
    );
    return dispose;
  }, [sessionId]);

  async function submitFollowup() {
    const prompt = followupText.trim();
    if (!prompt || sending) return;
    setSending(true);
    setFollowupStatus(null);
    try {
      const result = await sendSessionFollowup(sessionId, prompt);
      if (readDraft(session) === followupText) writeDraft(session, "");
      setFollowupStatus({
        tone: result.mode === "dispatched" ? "dispatched" : "copied",
        text:
          result.mode === "dispatched"
            ? t("chat.followupDispatched")
            : t("chat.followupCopied"),
      });
    } catch (err) {
      setFollowupStatus({
        tone: "error",
        text: String(err).replace(/^Error: /, "") || t("chat.followupError"),
      });
    } finally {
      setSending(false);
    }
  }

  return (
    <div className="session-chat">
      <ChatHistory history={history} empty={requests.length ? (
        <div className="session-requests-preview">
          <strong>{t("history.title")}</strong>
          {requests.slice(0, 3).map(request => <code key={request.id}>{request.command}</code>)}
        </div>
      ) : undefined} actions={source &&
        <Handoff source={source} sessions={sessions} messages={history.messages} onOpen={onOpen} />
      } />
      <form
        className="chat-followup-bar"
        onSubmit={(event) => {
          event.preventDefault();
          void submitFollowup();
        }}
      >
        <textarea
          rows={followupText.includes("\n") ? 3 : 1}
          className="chat-followup-input"
          value={followupText}
          disabled={sending}
          placeholder={t("chat.followupPlaceholder")}
          onChange={event => writeDraft(session, event.target.value)}
          onKeyDown={(event) => {
            event.stopPropagation();
            if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing && event.keyCode !== 229) {
              event.preventDefault();
              void submitFollowup();
            }
          }}
        />
        <button
          type="submit"
          className="chat-followup-send"
          disabled={sending || !followupText.trim()}
          aria-label={sending ? t("chat.followupSending") : t("chat.followupSend")}
        >
          <Send size={13} />
        </button>
      </form>
      {followupStatus ? (
        <div className={`chat-followup-status is-${followupStatus.tone}`} role="status">
          {followupStatus.text}
        </div>
      ) : null}
    </div>
  );
}

