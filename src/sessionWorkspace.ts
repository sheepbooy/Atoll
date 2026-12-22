import { useSyncExternalStore } from "react";
import type { SessionSummary } from "./tauri";
import { sessionDisplayName } from "./sessionDisplay";

type SessionRef = Pick<SessionSummary, "agent" | "sessionId">;
export function sessionKey(session: SessionRef) {
  return `${session.agent}:${session.sessionId}`;
}

export function sessionAlias(session: SessionRef) {
  try {
    return localStorage.getItem("atoll.alias." + sessionKey(session)) ?? "";
  } catch { return ""; }
}

export function sessionTitle(session: SessionSummary) {
  return sessionAlias(session) || sessionDisplayName(session.cwd, session.agent);
}

export function saveAlias(session: SessionRef, text: string) {
  const key = "atoll.alias." + sessionKey(session);
  const name = text.trim().slice(0, 64);
  try {
    if (name) localStorage.setItem(key, name);
    else localStorage.removeItem(key);
    return true;
  } catch { return false; }
}

// Prompts may contain project data. Do not persist them in webview storage.
const drafts = new Map<string, string>();
const draftListeners = new Set<() => void>();
function subscribeDraft(callback: () => void) {
  draftListeners.add(callback);
  return () => { draftListeners.delete(callback); };
}
export function useDraft(session: SessionRef) {
  return useSyncExternalStore(subscribeDraft, () => readDraft(session));
}
export function readDraft(session: SessionRef) {
  return drafts.get(sessionKey(session)) ?? "";
}
export function writeDraft(session: SessionRef, text: string) {
  const key = sessionKey(session);
  if (text) drafts.set(key, text);
  else drafts.delete(key);
  draftListeners.forEach(listener => listener());
}

export type ObservedTurn = import("./tauri").TurnSummaryEvent & { receivedAt: number; superseded?: boolean };

export const groupOrder = ["pending", "attention", "running", "completed", "idle"] as const;
export function taskGroup(session: SessionSummary, working: ReadonlySet<string>, turn?: ObservedTurn) {
  if (session.pendingCount > 0) return "pending";
  if (turn?.status === "failed" || turn?.status === "stalled") return "attention";
  if (working.has(sessionKey(session)) || session.activeSubagents?.some(s => !s.completedAt && !s.archived)) return "running";
  return turn?.status === "completed" ? "completed" : "idle";
}
