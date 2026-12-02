import {
  useEffect,
  useRef,
  useState,
} from "react";
import {
  useTranslation,
} from "react-i18next";
import {
  getSessionChat,
  getSessionTranscript,
  type PermissionRequest,
  type ChatMessage,
} from "../tauri";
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
  }, [sessionId, path, canLoad, pollWhileActive, usesLocalSessionLog]);

  useEffect(() => {
    if (!scrollRef.current) {
      return;
    }
    scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
  }, [messages]);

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
    </div>
  );
}

