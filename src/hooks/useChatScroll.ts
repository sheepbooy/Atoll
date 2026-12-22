import { useLayoutEffect, useRef, type UIEvent } from "react";
import type { ChatMessage } from "../tauri";

/** Follow incoming messages only while the reader is near the bottom. */
export function useChatScroll(messages: ChatMessage[]) {
  const ref = useRef<HTMLDivElement>(null);
  const follow = useRef(true);

  useLayoutEffect(() => {
    const list = ref.current;
    if (list && follow.current) list.scrollTop = list.scrollHeight;
  }, [messages]);

  function onScroll(event: UIEvent<HTMLDivElement>) {
    const list = event.currentTarget;
    follow.current = list.scrollHeight - list.clientHeight - list.scrollTop <= 32;
  }

  return { ref, onScroll };
}

// Compare only rendered fields so unchanged polls keep memoized bubbles intact.
// History can rotate at the message cap without changing the list length.
export function reuseChatMessages(previous: ChatMessage[], next: ChatMessage[]) {
  const unchanged = previous.length === next.length && previous.every((message, index) => {
    const other = next[index];
    return message.role === other.role && message.content === other.content &&
      message.toolName === other.toolName && message.toolOutput === other.toolOutput &&
      (message.toolInput === other.toolInput ||
        JSON.stringify(message.toolInput) === JSON.stringify(other.toolInput));
  });
  return unchanged ? previous : next;
}
