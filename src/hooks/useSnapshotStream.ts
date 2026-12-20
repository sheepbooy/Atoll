// Snapshot ingestion: initial load, event-stream subscription, capture-mode
// handlers, and the applySnapshot merge used by every consumer of fresh
// backend state. Extracted from App.tsx; behavior unchanged.
import type { Dispatch, SetStateAction } from "react";
import { useEffect, useRef } from "react";
import {
  captureProvideScreenshot,
  getSnapshot,
  normalizeSnapshot,
  onCaptureCollapseRequested,
  onCaptureOpenHooksRequested,
  onCaptureScreenshotRequested,
  onSnapshotChanged,
  setIslandPresentation,
  type IslandSnapshot,
} from "../tauri";
import { manageAsyncUnlisten } from "../asyncUnlisten";
import { mergeHookHealthPreferReady } from "../hookHealth";
import { isPlanModeCommand, snapshotHasPlanPending } from "../planMode";
import type { PanelView } from "../appTypes";
import type { PresentationPhase } from "../islandPresentation";

interface UseSnapshotStreamOptions {
  autoExpandApprovals?: boolean;
  snapshotRef: { current: IslandSnapshot };
  setSnapshot: Dispatch<SetStateAction<IslandSnapshot>>;
  phaseRef: { current: PresentationPhase };
  expandIsland: () => void;
  scheduleIdleCollapse: () => void;
  frozenCollapseWidthRef: { current: number | null };
  collapseIsland: (skipAnimation?: boolean) => void;
  openHooksPage: (page: "home") => void;
  suppressHoverExpandRef: { current: boolean };
  dismissedPlanRequestIdsRef: { current: Set<string> | null };
  panelViewRef: { current: PanelView };
  collapsedModeRef: { current: "micro" | "compact" | "dormant" };
  collapsedWindowWidthRef: { current: number };
  compactLeftPaneWidthRef: { current: number };
  setHookHealthHydrated: (hydrated: boolean) => void;
}

