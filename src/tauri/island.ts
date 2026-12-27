import { getReadingPrefs, fitPanelHeight } from "../readingPrefs";
import { invoke, } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import { isWindowsTauriRuntime } from "./runtime";
import { getDemoMode, getDemoSnapshot } from "../demoSnapshot";
import { normalizeSnapshot } from "./snapshot";
import type {
  IslandHoverChanged,
  IslandSnapshot,
} from "./types";
import { isTauriRuntime } from "./runtime";
/** Matches `uses_micro_island` in src-tauri (Windows-only micro island). */
export function usesMicroIslandSync(): boolean {
  return isWindowsTauriRuntime();
}

export type WindowsPetSize = "small" | "medium" | "large";

export const WINDOWS_PET_SIZES: Record<WindowsPetSize, number> = {
  small: 76,
  medium: 96,
  large: 120,
};

export interface WindowsPetPosition {
  x: number;
  y: number;
}

export interface WindowsPetSettings {
  size: WindowsPetSize;
  snapToEdge: boolean;
  position: WindowsPetPosition | null;
}

export interface WindowsPetDragOrigin {
  windowX: number;
  windowY: number;
  cursorX: number;
  cursorY: number;
  expanded: boolean;
}

const DEFAULT_WINDOWS_PET_SETTINGS: WindowsPetSettings = {
  size: "medium",
  snapToEdge: true,
  position: null,
};

export async function getWindowsPetSettings(): Promise<WindowsPetSettings> {
  if (!isTauriRuntime()) {
    return DEFAULT_WINDOWS_PET_SETTINGS;
  }
  return invoke<WindowsPetSettings>("get_windows_pet_settings");
}

export async function setWindowsPetSize(size: WindowsPetSize): Promise<WindowsPetSettings> {
  if (!isTauriRuntime()) {
    return { ...DEFAULT_WINDOWS_PET_SETTINGS, size };
  }
  return invoke<WindowsPetSettings>("set_windows_pet_size", { size });
}

export async function setWindowsPetSnapToEdge(enabled: boolean): Promise<WindowsPetSettings> {
  if (!isTauriRuntime()) {
    return { ...DEFAULT_WINDOWS_PET_SETTINGS, snapToEdge: enabled };
  }
  return invoke<WindowsPetSettings>("set_windows_pet_snap_to_edge", { enabled });
}

export async function resetWindowsPetPosition(): Promise<WindowsPetSettings> {
  if (!isTauriRuntime()) {
    return DEFAULT_WINDOWS_PET_SETTINGS;
  }
  return invoke<WindowsPetSettings>("reset_windows_pet_position");
}

export function getWindowsPetDragOrigin(): Promise<WindowsPetDragOrigin> {
  return invoke<WindowsPetDragOrigin>("get_windows_pet_drag_origin");
}

export function moveWindowsPetWindow(
  origin: WindowsPetDragOrigin,
  persist = false,
): Promise<WindowsPetPosition> {
  return invoke<WindowsPetPosition>("move_windows_pet_window", {
    origin,
    persist,
  });
}

export async function setWindowsPetDragging(dragging: boolean): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("set_windows_pet_dragging", { dragging });
}

export async function setWindowsPetBadgeState(hasReminders: boolean): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("set_windows_pet_badge_state", { hasReminders });
}

export async function showWindowsPetContextMenu(): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("show_windows_pet_context_menu");
}

export async function onWindowsPetSettingsChanged(
  callback: (settings: WindowsPetSettings) => void,
) {
  if (!isTauriRuntime()) {
    return () => undefined;
  }
  return listen<WindowsPetSettings>("windows-pet-settings-changed", (event) =>
    callback(event.payload),
  );
}

export async function setImeActive(active: boolean) {
  if (!isTauriRuntime()) {
    return;
  }

  return invoke<void>("set_ime_active", { active });
}

export type IslandWindowMode = "micro" | "compact" | "expanded" | "dormant";

export interface IslandLayoutMetrics {
  compactWidth?: number;
  compactLeftWidth?: number;
  expandedWingLeft?: number;
  expandedWingRight?: number;
}

export interface IslandPresentationOptions extends IslandLayoutMetrics {
  mode: IslandWindowMode;
  expandedIdle?: boolean;
  expandedPlan?: boolean;
  expandedSettings?: boolean;
  animate?: boolean;
  snap?: boolean;
  durationMs?: number;
  transitionId?: number;
}

export interface IslandPresentationSettled {
  mode: IslandWindowMode;
  transitionId: number;
  petOriginX?: number;
  petOriginY?: number;
}

export type IslandPresentationReveal = IslandPresentationSettled;

let transitionSequence = 0;
export function nextIslandTransitionId(): number {
  return ++transitionSequence;
}

