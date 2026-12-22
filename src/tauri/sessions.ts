import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { isTauriRuntime } from "./runtime";

export type TurnSummaryStatus = "completed" | "failed" | "stalled";

export interface TurnSummaryEvent {
  sessionId: string;
  agent: string;
  cwd: string;
  status: TurnSummaryStatus;
  durationSecs: number;
  deltaTokens: number;
  deltaCostUsd: number;
  silent?: boolean;
  testsPassed?: number;
  testsFailed?: number;
  files?: string[];
}

export interface TurnSummarySettings {
  enabled: boolean;
  minSecs: number;
}

export interface FollowupResult {
  mode: "dispatched" | "copied_and_focused";
  message: string;
}

export interface FollowupCompletedEvent {
  sessionId: string;
  ok: boolean;
  message: string;
}

export async function onTurnSummary(
  callback: (event: TurnSummaryEvent) => void,
) {
  return isTauriRuntime()
    ? listen<TurnSummaryEvent>("turn-summary", (e) => callback(e.payload))
    : () => {};
}

export async function getTurnSummarySettings(): Promise<TurnSummarySettings> {
  if (!isTauriRuntime()) {
    return { enabled: true, minSecs: 15 };
  }
  return invoke<TurnSummarySettings>("get_turn_summary_settings");
}

export async function setTurnSummarySettings(
  enabled: boolean,
  minSecs: number,
): Promise<TurnSummarySettings> {
  if (!isTauriRuntime()) {
    return { enabled, minSecs };
  }
  return invoke<TurnSummarySettings>("set_turn_summary_settings", {
    enabled,
    minSecs,
  });
}

export async function sendSessionFollowup(
  sessionId: string,
  prompt: string,
): Promise<FollowupResult> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop app required");
  }
  return invoke<FollowupResult>("send_session_followup", {
    sessionId,
    prompt,
  });
}

export async function onFollowupCompleted(
  callback: (event: FollowupCompletedEvent) => void,
) {
  return isTauriRuntime()
    ? listen<FollowupCompletedEvent>("followup-completed", (e) =>
        callback(e.payload),
      )
    : () => {};
}