export function useSnapshotStream({
  autoExpandApprovals = true,
  snapshotRef,
  setSnapshot,
  phaseRef,
  expandIsland,
  scheduleIdleCollapse,
  frozenCollapseWidthRef,
  collapseIsland,
  openHooksPage,
  suppressHoverExpandRef,
  dismissedPlanRequestIdsRef,
  panelViewRef,
  collapsedModeRef,
  collapsedWindowWidthRef,
  compactLeftPaneWidthRef,
  setHookHealthHydrated,
}: UseSnapshotStreamOptions) {
  const snapshotLoadSeqRef = useRef(0);
  const autoExpandApprovalsRef = useRef(autoExpandApprovals);
  autoExpandApprovalsRef.current = autoExpandApprovals;

  function maybeExpandApprovals(snapshot: IslandSnapshot) {
    if (!autoExpandApprovalsRef.current || snapshot.pendingCount === 0) return;
    const pending = snapshot.recent.filter(request => request.status === "pending");
    const dismissed = dismissedPlanRequestIdsRef.current;
    const allDismissed = dismissed !== null && pending.length > 0 && pending.every(
      request => isPlanModeCommand(request.command) && dismissed.has(request.id),
    );
    if (!allDismissed) expandIsland();
  }

  // A startup snapshot can arrive before the persisted reminder mode does.
  useEffect(() => {
    if (autoExpandApprovals) maybeExpandApprovals(snapshotRef.current);
  }, [autoExpandApprovals]);

  function applySnapshot(
    nextSnapshot: IslandSnapshot,
    options?: { mergeHookHealth?: boolean },
  ) {
    const normalized = normalizeSnapshot(nextSnapshot);
    const hookHealth = options?.mergeHookHealth
      ? mergeHookHealthPreferReady(
          snapshotRef.current.hookHealth,
          normalized.hookHealth,
        )
      : normalized.hookHealth;
    const merged = { ...normalized, hookHealth };
    // Fast revision check skips deep serialization when nothing changed.
    const prev = snapshotRef.current;
    if (
      typeof merged.revision === "number" &&
      merged.revision > 0 &&
      prev.revision === merged.revision &&
      prev.pendingCount === merged.pendingCount &&
      JSON.stringify(prev.hookHealth) === JSON.stringify(merged.hookHealth)
    ) {
      return;
    }
    if (
      prev.revision === merged.revision &&
      JSON.stringify(prev) === JSON.stringify(merged)
    ) {
      return;
    }
    snapshotRef.current = merged;
    if (phaseRef.current === "opening" || phaseRef.current === "closing") {
      // Hook health must update immediately after install — waiting for the
      // presentation transition leaves the header logo stuck in the dead state.
      setSnapshot((previous) => ({
        ...previous,
        hookHealth: merged.hookHealth,
        online: merged.online,
        sessions: merged.sessions,
        dailyTokens: merged.dailyTokens,
        activeSessionTokens: merged.activeSessionTokens,
        pendingCount: merged.pendingCount,
        archivedCount: merged.archivedCount,
        recent: merged.recent,
        activeRequest: merged.activeRequest,
      }));
      return;
    }
    setSnapshot(merged);

    if (merged.pendingCount > 0) {
      maybeExpandApprovals(merged);
    } else {
      // Every request resolved: forget the dismissed batch so the next plan
      // notification opens the island again.
      dismissedPlanRequestIdsRef.current = null;
      const collapseInFlight = frozenCollapseWidthRef.current !== null;
      if (!collapseInFlight) {
        scheduleIdleCollapse();
      }
    }
  }

  function invalidatePendingSnapshotLoads() {
    snapshotLoadSeqRef.current += 1;
  }

  useEffect(() => {
    const loadSnapshot = () => {
      const seq = snapshotLoadSeqRef.current;
      getSnapshot()
        .then((nextSnapshot) => {
          if (seq !== snapshotLoadSeqRef.current) return;
          applySnapshot(nextSnapshot, { mergeHookHealth: true });
          setHookHealthHydrated(true);
        })
        .catch(() => undefined);
    };

    const refreshHookHealth = () => {
      getSnapshot()
        .then((nextSnapshot) => {
          applySnapshot(nextSnapshot, { mergeHookHealth: true });
          setHookHealthHydrated(true);
        })
        .catch(() => undefined);
    };

    loadSnapshot();
    const retryTimer = window.setTimeout(refreshHookHealth, 750);
    const unsubscribe = manageAsyncUnlisten(
      onSnapshotChanged((nextSnapshot) => {
        applySnapshot(nextSnapshot, { mergeHookHealth: true });
        setHookHealthHydrated(true);
      }),
    );
    const unsubscribeCapture = manageAsyncUnlisten(
      onCaptureCollapseRequested(() => {
        collapseIsland(true);
      }),
    );
    const unsubscribeCaptureHooks = manageAsyncUnlisten(
      onCaptureOpenHooksRequested(() => {
        getSnapshot()
          .then(applySnapshot)
          .catch(() => undefined)
          .finally(() => {
            openHooksPage("home");
            suppressHoverExpandRef.current = false;
            expandIsland();
          });
      }),
    );
    const unsubscribeScreenshot = manageAsyncUnlisten(
      onCaptureScreenshotRequested(async () => {
        const stage = document.querySelector<HTMLElement>(".stage");
        if (!stage) return;

        const phase = phaseRef.current;
        if (phase === "compact" && collapsedModeRef.current !== "dormant") {
          await setIslandPresentation({
            mode: "compact",
            compactWidth: collapsedWindowWidthRef.current,
            compactLeftWidth: compactLeftPaneWidthRef.current,
            animate: false,
            snap: true,
          });
        } else if (phase === "expanded") {
          const idleExpanded =
            snapshotRef.current.pendingCount === 0 &&
            snapshotRef.current.sessions.length === 0;
          const planExpanded = snapshotHasPlanPending(snapshotRef.current);
          const settingsExpanded =
            panelViewRef.current.kind === "settings" ||
            panelViewRef.current.kind === "clipboard" ||
            panelViewRef.current.kind === "fileStation" ||
            panelViewRef.current.kind === "history";
          await setIslandPresentation({
            mode: "expanded",
            compactWidth: collapsedWindowWidthRef.current,
            expandedIdle: idleExpanded,
            compactLeftWidth: compactLeftPaneWidthRef.current,
            animate: false,
            snap: true,
            expandedPlan: planExpanded && !settingsExpanded,
            expandedSettings: settingsExpanded,
          });
        }

        await new Promise<void>((resolve) => {
          requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
        });
        await new Promise<void>((resolve) => window.setTimeout(resolve, 120));

        try {
          const { toPng } = await import("html-to-image");
          const dataUrl = await toPng(stage, {
            pixelRatio: window.devicePixelRatio || 2,
            backgroundColor: "#0a0b0d",
            cacheBust: true,
          });
          const base64 = dataUrl.slice(dataUrl.indexOf(",") + 1);
          await captureProvideScreenshot(base64);
        } catch (error) {
          console.error("[Atoll] capture screenshot failed", error);
        }
      }),
    );

    return () => {
      snapshotLoadSeqRef.current += 1;
      window.clearTimeout(retryTimer);
      unsubscribe();
      unsubscribeCapture();
      unsubscribeCaptureHooks();
      unsubscribeScreenshot();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return { applySnapshot, invalidatePendingSnapshotLoads };
}