export async function setIslandPresentation(options: IslandPresentationOptions) {
  if (!isTauriRuntime()) return;
  return invoke<void>("set_island_presentation", {
    animate: true,
    snap: false,
    ...options,
    ...(options.expandedSettings ? { panelHeight: fitPanelHeight(getReadingPrefs().height) } : {}),
    transitionId: options.transitionId ?? nextIslandTransitionId(),
  });
}

/** Metrics persistence never changes presentation, including reduced motion. */
export async function updateIslandLayoutMetrics(metrics: IslandLayoutMetrics) {
  if (!isTauriRuntime()) return;
  return invoke<void>("update_island_layout_metrics", { ...metrics });
}

/** Cosmetic window pulse for the file-station choreography: grow/shrink the
 *  island by `widthDelta` x `heightDelta` logical points (top edge pinned),
 *  spring out over `outMs` and ease back over `backMs`. Fire-and-forget; the
 *  native side aborts any running pulse when a presentation change starts. */
export async function pulseIslandShape(options: {
  widthDelta?: number;
  heightDelta?: number;
  outMs?: number;
  backMs?: number;
}) {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("pulse_island_shape", {
    widthDelta: options.widthDelta ?? 0,
    heightDelta: options.heightDelta ?? 0,
    outMs: options.outMs,
    backMs: options.backMs,
  });
}

export async function usesMicroIsland(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }

  return invoke<boolean>("uses_micro_island");
}

/** Persist compact layout metrics without triggering a native window animation. */
export async function setCompactLayout(
  compactWidth: number,
  compactLeftWidth: number,
) {
  if (!isTauriRuntime()) {
    return;
  }

  return updateIslandLayoutMetrics({ compactWidth, compactLeftWidth });
}

export interface NotchMetrics {
  hasNotch: boolean;
  width: number;
  height: number;
  leftAreaWidth?: number;
  rightAreaWidth?: number;
  /** Notch bottom corner radius (logical px) for the collapsed capsule. */
  cornerRadius?: number;
}

export async function getNotchMetrics(): Promise<NotchMetrics> {
  if (isTauriRuntime()) {
    return invoke<NotchMetrics>("get_notch_metrics");
  }

  if (getDemoMode() === "compact" || getDemoMode() === "gif") {
    return {
      hasNotch: true,
      width: 220,
      height: 38,
      leftAreaWidth: 120,
      rightAreaWidth: 120,
      cornerRadius: 10,
    };
  }

  return { hasNotch: false, width: 0, height: 0 };
}

export async function onSnapshotChanged(callback: (snapshot: IslandSnapshot) => void) {
  if (!isTauriRuntime()) {
    return () => undefined;
  }

  return listen<IslandSnapshot>("snapshot-changed", (event) =>
    callback(normalizeSnapshot(event.payload)),
  );
}

export async function onIslandHoverChanged(callback: (state: IslandHoverChanged) => void) {
  if (!isTauriRuntime()) {
    return () => undefined;
  }

  return listen<IslandHoverChanged>("island-hover-changed", (event) => callback(event.payload));
}

/** Why the island was opened. "summon" comes from the global hotkey and
 * toggles (press again to collapse, no idle auto-collapse); every other
 * opener keeps the expand-then-idle-collapse behavior. */
export type IslandOpenSource = "summon" | "focus";

export async function onIslandOpenRequested(
  callback: (source: IslandOpenSource) => void,
) {
  if (!isTauriRuntime()) {
    return () => undefined;
  }

  return listen<string | null>("island-open-requested", (event) =>
    callback(event.payload === "summon" ? "summon" : "focus"),
  );
}

/** Fires when macOS rearranges displays (plug/unplug, resolution change) and
 * the native notch metrics changed. Payload mirrors `get_notch_metrics`. */
export async function onNotchMetricsChanged(
  callback: (notch: NotchMetrics) => void | Promise<void>,
) {
  if (!isTauriRuntime()) {
    return () => undefined;
  }

  return listen<NotchMetrics>("notch-metrics-changed", (event) =>
    callback(event.payload),
  );
}

/** Fires mid-flight when an expanding island clears the reveal threshold so
 *  panel content can materialize smoothly while the native spring settles. */
export async function onIslandPresentationReveal(
  callback: (event: IslandPresentationReveal) => void | Promise<void>,
) {
  if (!isTauriRuntime()) {
    return () => undefined;
  }

  return listen<IslandPresentationReveal>("island-presentation-reveal", (event) =>
    callback(event.payload),
  );
}

/** Fires when the native window animation finishes or snaps to its target. */
export async function onIslandPresentationSettled(
  callback: (event: IslandPresentationSettled) => void | Promise<void>,
) {
  if (!isTauriRuntime()) {
    return () => undefined;
  }

  return listen<IslandPresentationSettled>("island-presentation-settled", (event) =>
    callback(event.payload),
  );
}
