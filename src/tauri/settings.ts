import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import { DEFAULT_GLOBAL_SHORTCUTS } from "../shortcuts";
import { isTauriRuntime } from "./runtime";
export type EnergyMode = "auto" | "full";
export async function getEnergyMode(): Promise<EnergyMode> {
  const value = isTauriRuntime() ? await invoke<string>("get_energy_mode") : localStorage.getItem("atoll.energyMode");
  return value === "full" ? "full" : "auto";
}
export async function setEnergyMode(mode: EnergyMode): Promise<EnergyMode> {
  if (isTauriRuntime()) return invoke<EnergyMode>("set_energy_mode", { mode });
  localStorage.setItem("atoll.energyMode", mode);
  return mode;
}
export type ApprovalNoticeMode = "interrupt" | "notify";

const APPROVAL_NOTICE_MODES: ApprovalNoticeMode[] = ["interrupt", "notify"];

export function normalizeApprovalNoticeMode(value: unknown): ApprovalNoticeMode {
  return APPROVAL_NOTICE_MODES.includes(value as ApprovalNoticeMode)
    ? (value as ApprovalNoticeMode)
    : "interrupt";
}

export async function getApprovalNoticeMode(): Promise<ApprovalNoticeMode> {
  if (!isTauriRuntime()) {
    return "interrupt";
  }
  return normalizeApprovalNoticeMode(await invoke<string>("get_approval_notice_mode"));
}

export async function setApprovalNoticeMode(
  mode: ApprovalNoticeMode,
): Promise<ApprovalNoticeMode> {
  if (!isTauriRuntime()) {
    return mode;
  }
  return normalizeApprovalNoticeMode(
    await invoke<string>("set_approval_notice_mode", { mode }),
  );
}

export async function setNotificationLanguage(language: string): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await invoke("set_notification_language", { language });
}

export type ShortcutAction = "summon" | "approve" | "deny" | "always" | "reminder";

export interface GlobalShortcutConfig {
  enabled: boolean;
  summon: string;
  approve: string;
  deny: string;
  always: string;
  reminder?: string;
}

/** Per-action error text from the last registration attempt; null/undefined = OK. */
export interface GlobalShortcutErrors {
  summon?: string | null;
  approve?: string | null;
  deny?: string | null;
  always?: string | null;
  reminder?: string | null;
}

export interface GlobalShortcutView {
  config: GlobalShortcutConfig;
  errors: GlobalShortcutErrors;
}

export async function getGlobalShortcutConfig(): Promise<GlobalShortcutView> {
  if (!isTauriRuntime()) {
    return { config: { ...DEFAULT_GLOBAL_SHORTCUTS }, errors: {} };
  }
  return invoke<GlobalShortcutView>("get_global_shortcut_config");
}

export async function setGlobalShortcutConfig(
  config: GlobalShortcutConfig,
): Promise<GlobalShortcutView> {
  if (!isTauriRuntime()) {
    return { config, errors: {} };
  }
  return invoke<GlobalShortcutView>("set_global_shortcut_config", { config });
}

export async function getSessionRetention(): Promise<number> {
  if (isTauriRuntime()) {
    return invoke<number>("get_session_retention");
  }
  return 900;
}

export async function setSessionRetention(minutes: number): Promise<number> {
  if (isTauriRuntime()) {
    return invoke<number>("set_session_retention", { minutes });
  }
  return minutes * 60;
}

/** One entry per connected display, from `list_monitors` in src-tauri. */
export interface MonitorInfo {
  name: string | null;
  width: number;
  height: number;
  x: number;
  y: number;
  scaleFactor: number;
  isPrimary: boolean;
}

export async function listMonitors(): Promise<MonitorInfo[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<MonitorInfo[]>("list_monitors");
}

/** Display the island pins to (matched by `Monitor::name()`); null = auto. */
export async function getPreferredMonitor(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<string | null>("get_preferred_monitor");
}

export async function setPreferredMonitor(
  name: string | null,
): Promise<string | null> {
  if (!isTauriRuntime()) {
    return name;
  }
  return invoke<string | null>("set_preferred_monitor", { name });
}

export async function getOfflineMode(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }
  return invoke<boolean>("get_offline_mode");
}

export async function setOfflineMode(enabled: boolean): Promise<boolean> {
  if (!isTauriRuntime()) {
    return enabled;
  }
  return invoke<boolean>("set_offline_mode", { enabled });
}

export async function exportDiagnosticsBundle(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<string | null>("export_diagnostics_bundle");
}

export interface BudgetSettings {
  dailyCostBudgetUsd: number | null;
  sessionSpikeTokensPerMin: number | null;
}

export interface BudgetAlertEvent {
  level: "warning" | "exceeded";
  currentUsd: number;
  budgetUsd: number;
  day: string;
}

export interface SessionSpikeAlertEvent {
  sessionId: string;
  tokensPerMin: number;
  threshold: number;
}

export async function getBudgetSettings(): Promise<BudgetSettings> {
  if (!isTauriRuntime()) {
    return { dailyCostBudgetUsd: null, sessionSpikeTokensPerMin: null };
  }
  return invoke<BudgetSettings>("get_budget_settings");
}

export async function setBudgetSettings(
  dailyCostBudgetUsd: number | null,
  sessionSpikeTokensPerMin: number | null,
): Promise<BudgetSettings> {
  if (!isTauriRuntime()) {
    return { dailyCostBudgetUsd, sessionSpikeTokensPerMin };
  }
  return invoke<BudgetSettings>("set_budget_settings", {
    dailyCostBudgetUsd,
    sessionSpikeTokensPerMin,
  });
}

export async function onBudgetAlert(callback: (event: BudgetAlertEvent) => void) {
  return isTauriRuntime()
    ? listen<BudgetAlertEvent>("budget-alert", (e) => callback(e.payload))
    : () => {};
}

export async function onSessionSpikeAlert(
  callback: (event: SessionSpikeAlertEvent) => void,
) {
  return isTauriRuntime()
    ? listen<SessionSpikeAlertEvent>("session-spike-alert", (e) => callback(e.payload))
    : () => {};
}
