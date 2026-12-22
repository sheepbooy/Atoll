import { useSyncExternalStore } from "react";

const storageKey = "atoll.reading.v1";
const defaults = { height: 680, opacity: 78, blur: 14, black: false, contrast: false };
export type ReadingPrefs = typeof defaults;
export function fitPanelHeight(value: number) {
  const available = typeof screen !== "undefined" && screen.availHeight || 960;
  return Math.round(Math.max(420, Math.min(value, available - 56, 900)));
}

function load(): ReadingPrefs {
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey) || "{}");
    return {
      height: Number.isFinite(saved.height) ? Math.min(900, Math.max(420, saved.height)) : defaults.height,
      opacity: Number.isFinite(saved.opacity) ? Math.min(100, Math.max(0, saved.opacity)) : defaults.opacity,
      blur: Number.isFinite(saved.blur) ? Math.min(32, Math.max(0, saved.blur)) : defaults.blur,
      black: saved.black === true,
      contrast: saved.contrast === true,
    };
  } catch { return defaults; }
}

let prefs = load();
const listeners = new Set<() => void>();
const subscribe = (fn: () => void) => { listeners.add(fn); return () => { listeners.delete(fn); }; };
export const getReadingPrefs = () => prefs;
export function useReadingPrefs() {
  return useSyncExternalStore(subscribe, getReadingPrefs);
}
export function changeReadingPrefs(change: Partial<ReadingPrefs>, persist = true) {
  prefs = { ...prefs, ...change };
  if (persist) {
    try { localStorage.setItem(storageKey, JSON.stringify(prefs)); } catch { /* keep in memory */ }
  }
  listeners.forEach(fn => fn());
}
