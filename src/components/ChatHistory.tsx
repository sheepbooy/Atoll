import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ArrowDown, Search } from "lucide-react";
import { useTranslation } from "react-i18next";
import { getSessionChat, getSessionTranscript, type ChatMessage } from "../tauri";
import { reuseChatMessages, useChatScroll } from "../hooks/useChatScroll";
import { ChatBubble } from "./ChatBubble";

const PAGE = 50;
const MAX_HISTORY = 300;

type Source = { path: string | null; sessionId?: string; poll: boolean; reload?: number };

export function useChatHistory({ path, sessionId, poll, reload }: Source) {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [limit, setLimit] = useState(PAGE);
  const [status, setStatus] = useState<"loading" | "loaded" | "failed">("loading");
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    if (!path && !sessionId) { setStatus("loaded"); return; }
    let active = true;
    let loading = false;
    setStatus("loading");
    async function load() {
      if (loading) return;
      loading = true;
      try {
        const args: [number?] = limit === PAGE ? [] : [limit];
        const next = await (path ? getSessionTranscript(path, ...args) : getSessionChat(sessionId!, ...args));
        if (!active) return;
        setMessages(previous => reuseChatMessages(previous, next));
        setStatus("loaded");
      } catch {
        if (active) setStatus("failed");
      } finally { loading = false; }
    }
    void load();
    const timer = poll ? window.setInterval(load, 2000) : undefined;
    return () => { active = false; window.clearInterval(timer); };
  }, [path, sessionId, poll, reload, limit, retry]);
  return { messages, status, limit, loadEarlier: () => setLimit(n => Math.min(n + PAGE, MAX_HISTORY)), retry: () => setRetry(n => n + 1) };
}

export function ChatHistory({ history, empty, actions }: {
  history: ReturnType<typeof useChatHistory>;
  empty?: ReactNode;
  actions?: ReactNode;
}) {
  const { t } = useTranslation();
  const { messages, status, limit } = history;
  const [query, setQuery] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const scroll = useChatScroll(messages);
  const anchor = useRef<number | null>(null);
  const needle = query.trim().toLowerCase();
  const visible = needle ? messages.filter(m => {
    const question = m.toolName === "AskUserQuestion" ? JSON.stringify(m.toolInput) : undefined;
    return [m.content, m.toolName, m.toolOutput, question].some(text => text?.toLowerCase().includes(needle));
  }) : messages;

  useEffect(() => {
    function find(e: KeyboardEvent) {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        search.current?.select();
      }
    }
    document.addEventListener("keydown", find);
    return () => document.removeEventListener("keydown", find);
  }, []);

  useLayoutEffect(() => {
    const list = scroll.ref.current;
    if (anchor.current !== null && status !== "loading" && list) {
      list.scrollTop = list.scrollHeight - anchor.current;
      anchor.current = null;
    }
  }, [messages, status, scroll.ref]);

  function latest() {
    setQuery("");
    anchor.current = null;
    requestAnimationFrame(() => {
      const list = scroll.ref.current;
      if (list) list.scrollTop = list.scrollHeight;
    });
  }

  return (
    <div className="chat-history" data-no-drag>
      <div className="work-tools">
        <label className="work-search">
          <Search size={14} />
          <input type="search" ref={search} placeholder={t("workspace.findChat")} aria-label={t("workspace.findChat")}
            value={query} onChange={e => { anchor.current = null; setQuery(e.target.value); }}
            onKeyDown={e => { if (e.key === "Escape") setQuery(""); e.stopPropagation(); }} />
          <small>{needle ? visible.length + " / " : ""}{messages.length}</small>
        </label>
        {status === "failed" ? (
          <button type="button" className="work-action" onClick={history.retry}>{t("workspace.retry")}</button>
        ) : messages.length >= limit && limit < MAX_HISTORY ? (
          <button type="button" className="work-action" disabled={status === "loading"} onClick={() => {
            const list = scroll.ref.current;
            if (list) anchor.current = list.scrollHeight - list.scrollTop;
            history.loadEarlier();
          }}>{t("workspace.earlier")}</button>
        ) : limit === MAX_HISTORY && messages.length === limit ? <small>{t("workspace.cap")}</small> : null}
        <button type="button" className="work-action" onClick={latest}><ArrowDown size={13}/>{t("workspace.latest")}</button>
        {actions}
      </div>
      <div className="chat-messages" {...scroll}>
        {visible.length === 0 && <div className="chat-empty">{needle ? t("workspace.noResults") :
          status === "loading" ? t("chat.loading") :
          empty ?? t(status === "failed" ? "chat.transcriptUnavailable" : "chat.noHistory")}</div>}
        {visible.map((message, index) => <ChatBubble key={index} message={message} />)}
      </div>
    </div>
  );
}
