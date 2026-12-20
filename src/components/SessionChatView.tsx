import {
  useEffect,
  useRef,
  useState,
} from "react";
import { Send } from "lucide-react";
import {
  useTranslation,
} from "react-i18next";
import {
  getSessionChat,
  getSessionTranscript,
  onFollowupCompleted,
  sendSessionFollowup,
  type PermissionRequest,
  type ChatMessage,
} from "../tauri";
import { manageAsyncUnlisten } from "../asyncUnlisten";
import {
  type AgentKind,
} from "../appTypes";
import {
  ChatBubble,
} from "../components/ChatBubble";

export interface SessionChatViewProps {
  sessionId: string;
  transcriptPath: string | null;
  requests: PermissionRequest[];
  agent: AgentKind;
}

export function SessionChatView({ sessionId, transcriptPath, requests, agent }: SessionChatViewProps) {
  const { t } = useTranslation();
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [status, setStatus] = useState<"loading" | "loaded" | "failed">("loading");
  const [followupText, setFollowupText] = useState("");
  const [sending, setSending] = useState(false);
  const [followupStatus, setFollowupStatus] = useState<{
    tone: "dispatched" | "copied" | "error";
    text: string;
  } | null>(null);
  const [reloadNonce, setReloadNonce] = useState(0);
  const scrollRef = useRef<HTMLDivElement>(null);
  const usesLocalSessionLog = agent === "antigravity" || agent === "dsh";
  const pollWhileActive = usesLocalSessionLog || agent === "cursor" || agent === "zcode";
  const path = usesLocalSessionLog ? null : transcriptPath;
  const canLoad = Boolean(path) || pollWhileActive;

  useEffect(() => {
    if (!canLoad) return;
    let active = true;
    let loading = false;
    setStatus("loading");

    async function load() {
      if (loading) return;
      loading = true;
      try {
        const next = await (path ? getSessionTranscript(path) : getSessionChat(sessionId));
        if (!active) return;
        setStatus("loaded");
        setMessages((previous) => {
          if (usesLocalSessionLog && previous.length === next.length
            && previous.every((message, index) =>
              message.role === next[index].role && message.content === next[index].content
            )) {
            return previous;
          }
          return next;
        });
      } catch {
        if (active) setStatus("failed");
      } finally {
        loading = false;
      }
    }

    void load();
    const interval = pollWhileActive ? window.setInterval(load, 2000) : undefined;
    return () => {
      active = false;
      if (interval !== undefined) {
        window.clearInterval(interval);
      }
    };
  }, [sessionId, path, canLoad, pollWhileActive, usesLocalSessionLog, reloadNonce]);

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

  useEffect(() => {
    if (!scrollRef.current) {
      return;
    }
    scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
  }, [messages]);

  async function submitFollowup() {
    const prompt = followupText.trim();
    if (!prompt || sending) return;
    setSending(true);
    setFollowupStatus(null);
    try {
      const result = await sendSessionFollowup(sessionId, prompt);
      setFollowupText("");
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
      <div className="chat-messages" ref={scrollRef}>
        {messages.length === 0 && (usesLocalSessionLog || requests.length === 0) ? (
          <div className="chat-empty">
            {status === "failed" && canLoad
              ? t("chat.transcriptUnavailable")
              : status === "loading" && canLoad
                ? t("chat.loading")
                : t("chat.noHistory")}
          </div>
        ) : null}
        {messages.map((msg, i) => (
          <ChatBubble key={i} message={msg} />
        ))}
      </div>
      <form
        className="chat-followup-bar"
        onSubmit={(event) => {
          event.preventDefault();
          void submitFollowup();
        }}
      >
        <input
          type="text"
          className="chat-followup-input"
          value={followupText}
          disabled={sending}
          placeholder={t("chat.followupPlaceholder")}
          onChange={(event) => setFollowupText(event.target.value)}
          onKeyDown={(event) => {
            event.stopPropagation();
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

