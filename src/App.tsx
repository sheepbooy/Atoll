import { PanelGrip } from "./components/ReadingControls";
import { useReadingPrefs, fitPanelHeight } from "./readingPrefs";
import { MascotEnvironmentProvider } from "./mascotMotion";
import type { ObservedTurn } from "./sessionWorkspace";
import { useAgentActivity } from "./hooks/useAgentActivity";
import { useReminders } from "./hooks/useReminders";
import { useReminderPresentation } from "./hooks/useReminderPresentation";
import { RemindersView } from "./RemindersView";
import { OccurrenceItems } from "./components/ReminderItems";
import { pendingReminderOccurrences } from "./reminderFormat";
import { onFocusSessionEnded, updateReminder } from "./tauri/reminders";
import { TurnSummaryToast } from "./components/TurnSummaryToast";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  CSSProperties,
} from "react";
import {
  useTranslation,
} from "react-i18next";
import {
  getSnapshot,
  getWindowsPetSettings,
  setWindowsPetSize,
  setWindowsPetSnapToEdge,
  resetWindowsPetPosition,
  setWindowsPetBadgeState,
  onWindowsPetSettingsChanged,
  WINDOWS_PET_SIZES,
  sendMediaCommand,
  getClipboardHistory,
  copyStagedPathsToClipboard,
  pulseIslandShape,
  setIslandPresentation,
  updateIslandLayoutMetrics,
  setPreferredMonitor,
  openAgentApp,
  stageClipboardEntries,
  onIslandPresentationSettled,
  onTurnSummary,
  onBudgetAlert,
  onSessionSpikeAlert,
  type IslandSnapshot,
  type PermissionRequest,
  type TurnSummaryEvent,
  type WindowsPetSize,
} from "./tauri";
import { manageAsyncUnlisten } from "./asyncUnlisten";
import {
  analyzeHookHealth,
  deriveHeaderLogoDisplay,
  hookAttentionTitle,
  type HeaderLogoDisplay,
} from "./hookHealth";
import {
  seedConfiguredFromHookHealth,
} from "./hookAgentsConfigured";
import {
  NowPlayingCard,
} from "./NowPlayingCard";
import { LyricsMarquee, lyricsMatchTrack } from "./LyricsMarquee";
import {
  deriveAppLogoState,
  deriveAtollActivity,
} from "./logoStates";
import { useAtollReaction } from "./useAtollReaction";
import { useFileStation } from "./hooks/useFileStation";
import { flyCopyGlyph, playIslandShape, type CancelMotion } from "./islandShape";
import { prefersReducedMotion } from "./animationTiming";
import { AtollLogo } from "./AtollLogo";
import { stashBellyLevel } from "./fileStationTiers";
import {
  computeMicroWindowWidth,
} from "./compactLayout";
import {
  getDemoMode,
  isFileStationDemoMode,
  isGifCaptureMode,
  shouldAutoExpandDemo,
} from "./demoSnapshot";
import {
  type AgentKind,
} from "./appTypes";
import {
  clampCompactIconLimit,
} from "./settingsStorage";
import {
  initialSnapshot,
} from "./snapshotDefaults";
import {
  collapsedBandHeight,
  usesLargePanel,
} from "./islandLayout";
import {
  assessRequestRisk,
} from "./riskAssess";
import {
  isPlanModeCommand,
  snapshotHasPlanPending,
} from "./planMode";
import {
  UpdateNotice,
} from "./components/UpdateNotice";
import { useEnergyMode } from "./hooks/useEnergyMode";
import { useUpdater } from "./hooks/useUpdater";
import { useLyrics } from "./hooks/useLyrics";
import { useClipboardHistory } from "./hooks/useClipboardHistory";
import { useNowPlaying } from "./hooks/useNowPlaying";
import { useBluetoothBattery } from "./hooks/useBluetoothBattery";
import { devicesWithBattery as bluetoothDevicesWithBattery } from "./BluetoothBatteryRing";






import { useDisplayAndSettingsPrefs } from "./hooks/useDisplayAndSettingsPrefs";
import { useSalaryRecorder } from "./hooks/useSalaryRecorder";
import { useHookInstaller } from "./hooks/useHookInstaller";
import { useApprovals } from "./hooks/useApprovals";
import { usePanelNavigation } from "./hooks/usePanelNavigation";
import { useIslandPresentation } from "./hooks/useIslandPresentation";
import { useSnapshotStream } from "./hooks/useSnapshotStream";
import { useSessionActions } from "./hooks/useSessionActions";
import { usePricingData } from "./hooks/usePricingData";
import { useAppSettings } from "./hooks/useAppSettings";
import { useCompactLayout } from "./hooks/useCompactLayout";
import { useUsageSummary } from "./hooks/useUsageSummary";
import { useStashChoreography } from "./hooks/useStashChoreography";
import { useImeSync } from "./hooks/useImeSync";
import { useNativePresentationSync } from "./hooks/useNativePresentationSync";
import { deriveIslandChromeFlags } from "./islandChromeFlags";
import { useAgentTheater } from "./hooks/useAgentTheater";
import { IslandHeader } from "./components/IslandHeader";
import { WindowsPetStage } from "./components/WindowsPetStage";
import { ArtworkBackdrop } from "./components/ArtworkBackdrop";
import { IslandPanelRouter } from "./components/IslandPanelRouter";

export function App() {
  const { t, i18n: i18nInstance } = useTranslation();
  const { t: tSettings } = useTranslation("settings");
  const reading = useReadingPrefs();
  const [snapshot, setSnapshot] = useState<IslandSnapshot>(initialSnapshot);
  const snapshotRef = useRef(initialSnapshot);
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);
  const [turns, setTurns] = useState<ObservedTurn[]>([]);
  const [turnSummary, setTurnSummary] = useState<TurnSummaryEvent | null>(null);
  const [focusEndedToast, setFocusEndedToast] = useState<string | null>(null);

  useEffect(() => {
    let hideTimer: number | undefined;
    const dispose = manageAsyncUnlisten(
      onTurnSummary((event) => {
        const turn = { ...event, receivedAt: Date.now() };
        setTurns(previous => [turn, ...previous.slice(0, 199)]);
        if (event.silent) return;
        setTurnSummary(event);
        if (hideTimer !== undefined) window.clearTimeout(hideTimer);
        hideTimer = window.setTimeout(() => setTurnSummary(null), 4500);
      }),
    );
    return () => {
      if (hideTimer !== undefined) window.clearTimeout(hideTimer);
      dispose();
    };
  }, []);

  useEffect(() => {
    let hideTimer: number | undefined;
    const dispose = manageAsyncUnlisten(
      onFocusSessionEnded((summary) => {
        setFocusEndedToast(
          t("turnSummary.focusEnded", {
            turns: summary.completedTurns,
            deferred: summary.deferredApprovals,
          }),
        );
        if (hideTimer !== undefined) window.clearTimeout(hideTimer);
        hideTimer = window.setTimeout(() => setFocusEndedToast(null), 5000);
      }),
    );
    return () => {
      if (hideTimer !== undefined) window.clearTimeout(hideTimer);
      dispose();
    };
  }, [t]);

  useEffect(() => {
    let hideTimer: number | undefined;
    const show = (text: string) => {
      setFocusEndedToast(text);
      if (hideTimer !== undefined) window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(() => setFocusEndedToast(null), 5500);
    };
    const disposeBudget = manageAsyncUnlisten(
      onBudgetAlert((alert) => {
        show(
          t(
            alert.level === "exceeded"
              ? "turnSummary.budgetExceeded"
              : "turnSummary.budgetWarning",
            {
              current: alert.currentUsd.toFixed(2),
              budget: alert.budgetUsd.toFixed(2),
            },
          ),
        );
      }),
    );
    const disposeSpike = manageAsyncUnlisten(
      onSessionSpikeAlert((spike) => {
        show(
          t("turnSummary.sessionSpike", {
            rate: spike.tokensPerMin.toLocaleString(),
            threshold: spike.threshold.toLocaleString(),
          }),
        );
      }),
    );
    return () => {
      if (hideTimer !== undefined) window.clearTimeout(hideTimer);
      disposeBudget();
      disposeSpike();
    };
  }, [t]);
  const menuOpenRef = useRef(false);
  menuOpenRef.current = menuOpen;
  const {
    language,
    approvalNoticeMode,
    approvalNoticeModeHydrated,
    globalShortcutView,
    offlineMode,
    offlineReady,
    handleChangeLanguage,
    handleChangeApprovalNoticeMode,
    handleChangeGlobalShortcutConfig,
    handleChangeOfflineMode,
    handleExportDiagnostics,
  } = useAppSettings();
  const {
    updateState,
    updateNotice,
    updateAvailable,
    updateVersion,
    updateDownloading,
    updateDownloadProgress,
    updateChecking,
    dismissUpdateNotice,
    handleCheckForUpdates,
    handleInstallUpdate,
  } = useUpdater({ closeMenu: () => setMenuOpen(false), offlineMode: !offlineReady || offlineMode });

  const [sessionRequests, setSessionRequests] = useState<PermissionRequest[]>([]);

  const {
    clipboardHistory,
    clipboardEnabled,
    clipboardLimit,
    clipboardAutoStage,
    clipboardSensitiveFilter,
    setClipboardHistory,
    handleChangeClipboardEnabled,
    handleChangeClipboardLimit,
    handleChangeClipboardAutoStage,
    handleChangeClipboardSensitiveFilter,
  } = useClipboardHistory();
  const {
    nowPlayingTrack,
    mediaCardEnabled,
    artworkBackdropEnabled,
    artworkIsDark,
    artworkWashUrl,
    handleChangeMediaCardEnabled,
    handleChangeArtworkBackdropEnabled,
  } = useNowPlaying();
  const {
    bluetoothDevices,
    cardEnabled: bluetoothCardEnabled,
    alertEnabled: bluetoothAlertEnabled,
    alertThreshold: bluetoothAlertThreshold,
    handleChangeCardEnabled: handleChangeBluetoothCardEnabled,
    handleChangeAlertEnabled: handleChangeBluetoothAlertEnabled,
    handleChangeAlertThreshold: handleChangeBluetoothAlertThreshold,
  } = useBluetoothBattery();
  const {
    maxCompactIcons,
    setMaxCompactIcons,
    retentionMinutes,
    setRetentionMinutes,
    subagentRetentionMinutes,
    setSubagentRetentionMinutes,
    maxSubagentDisplay,
    setMaxSubagentDisplay,
    idleIntervalMin,
    setIdleIntervalMin,
    idleDurationMin,
    setIdleDurationMin,
    foldedCounterDisplay,
    setFoldedCounterDisplay,
    compactIndicator,
    setCompactIndicatorState,
    expandedCounterDisplay,
    setExpandedCounterDisplay,
    settingsBadgeDisplay,
    setSettingsBadgeDisplay,
    heatmapDisplay,
    setHeatmapDisplay,
    salarySettings,
    setSalarySettings,
    preferredMonitorName,
    setPreferredMonitorNameState,
  } = useDisplayAndSettingsPrefs();

  // Persist observed daily earnings while any surface displays salary mode.
  const anySalaryDisplay =
    foldedCounterDisplay === "salary" ||
    expandedCounterDisplay === "salary" ||
    settingsBadgeDisplay === "salary" ||
    heatmapDisplay === "salary";
  useSalaryRecorder(salarySettings, anySalaryDisplay);

  const [hookHealthHydrated, setHookHealthHydrated] = useState(false);
  const sessions = snapshot.sessions;
  const { reminders, setReminders, reminderError, dueReminders, clearDueReminders } = useReminders();
  const reminderHoldRef = useRef(false);
  const compactUtilityRef = useRef(false);
  const hasReminders = reminders.reminders.some(r => r.enabled && r.dueAt != null) || reminders.occurrences.some(o => o.completedAt == null);
  compactUtilityRef.current = hasReminders;
  const [reminderAlertBusy, setReminderAlertBusy] = useState(false);
  const reminderAlertBusyRef = useRef(false);
  const [reminderAlertError, setReminderAlertError] = useState("");
  const [reminderSaved, setReminderSaved] = useState(false);
  useEffect(() => { if (!reminderSaved) return; const timer = window.setTimeout(() => setReminderSaved(false), 1800); return () => window.clearTimeout(timer); }, [reminderSaved]);

  function refreshClipboardHistory() {
    getClipboardHistory()
      .then(setClipboardHistory)
      .catch(() => undefined);
  }

  const fsmRef = useRef<{
    expandIsland: () => void;
    ensureExpandedSettingsPresentation: () => void;
  } | null>(null);

  // Layout mirrors (assigned after the cascade memos below; the FSM reads
  // them from event handlers, so they only need to exist before that call).
  const collapsedModeRef = useRef<"micro" | "compact" | "dormant">("compact");
  const collapsedWindowWidthRef = useRef(0);
  const compactLeftPaneWidthRef = useRef(0);
  const microPresentationWidthRef = useRef(computeMicroWindowWidth("medium"));
  const [windowsPetSize, setWindowsPetSizeState] = useState<WindowsPetSize>("medium");
  const [windowsPetSnapToEdge, setWindowsPetSnapToEdgeState] = useState(true);

  const {
    panelView,
    panelViewRef,
    setPanelView,
    setNavDirection,
    navigationSeqRef,
    hooksBackTarget,
    tokensBackTarget,
    usageBackTarget,
    navDirection,
    panelAnimKey,
    panelExiting,
    openBoard,
    navigateToSession,
    navigateToSubagent,
    navigateToSubagentList,
    navigateBack,
    handleOpenTokensFromCounter,
    handleOpenTokensFromSettings,
    navigateBackFromTokens,
    handleOpenUsageFromSettings,
    navigateBackFromUsage,
    handleOpenClipboard,
    handleOpenFileStation,
    handleOpenHistory,
    handleOpenSettings,
    openSettingsSubpage,
    navigateBackToSettingsMain,
    openHooksPage,
    handleOpenHooks,
    handleOpenHooksFromSettings,
    navigateBackFromHooks,
    tryBeginPanelExit,
    cancelPanelExit,
    clearPanelExitTimer,
  } = usePanelNavigation({
    sessions,
    setSessionRequests,
    expandIsland: () => fsmRef.current!.expandIsland(),
    ensureExpandedSettingsPresentation: () =>
      fsmRef.current!.ensureExpandedSettingsPresentation(),
    refreshClipboardHistory,
    closeMenu: () => setMenuOpen(false),
  });

  const {
    presentationReady,
    openingRevealReady,
    petOrigin,
    setPetOrigin,
    petMorphPhase,
    phase,
    phaseRef,
    supportsMicroIsland,
    foldedIslandSize,
    notchMetrics,
    notchMetricsHydrated,
    usesMicroIslandRef,
    frozenCollapseWidthRef,
    suppressHoverExpandRef,
    dismissedPlanRequestIdsRef,
    lastNativePresentationKeyRef,
    artworkBackdropOrigin,
    artworkBackdropRevealed,
    artworkBackdropExitFade,
    artworkBackdropOriginRef,
    compactMediaThumbRef,
    expandIsland,
    setFileDragActive,
    setWindowDragActive,
    collapseIsland,
    scheduleIdleCollapse,
    clearIdleTimer,
    shrinkToMicro,
    handleChangeFoldedIslandSize,
    refreshNotchMetrics,
    ensureExpandedSettingsPresentation,
    syncNativeIslandPresentation,
    handlePointerEnter,
    handlePointerLeave,
    handleIslandClick,
    handleIslandFocus,
    handleIslandBlur,
    handleControlMouseDown,
    startWindowDrag,
  } = useIslandPresentation({
    reminderHoldRef, compactUtilityRef,
    snapshotRef,
    setSnapshot,
    collapsedModeRef,
    collapsedWindowWidthRef,
    compactLeftPaneWidthRef,
    microPresentationWidthRef,
    panelViewRef,
    navigationSeqRef,
    setPanelView,
    setNavDirection,
    tryBeginPanelExit,
    cancelPanelExit,
    clearPanelExitTimer,
    closeMenu: () => setMenuOpen(false),
  });
  const { lyricsData, playbackPosition, lyricsEnabled, handleChangeLyricsEnabled } = useLyrics({
    positionEnabled: (phase === "expanded" && (mediaCardEnabled || supportsMicroIsland)) || (!notchMetrics.hasNotch && phase !== "expanded" && phase !== "opening" && phase !== "closing" && phase !== "micro"),
  });
  useEffect(() => {
    if (!supportsMicroIsland) return;
    const applyPetSettings = (settings: {
      size: WindowsPetSize;
      snapToEdge: boolean;
      position: { x: number; y: number } | null;
    }) => {
      setWindowsPetSizeState(settings.size);
      setWindowsPetSnapToEdgeState(settings.snapToEdge);
      const pos = settings.position;
      setPetOrigin(
        pos
          ? { x: pos.x >= 0.5 ? 0.9 : 0.1, y: pos.y >= 0.5 ? 0.85 : 0.15 }
          : { x: 0.9, y: 0.85 },
      );
    };
    let cancelled = false;
    getWindowsPetSettings()
      .then((settings) => {
        if (cancelled) return;
        applyPetSettings(settings);
      })
      .catch(() => undefined);
    const dispose = manageAsyncUnlisten(
      onWindowsPetSettingsChanged(applyPetSettings),
    );
    return () => {
      cancelled = true;
      dispose();
    };
  }, [supportsMicroIsland]);
  useEffect(() => {
    if (!supportsMicroIsland) return;
    void setWindowsPetBadgeState(hasReminders).catch(() => undefined);
  }, [supportsMicroIsland, hasReminders]);
  const handleChangePetSize = useCallback((size: WindowsPetSize) => {
    setWindowsPetSizeState(size);
    void setWindowsPetSize(size)
      .then((settings) => {
        setWindowsPetSizeState(settings.size);
        setWindowsPetSnapToEdgeState(settings.snapToEdge);
      })
      .catch(() => undefined);
  }, []);
  const handleChangePetSnapToEdge = useCallback((enabled: boolean) => {
    setWindowsPetSnapToEdgeState(enabled);
    void setWindowsPetSnapToEdge(enabled)
      .then((settings) => {
        setWindowsPetSizeState(settings.size);
        setWindowsPetSnapToEdgeState(settings.snapToEdge);
      })
      .catch(() => undefined);
  }, []);
  const handleResetPetPosition = useCallback(() => {
    void resetWindowsPetPosition().catch(() => undefined);
  }, []);
  fsmRef.current = {
    expandIsland,
    ensureExpandedSettingsPresentation,
  };

  const { applySnapshot, invalidatePendingSnapshotLoads } = useSnapshotStream({
    autoExpandApprovals: !supportsMicroIsland || (approvalNoticeModeHydrated && approvalNoticeMode === "interrupt"),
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
  });

  const {
    handleQuit,
    handleArchiveAll,
    handleArchiveSession,
    handlePinSession,
    handleArchiveCompletedSubagents,
  } = useSessionActions({
    setMenuOpen,
    applySnapshot,
    panelViewRef,
    navigationSeqRef,
    setPanelView,
  });

  async function handleChangePreferredMonitor(name: string | null) {
    const previous = preferredMonitorName;
    setPreferredMonitorNameState(name);
    try {
      setPreferredMonitorNameState(await setPreferredMonitor(name));
    } catch (error) {
      console.error("[Atoll] set preferred monitor failed", error);
      setPreferredMonitorNameState(previous);
      return;
    }
    // The selector lives in the expanded settings panel: snap the island onto
    // the newly chosen display instead of waiting for the next transition.
    const settingsExpanded = usesLargePanel(panelViewRef.current);
    if (
      settingsExpanded &&
      (phaseRef.current === "expanded" || phaseRef.current === "opening")
    ) {
      const idleExpanded =
        snapshotRef.current.pendingCount === 0 &&
        snapshotRef.current.sessions.length === 0;
      const planExpanded = snapshotHasPlanPending(snapshotRef.current);
      await setIslandPresentation({
        mode: "expanded",
        compactWidth: collapsedWindowWidthRef.current,
        expandedIdle: idleExpanded,
        compactLeftWidth: compactLeftPaneWidthRef.current,
        animate: false,
        snap: true,
        expandedPlan: planExpanded && !settingsExpanded,
        expandedSettings: settingsExpanded,
      }).catch(() => undefined);
      // The new display may have different notch metrics; the snap re-derived
      // them on the backend, so mirror the refresh in the webview layout.
      await refreshNotchMetrics();
    }
  }

  const {
    hookBusy,
    hookInstallError,
    setHookInstallError,
    configuredHookAgents,
    setConfiguredHookAgents,
    applyHookInstallSnapshot,
    handleInstallClaudeHooks,
    handleInstallCodexHooks,
    handleInstallZcodeHooks,
    handleInstallGeminiHooks,
    handleAntigravityHooks,
    handleInstallOpencodeHooks,
    handleInstallDshHooks,
    handleInstallPiHooks,
    handleInstallCursorHooks,
    handleInstallAllHooks,
    handleUninstallClaudeHooks,
    handleUninstallCodexHooks,
    handleUninstallZcodeHooks,
    handleUninstallGeminiHooks,
    handleUninstallOpencodeHooks,
    handleUninstallDshHooks,
    handleUninstallPiHooks,
    handleUninstallCursorHooks,
    handleUninstallHooks,
    handleRemoveCompetingClaudeHooks,
  } = useHookInstaller({
    applySnapshot,
    snapshotRef,
    invalidatePendingSnapshotLoads,
    collapseIsland,
    markHookHealthHydrated: () => setHookHealthHydrated(true),
    closeMenu: () => setMenuOpen(false),
  });

  const {
    selectedAgent,
    setSelectedAgent,
    selectedAgentRef,
    pricingModels,
    setPricingModels,
    pricingRates,
    tabAgents,
    handleSelectAgent,
  } = usePricingData({
    snapshot,
    activeRequest: snapshot.activeRequest,
    panelView,
    navigationSeqRef,
    setPanelView,
  });

  const visibleRequestRef = useRef<PermissionRequest | null>(null);
  const { busyDecision, justResolved, mascotFeedback, resolveActive, resolveRequest, approveAllSafe } = useApprovals({
    snapshot,
    snapshotRef,
    panelView,
    selectedAgentRef,
    visibleRequestRef,
    menuOpenRef,
    navigationSeqRef,
    applySnapshot,
    collapseIsland,
    scheduleIdleCollapse,
    setSessionRequests,
  });

  const activeRequest = snapshot.activeRequest;

  const hookHealthAnalysis = useMemo(
    () =>
      analyzeHookHealth(snapshot.hookHealth, {
        configuredAgents: configuredHookAgents,
      }),
    [snapshot.hookHealth, configuredHookAgents],
  );
  const claudeHookStatus = snapshot.hookHealth?.claude ?? null;
  const codexHookStatus = snapshot.hookHealth?.codex ?? null;
  const cursorHookStatus = snapshot.hookHealth?.cursor ?? null;
  const zcodeHookStatus = snapshot.hookHealth?.zcode ?? null;
  const geminiHookStatus = snapshot.hookHealth?.gemini ?? null;
  const opencodeHookStatus = snapshot.hookHealth?.opencode ?? null;
  const dshHookStatus = snapshot.hookHealth?.dsh ?? null;
  const hookAttention = hookAttentionTitle(
    hookHealthAnalysis,
    hookHealthHydrated,
  );
  const atollActivity = useMemo(
    () => {
      if (!hookHealthHydrated) return "idle";
      return deriveAtollActivity({
        online: snapshot.online,
        pendingCount: snapshot.pendingCount,
        sessionCount: sessions.length,
      });
    },
    [hookHealthHydrated, snapshot.online, snapshot.pendingCount, sessions.length],
  );
  const appLogoState = useMemo(
    () =>
      deriveAppLogoState({
        online: snapshot.online,
        pendingCount: snapshot.pendingCount,
        sessionCount: sessions.length,
      }),
    [snapshot.online, snapshot.pendingCount, sessions.length],
  );
  const { reaction: atollReaction, reactionKey: atollReactionKey } =
    useAtollReaction(appLogoState, mascotFeedback?.decision);
  const {
    stagedFiles,
    stagedCount,
    dragOverIsland,
    dragLook,
    dropPointRef,
    spitAngleRef,
    stashReaction,
    stashReactionKey,
    playStashReaction,
    celebrateStage,
    removeStaged,
    clearStaged,
    lastStageResult,
  } = useFileStation();

  const { openReminders, focusToken: reminderFocusToken, reminderAlertOpen, dismissReminderAlert, holdReminderAlert, reminderCreated } = useReminderPresentation({
    due: dueReminders, clearDue: clearDueReminders, snapshot: reminders,
    pendingCount: snapshot.pendingCount, dragging: dragOverIsland, phase,
    panelViewRef, setPanelView, expand: expandIsland, resize: ensureExpandedSettingsPresentation,
    collapse: collapseIsland, clearIdle: clearIdleTimer, holdRef: reminderHoldRef,
  });
  async function reminderAlertAction(id: string, action: "complete" | "snooze" | "restart", minutes?: number) {
    if (reminderAlertBusyRef.current) return;
    reminderAlertBusyRef.current = true; setReminderAlertBusy(true); setReminderAlertError(""); holdReminderAlert();
    try { const next = await updateReminder(id, action, minutes); setReminders(next); if (!pendingReminderOccurrences(next, Date.now()/1000).length) dismissReminderAlert(); }
    catch (error) { setReminderAlertError(String(error)); }
    finally { reminderAlertBusyRef.current = false; setReminderAlertBusy(false); }
  }

  // 文件拖入悬停：展开走快速通道——缩短原生窗口动画，让拖放目标尽快就位，
  // 也让主线程及时响应 WKWebView 拖拽询问（抑制系统顶边多桌面条触发）。
  useEffect(() => {
    setFileDragActive(dragOverIsland);
    // setFileDragActive 每次渲染重建但幂等，仅由 dragOverIsland 驱动。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dragOverIsland]);

  // ── 剪贴板 ↔ 中转站联动 ──
  // 入站：把剪贴板条目存入中转站；有实际入站才播吃零食动画 + toast。
  const handleStageClipboardEntry = useCallback(
    (id: string) =>
      stageClipboardEntries([id])
        .then((result) => {
          if (!result || result.added === 0) {
            return false;
          }
          celebrateStage(result);
          return true;
        })
        .catch(() => false),
    [celebrateStage],
  );
  // 出站：中转站行/多选复制路径文本（进入剪贴板，开启历史时一并记录）。
  const handleCopyStagedPaths = useCallback((ids: string[]) => {
    copyStagedPathsToClipboard(ids).catch(() => undefined);
  }, []);
  // 文件中转站反应（吃/吐）优先于状态跃迁反应；二者共用 reactionKey 重放机制。
  const logoReaction = stashReaction ?? atollReaction;
  const logoReactionKey = stashReaction ? stashReactionKey : atollReactionKey;
  const logoStashLevel = stashBellyLevel(stagedCount);
  const { energyMode, energySaving, changeEnergyMode } = useEnergyMode({
    phase, requestId: snapshot.activeRequest?.id, pendingCount: snapshot.pendingCount,
    busy: reminderAlertOpen || dragOverIsland || phase === "opening" || phase === "closing" || panelExiting || Boolean(stashReaction) || (supportsMicroIsland && phase === "micro" && (sessions.length > 0 || snapshot.pendingCount > 0)),
  });

  const theater = useAgentTheater(snapshot.pendingCount > 0 || dragOverIsland || panelExiting || Boolean(stashReaction) || phase === "opening" || phase === "closing");
  const workingSessions = useAgentActivity(key => {
    setTurns(previous => previous.map(turn => !turn.superseded && turn.agent + ":" + turn.sessionId === key
      ? { ...turn, superseded: true } : turn));
  });

  // ── 文件中转站"岛即生物"编舞 ──
  // 拖入文件 → 分档 eat 反应；从面板行拖出文件 → spit。吉祥物只演眼睛，
  // 岛形拍点/原生脉冲/吞咽涟漪/文件飞行层由 useStashChoreography 编排。
  const islandRef = useRef<HTMLElement | null>(null);
  const atollIndicatorRef = useRef<HTMLSpanElement | null>(null);
  // 待喂瞳孔追踪：把归一化视线方向写到岛上（层叠作用于 header logo）。
  useEffect(() => {
    const islandEl = islandRef.current;
    if (!islandEl) {
      return;
    }
    if (dragLook) {
      islandEl.style.setProperty("--pupil-dx", `${(dragLook.x * 1.2).toFixed(2)}px`);
      islandEl.style.setProperty("--pupil-dy", `${(dragLook.y * 1.2).toFixed(2)}px`);
    } else {
      islandEl.style.removeProperty("--pupil-dx");
      islandEl.style.removeProperty("--pupil-dy");
    }
  }, [dragLook]);
  const { stashToast, stashToastLeaving } = useStashChoreography({
    stashReaction,
    stashReactionKey,
    lastStageResult,
    motionPaused: phase === "opening" || phase === "closing" || panelExiting,
    islandRef,
    atollIndicatorRef,
    dropPointRef,
    spitAngleRef,
    t,
  });
  // 复制飞行：文件缩略从行位置飞向 header logo 嘴里，岛身轻压一下"接住"
  // （点击复制与拖出锚定失败的复制回退共用）。
  const copyMotionsRef = useRef<CancelMotion[]>([]);
  useEffect(() => {
    return () => {
      copyMotionsRef.current.forEach((cancel) => cancel());
      copyMotionsRef.current = [];
    };
  }, [phase, panelExiting]);
  function handleStagedCopyFly(originRect: DOMRect | null) {
    const islandEl = islandRef.current;
    if (!islandEl || prefersReducedMotion()) {
      return;
    }
    copyMotionsRef.current.forEach((cancel) => cancel());
    copyMotionsRef.current = [
      flyCopyGlyph(islandEl, atollIndicatorRef.current, originRect),
      playIslandShape(islandEl, "squash", { durationMs: 260 }),
    ];
  }
  const headerLogo = useMemo(
    () =>
      deriveHeaderLogoDisplay(hookHealthAnalysis, atollActivity, {
        hookHealthKnown: hookHealthHydrated,
      }),
    [hookHealthAnalysis, atollActivity, hookHealthHydrated],
  );
  const collapsedHeaderLogo = useMemo((): HeaderLogoDisplay => {
    if (phase !== "micro" || headerLogo.kind === "atoll") {
      return headerLogo;
    }
    return { kind: "atoll", activity: "dead" };
  }, [headerLogo, phase]);
  const {
    dailyTokens,
    dailyTokenTotal,
    activeSessionTokens,
    activeSessionTokenTotal,
    dailyCostTotal,
    activeSessionCostTotal,
    usageDisplaySummary,
    settingsTodayLabel,
  } = useUsageSummary({
    snapshot,
    pricingRates,
    foldedCounterDisplay,
    expandedCounterDisplay,
    settingsBadgeDisplay,
    heatmapDisplay,
  });
  const [selectedPendingId, setSelectedPendingId] = useState<string | null>(null);
  const pendingQueue = useMemo(() => {
    const items: PermissionRequest[] = [];
    const seen = new Set<string>();
    const push = (req: PermissionRequest | null | undefined) => {
      if (!req || req.status !== "pending" || seen.has(req.id)) return;
      if (selectedAgent && req.agent !== selectedAgent) return;
      seen.add(req.id);
      items.push(req);
    };
    push(activeRequest);
    for (const req of snapshot.recent) push(req);
    return items;
  }, [selectedAgent, snapshot.recent, activeRequest]);

  const queueIndex = useMemo(() => {
    if (pendingQueue.length === 0) return 0;
    if (!selectedPendingId) return 0;
    const idx = pendingQueue.findIndex((req) => req.id === selectedPendingId);
    return idx >= 0 ? idx : 0;
  }, [pendingQueue, selectedPendingId]);

  const selectedAgentRequest = useMemo(
    () => pendingQueue[queueIndex] ?? null,
    [pendingQueue, queueIndex],
  );

  visibleRequestRef.current = updateNotice ? null : selectedAgentRequest;
  const safeQueueCount = useMemo(
    () =>
      pendingQueue.filter(
        (req) => !isPlanModeCommand(req.command) && assessRequestRisk(req) !== "danger",
      ).length,
    [pendingQueue],
  );

  useEffect(() => {
    if (pendingQueue.length <= 1 || panelView.kind !== "home") return;
    function onQueueKey(event: KeyboardEvent) {
      const target = event.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;
      if (event.key === "[") {
        event.preventDefault();
        const prev = (queueIndex - 1 + pendingQueue.length) % pendingQueue.length;
        setSelectedPendingId(pendingQueue[prev]?.id ?? null);
      } else if (event.key === "]") {
        event.preventDefault();
        const next = (queueIndex + 1) % pendingQueue.length;
        setSelectedPendingId(pendingQueue[next]?.id ?? null);
      }
    }
    document.addEventListener("keydown", onQueueKey);
    return () => document.removeEventListener("keydown", onQueueKey);
  }, [pendingQueue, queueIndex, panelView.kind]);

  const isPlanExpanded = useMemo(() => {
    if (!selectedAgentRequest) return false;
    return isPlanModeCommand(selectedAgentRequest.command);
  }, [selectedAgentRequest]);

  const filteredSessions = useMemo(() => {
    if (!selectedAgent) return sessions;
    return sessions.filter((session) => session.agent === selectedAgent);
  }, [sessions, selectedAgent]);

  const pendingCountByAgent = useMemo(() => {
    const counts: Record<AgentKind, number> = {
      claude: 0,
      codex: 0,
      cursor: 0,
      zcode: 0,
      gemini: 0,
      antigravity: 0,
      opencode: 0,
      dsh: 0,
      pi: 0,
      other: 0,
    };
    for (const session of sessions) {
      counts[session.agent] += session.pendingCount;
    }
    return counts;
  }, [sessions]);

  const {
    maxCompactIconLimit,
    reminderSmall,
    collapsedWindowWidth,
    collapsedMode,
    compactHeaderLayout,
    compactLeftPaneWidth,
    onCompactCounterWidthChange,
  } = useCompactLayout({
    hasReminders,
    windowsPetSize,
    notchMetrics,
    sessions,
    maxCompactIcons,
    activeSessionTokenTotal,
    activeSessionCostTotal,
    foldedCounterDisplay,
    salarySettings,
    pendingCount: snapshot.pendingCount,
    nowPlayingTrack,
    compactIndicator,
    lyricsEnabled,
    lyricsData,
    bluetoothRingCount: bluetoothCardEnabled
      ? bluetoothDevicesWithBattery(bluetoothDevices).length
      : 0,
    phase,
    phaseRef,
    usesMicroIslandRef,
    supportsMicroIsland,
    collapsedModeRef,
    collapsedWindowWidthRef,
    compactLeftPaneWidthRef,
    microPresentationWidthRef,
  });

  // Expanded header wing sizing on notched displays: measure the live header
  // content (logo + navigation on the left, token counter + actions on the
  // right) and let the native window size its symmetric wings to it —
  // window = notch + 2 × max(left need, right need), screen-centered, so the
  // resize animation is drift-free and the wider wing's surplus is the tab
  // bar's growth headroom. Re-measured on navigation and webview resizes;
  // sent only when the measured need changes, so the window resize cannot
  // loop back into measurement.
  const expandedWingsSentRef = useRef<{ left: number; right: number }>({
    left: 0,
    right: 0,
  });
  useEffect(() => {
    // Expanded-only: during "opening" the expanded chrome (tabs, actions,
    // token counter) is not mounted yet — measuring it there reads ~0, sent
    // the expand at a too-narrow wing, and left the counter under the housing
    // until the post-settle correction produced the second-stage growth. The
    // expand targets the stored wings (last measurement) instead, and the
    // observers below correct while expanded.
    // Session navigation only changes panel content. Its header omits the
    // home tabs/actions/counter, so measuring it would shrink the native
    // window and overwrite the home wings. Keep those wings through detail
    // views, then resume live measurement when the home header returns.
    if (
      phase !== "expanded" ||
      panelView.kind === "session" ||
      panelView.kind === "subagent" ||
      panelView.kind === "subagentList"
    ) return;
    const settingsNav = notchMetrics.hasNotch
      ? document.querySelector<HTMLElement>(".is-expanded .settings-subview-nav")
      : null;
    const measure = () => {
      const tabbar = document.querySelector<HTMLElement>(
        ".is-expanded .agent-tabbar",
      );
      const actions = document.querySelector<HTMLElement>(
        ".is-expanded .header-actions",
      );
      const counter = document.querySelector<HTMLElement>(
        ".is-expanded .token-counter-wrap--expanded",
      );
      // offsetWidth/scrollWidth read the layout box and ignore the entrance
      // transforms: the actions cluster transitions in from scale(0.94), so
      // getBoundingClientRect would measure the mid-transition width, undersize
      // the wing, and leave the counter under the housing until a late
      // correction produced the second-stage growth. The token counter hangs
      // left of the actions cluster (absolute, right: calc(100% + 5px)) —
      // outside its box — so its width and the 5pt gap add on top.
      const tabsWidth = tabbar ? tabbar.scrollWidth : 0;
      const actionsWidth = actions ? actions.offsetWidth : 0;
      const counterWidth = counter ? counter.offsetWidth : 0;
      // The counter floats to the left of the action buttons on flat displays.
      // Reserve its measured width even when the tab strip scrolls.
      islandRef.current?.style.setProperty("--header-token-inset",
        notchMetrics.hasNotch ? "0px" : `${Math.ceil(counterWidth + 6)}px`);
      // Windows desktop pet panels have fixed non-notched presets; skip
      // redundant native wing-resize calls right after expand settles.
      if (supportsMicroIsland) return;
      // The settings navigation's offset includes the logo and gap. Its
      // intrinsic width also includes the localized back label and title.
      const leftContentWidth = settingsNav
        ? settingsNav.offsetLeft + settingsNav.offsetWidth
        : 42 + tabsWidth;
      // 14pt header padding and a gap beside the notch on the left. On the
      // right, 12pt padding + counter + 5pt gap + actions + an 8pt margin.
      // Rust symmetrizes the pair (wing = max(left, right)) and falls back to
      // its wing defaults before the first measurement lands.
      const leftWing = Math.max(64, Math.ceil(14 + leftContentWidth + 6));
      const rightWing = Math.max(
        80,
        Math.ceil(
          12 + counterWidth + (counterWidth > 0 ? 5 : 0) + actionsWidth + 8,
        ),
      );
      const sent = expandedWingsSentRef.current;
      if (
        phaseRef.current !== "expanded" &&
        phaseRef.current !== "opening"
      ) {
        return;
      }
      if (
        Math.abs(leftWing - sent.left) > 2 ||
        Math.abs(rightWing - sent.right) > 2
      ) {
        expandedWingsSentRef.current = { left: leftWing, right: rightWing };
        try {
          window.localStorage.setItem(
            "atoll:expanded-wings",
            JSON.stringify({ left: leftWing, right: rightWing }),
          );
        } catch {
          // storage disabled: the wings just re-measure next session
        }
        const settings = usesLargePanel(panelViewRef.current);
        void syncNativeIslandPresentation({
          mode: "expanded",
          compactWidth: collapsedWindowWidthRef.current,
          compactLeftWidth: compactLeftPaneWidthRef.current,
          expandedIdle: snapshotRef.current.sessions.length === 0 && snapshotRef.current.pendingCount === 0,
          expandedPlan: snapshotHasPlanPending(snapshotRef.current) && !settings,
          expandedSettings: settings,
          expandedWingLeft: leftWing,
          expandedWingRight: rightWing,
        }).catch(() => { expandedWingsSentRef.current = sent; });
      }
    };
    measure();
    let measureFrame = 0;
    const scheduleMeasure = () => {
      if (measureFrame) return;
      measureFrame = requestAnimationFrame(() => { measureFrame = 0; measure(); });
    };
    // The wings must follow live content changes while expanded — the token
    // counter ticks wider through the day and tabs open/close — or the
    // actions cluster overflows its wing under the housing. The observed
    // boxes are content-sized (max-content), so window resizes cannot loop
    // back through the observer. Navigation replaces these nodes (session
    // views omit home tabs/actions/counter); rebind on return, and when the
    // agent count changes enough to mount/unmount the home tab bar.
    const observed = [
      document.querySelector<HTMLElement>(
        ".is-expanded .token-counter-wrap--expanded",
      ),
      document.querySelector<HTMLElement>(".is-expanded .header-actions"),
      document.querySelector<HTMLElement>(".is-expanded .agent-tabbar"),
      settingsNav,
    ].filter((element): element is HTMLElement => element !== null);
    // jsdom (tests) has no ResizeObserver; the resize + settled listeners
    // cover those runs.
    const observer =
      typeof ResizeObserver !== "undefined"
        ? new ResizeObserver(scheduleMeasure)
        : undefined;
    for (const element of observed) observer?.observe(element);
    const unsubscribeSettled = manageAsyncUnlisten(
      onIslandPresentationSettled(() => scheduleMeasure()),
    );
    window.addEventListener("resize", scheduleMeasure);
    return () => {
      observer?.disconnect();
      cancelAnimationFrame(measureFrame);
      unsubscribeSettled();
      window.removeEventListener("resize", scheduleMeasure);
    };
  }, [phase, notchMetrics, compactLeftPaneWidth, panelView, tabAgents.length, supportsMicroIsland]);

  // Seed the expanded wings from the previous session's measurement so the
  // FIRST expand after launch is single-stage: the expanded chrome is
  // unmounted while collapsed, so there is nothing to measure before it.
  useEffect(() => {
    let raw: string | null = null;
    try {
      raw = window.localStorage.getItem("atoll:expanded-wings");
    } catch {
      return;
    }
    if (!raw) return;
    try {
      const parsed = JSON.parse(raw) as { left?: number; right?: number };
      const left = typeof parsed.left === "number" ? parsed.left : 0;
      const right = typeof parsed.right === "number" ? parsed.right : 0;
      if (left < 64 || right < 80) return;
      expandedWingsSentRef.current = { left, right };
      // Seed layout metrics without changing the native presentation.
      void updateIslandLayoutMetrics({
        expandedWingLeft: left,
        expandedWingRight: right,
      })
        .catch(() => undefined);
    } catch {
      // malformed payload: keep the wing fallbacks
    }
  }, []);

  useEffect(() => {
    if (!hookHealthHydrated) return;
    setConfiguredHookAgents(seedConfiguredFromHookHealth(snapshot.hookHealth));
  }, [hookHealthHydrated, snapshot.hookHealth]);

  useImeSync();

  useEffect(() => {
    const demoMode = getDemoMode();
    if (!demoMode || !shouldAutoExpandDemo(demoMode)) return;
    const timer = window.setTimeout(() => {
      expandIsland();
    }, 120);
    return () => window.clearTimeout(timer);
  }, []);

  // Browser demo: land directly on the file station panel (`?demo=fileStation`).
  useEffect(() => {
    if (!isFileStationDemoMode()) return;
    const timer = window.setTimeout(() => {
      handleOpenFileStation();
    }, 260);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // demo 模式动画预览热键：1-4 播 eat1-4，s 播 spit（沿 55° 方向）。
  // 仅 ?demo=fileStation 注册，便于在浏览器里核对整岛编舞节奏。
  useEffect(() => {
    if (!isFileStationDemoMode()) return;
    const onKey = (event: KeyboardEvent) => {
      const map: Record<string, "eat1" | "eat2" | "eat3" | "eat4" | "spit"> = {
        "1": "eat1",
        "2": "eat2",
        "3": "eat3",
        "4": "eat4",
        s: "spit",
      };
      const reaction = map[event.key];
      if (!reaction) return;
      playStashReaction(reaction, {
        spitAngle: reaction === "spit" ? 55 : undefined,
      });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [playStashReaction]);

  useEffect(() => {
    if (!isGifCaptureMode()) return;
    const compactHeight = collapsedBandHeight(notchMetrics);
    document.documentElement.style.setProperty(
      "--gif-window-w",
      `${collapsedWindowWidth}px`,
    );
    document.documentElement.style.setProperty(
      "--gif-window-h",
      `${compactHeight}px`,
    );
    document.documentElement.dataset.gifCompactWidth = String(collapsedWindowWidth);
    document.documentElement.dataset.gifCompactHeight = String(compactHeight);
  }, [collapsedWindowWidth, notchMetrics]);

  useEffect(() => {
    if (!menuOpen) return;

    function closeOnPointerDown(event: PointerEvent) {
      if (!menuRef.current?.contains(event.target as Node)) {
        setMenuOpen(false);
      }
    }

    function closeOnEscape(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setMenuOpen(false);
      }
    }

    document.addEventListener("pointerdown", closeOnPointerDown);
    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.removeEventListener("pointerdown", closeOnPointerDown);
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [menuOpen]);

  useEffect(() => {
    setMaxCompactIcons((current) =>
      clampCompactIconLimit(current, maxCompactIconLimit),
    );
  }, [maxCompactIconLimit]);

  const hasIncompleteSubagents = useMemo(
    () =>
      sessions.some((session) =>
        session.activeSubagents?.some((sub) => !sub.completedAt),
      ),
    [sessions],
  );

  useEffect(() => {
    if (phase !== "expanded" || !hasIncompleteSubagents) {
      return;
    }
    const interval = window.setInterval(() => {
      getSnapshot()
        .then((nextSnapshot) => {
          applySnapshot(nextSnapshot, { mergeHookHealth: true });
        })
        .catch(() => undefined);
    }, 2000);
    return () => window.clearInterval(interval);
  }, [phase, hasIncompleteSubagents]);

  const hooksNeedSetup =
    hookHealthHydrated && hookHealthAnalysis.needsFirstTimeSetup;
  const hooksNeedAttention =
    hookHealthHydrated &&
    (hookHealthAnalysis.needsFirstTimeSetup || hookHealthAnalysis.needsReconnect);
  const hooksSetupSummary = hookHealthAnalysis.summary;

  const {
    showAgentTabs,
    showPanelAgentTabs,
    isOpening,
    isClosing,
    isPresentationTransition,
    isExpanded,
    isExpandedChrome,
    isMicro,
    isDormant,
    showCompactHeaderMetrics,
    showMicroTokenCounter,
    showCompactTokenCounter,
    showCompactMediaIndicator,
    showArtworkBackdrop: artworkVisible,
    showLyricsMarquee,
    showCollapsedActivityStrip,
    showCompactNotchSpacer,
    compactLeftSessions,
    compactRightSessions,
    compactLeftOverflow,
    compactRightOverflow,
    isIdleExpanded,
    isSettingsExpanded,
    nativeExpandedPlan,
    nativeExpandedSettings,
    isSubview,
    panelGlow,
    menuBarLogoSize,
    subviewSession,
  } = deriveIslandChromeFlags({
    hasReminders,
    phase,
    panelView,
    collapsedMode,
    usesMicroIsland: usesMicroIslandRef.current,
    sessions,
    pendingCount: snapshot.pendingCount,
    isPlanExpanded,
    notchMetrics,
    compactIndicator,
    nowPlayingTrack,
    artworkBackdropEnabled,
    lyricsEnabled,
    lyricsData,
    selectedAgentRequest,
    selectedAgent,
    compactHeaderLayout,
    tabAgents,
  });

  // Keep Rust-side compact metrics current while expanded so collapse targets
  // the latest width without a follow-up resize animation.

  // Arrival elastic pulse on new pending approvals while resting compact (e.g., notify mode).
  const prevPendingIdsRef = useRef<Set<string> | null>(null);
  useEffect(() => {
    const currentIds = new Set(
      snapshot.recent
        .filter((req) => req.status === "pending")
        .map((req) => req.id),
    );
    const prevIds = prevPendingIdsRef.current;
    prevPendingIdsRef.current = currentIds;
    if (!prevIds) return;
    let hasNew = false;
    for (const id of currentIds) {
      if (!prevIds.has(id)) {
        hasNew = true;
        break;
      }
    }
    if (
      hasNew &&
      phaseRef.current === "compact" &&
      !energySaving &&
      !prefersReducedMotion() &&
      !isDormant &&
      !isMicro
    ) {
      void pulseIslandShape({
        widthDelta: 14,
        heightDelta: 3,
        outMs: 130,
        backMs: 240,
      });
    }
  }, [snapshot.recent, energySaving, isDormant, isMicro]);

  // Subtle arrival elastic pulse when a new playing track starts while collapsed.
  const prevTrackKeyRef = useRef<string | null | undefined>(undefined);
  useEffect(() => {
    const nextKey =
      nowPlayingTrack?.playing && (nowPlayingTrack.title || nowPlayingTrack.artist)
        ? `${nowPlayingTrack.title ?? ""}|${nowPlayingTrack.artist ?? ""}`
        : null;
    const prevKey = prevTrackKeyRef.current;
    prevTrackKeyRef.current = nextKey;
    if (prevKey === undefined || !nextKey || prevKey === nextKey) return;
    if (
      phaseRef.current === "compact" &&
      showCompactMediaIndicator &&
      !energySaving &&
      !prefersReducedMotion() &&
      !isDormant &&
      !isMicro
    ) {
      void pulseIslandShape({
        widthDelta: 10,
        heightDelta: 2,
        outMs: 120,
        backMs: 220,
      });
    }
  }, [
    nowPlayingTrack?.playing,
    nowPlayingTrack?.title,
    nowPlayingTrack?.artist,
    showCompactMediaIndicator,
    energySaving,
    isDormant,
    isMicro,
  ]);

  const showArtworkBackdrop = artworkVisible && !reading.black && reading.opacity > 0;
  const lastHeight = useRef(reading.height);
  useEffect(() => {
    if (lastHeight.current === reading.height) return;
    if (!isSettingsExpanded) { lastHeight.current = reading.height; return; }
    const frame = requestAnimationFrame(() => {
      if (phaseRef.current !== "expanded" || !usesLargePanel(panelViewRef.current)) return;
      lastHeight.current = reading.height;
      void setIslandPresentation({ mode: "expanded", expandedSettings: true, animate: false, snap: true })
        .catch(() => undefined);
    });
    return () => cancelAnimationFrame(frame);
  }, [reading.height, isSettingsExpanded, phase]);

  useNativePresentationSync({
    phase,
    phaseRef,
    microPresentationWidthRef,
    lastNativePresentationKeyRef,
    syncNativeIslandPresentation,
    collapsedMode,
    collapsedWindowWidth,
    compactLeftPaneWidth,
    isIdleExpanded,
    isPlanExpanded,
    isSettingsExpanded,
    nativeExpandedPlan,
    nativeExpandedSettings,
    notchMetricsHydrated,
    notchHasNotch: notchMetrics.hasNotch,
  });

  return (
    <MascotEnvironmentProvider ambientPaused={energySaving || phase === "opening" || phase === "closing"} feedback={mascotFeedback} workingSessions={workingSessions}>
    <main className="stage">
      <section
        ref={islandRef}
        data-black={reading.black || undefined}
        data-contrast={reading.contrast || undefined}
        data-panel={panelView.kind}
        data-artwork={showArtworkBackdrop || undefined}
        className={`island${supportsMicroIsland ? " is-windows-pet" : ""}${petMorphPhase === "expand" ? " is-pet-morph-in" : ""}${petMorphPhase === "pop" ? " is-pet-pop-in" : ""}${energySaving ? " is-energy-saving" : ""} is-${phase}${openingRevealReady ? " is-reveal-ready" : ""} ${isExpanded ? "is-expanded" : ""} ${isIdleExpanded ? "is-idle" : ""} ${isPlanExpanded ? "is-plan" : ""} ${isSettingsExpanded ? "is-settings" : ""} ${isMicro ? "is-micro" : ""} ${isDormant ? "is-dormant" : ""} ${snapshot.pendingCount > 0 ? "has-pending" : ""} ${logoStashLevel > 0 ? `is-stash-${Math.min(Math.round(logoStashLevel), 3)}` : ""} ${isExpandedChrome && panelView.kind !== "home" ? "is-subview" : ""} ${panelView.kind === "session" || panelView.kind === "subagent" || panelView.kind === "subagentList" ? "is-session-subview" : ""}${panelExiting ? " is-panel-exiting" : ""}`}
        style={{
          "--panel-glow": panelGlow,
          "--expanded-settings-height": `${fitPanelHeight(reading.height)}px`,
          "--art-opacity": reading.opacity / 100,
          "--art-blur": `${reading.blur * 3.7}px`,
          ...(supportsMicroIsland
            ? {
                "--pet-size": `${WINDOWS_PET_SIZES[windowsPetSize]}px`,
                "--pet-origin-x": `${(petOrigin.x * 100).toFixed(1)}%`,
                "--pet-origin-y": `${(petOrigin.y * 100).toFixed(1)}%`,
              }
            : {}),
        } as CSSProperties}
        aria-label={t("app.name")}
        tabIndex={0}
        onClick={handleIslandClick}
        onKeyDown={(event) => {
          if (
            supportsMicroIsland &&
            isMicro &&
            event.target === event.currentTarget &&
            (event.key === "Enter" || event.key === " ")
          ) {
            event.preventDefault();
            expandIsland();
          }
        }}
        onContextMenu={(event) => {
          if (supportsMicroIsland && !isMicro) {
            const target = event.target as HTMLElement | null;
            if (!target?.closest("input, textarea, [contenteditable='true']")) {
              event.preventDefault();
            }
          }
        }}
        onPointerEnter={handlePointerEnter}
        onPointerLeave={handlePointerLeave}
        onFocusCapture={handleIslandFocus}
        onBlurCapture={handleIslandBlur}
      >
        {showArtworkBackdrop && nowPlayingTrack?.artworkBase64 ? (
          <ArtworkBackdrop
            nowPlayingTrack={nowPlayingTrack}
            artworkBackdropOrigin={artworkBackdropOrigin}
            artworkBackdropRevealed={artworkBackdropRevealed}
            artworkBackdropExitFade={artworkBackdropExitFade}
            artworkIsDark={artworkIsDark}
            artworkWashUrl={artworkWashUrl}
          />
        ) : null}
        {supportsMicroIsland && isMicro ? (
          <WindowsPetStage
            t={t}
            petSize={windowsPetSize}
            atollActivity={atollActivity}
            appLogoState={appLogoState}
            online={snapshot.online}
            pendingCount={snapshot.pendingCount}
            sessionsCount={sessions.length}
            hooksNeedAttention={hooksNeedAttention}
            hookAttention={hookAttention}
            updateAvailable={updateAvailable}
            updateVersion={updateVersion}
            idleIntervalMin={idleIntervalMin}
            idleDurationMin={idleDurationMin}
            logoReaction={logoReaction}
            logoReactionKey={logoReactionKey}
            logoStashLevel={logoStashLevel}
            dragOverIsland={dragOverIsland}
            motionPaused={isPresentationTransition}
            reminders={reminders}
            onOpenReminders={openReminders}
            onOpenHooks={() => {
              handleOpenHooks();
              expandIsland();
            }}
            dragEnabled={!isPresentationTransition}
            onDragActiveChange={setWindowDragActive}
            atollIndicatorRef={atollIndicatorRef}
          />
        ) : (
        <IslandHeader
    openBoard={openBoard}
    reminders={reminders}
    reminderSmall={reminderSmall}
    onOpenReminders={openReminders}
    t={t}
    phase={phase}
    panelView={panelView}
    isExpanded={isExpanded}
    isExpandedChrome={isExpandedChrome}
    energySaving={energySaving}
    theater={theater}
    isPresentationTransition={isPresentationTransition}
    isMicro={isMicro}
    isWindowsPet={supportsMicroIsland}
    petDragEnabled={presentationReady}
    onPetDragActiveChange={setWindowDragActive}
    isDormant={isDormant}
    isSubview={isSubview}
    showPanelAgentTabs={showPanelAgentTabs}
    showAgentTabs={showAgentTabs}
    showCollapsedActivityStrip={showCollapsedActivityStrip}
    showCompactHeaderMetrics={showCompactHeaderMetrics}
    showMicroTokenCounter={showMicroTokenCounter}
    showCompactTokenCounter={showCompactTokenCounter}
    showCompactMediaIndicator={showCompactMediaIndicator}
    showCompactNotchSpacer={showCompactNotchSpacer}
    showLyricsMarquee={showLyricsMarquee}
    bluetoothDevices={bluetoothDevices}
    bluetoothBatteryEnabled={bluetoothCardEnabled}
    bluetoothAlertThreshold={bluetoothAlertThreshold}
    startWindowDrag={startWindowDrag}
    atollIndicatorRef={atollIndicatorRef}
    menuRef={menuRef}
    compactMediaThumbRef={compactMediaThumbRef}
    appLogoState={appLogoState}
    hooksNeedAttention={hooksNeedAttention}
    hookAttention={hookAttention}
    updateAvailable={updateAvailable}
    updateVersion={updateVersion}
    handleOpenHooks={handleOpenHooks}
    collapsedHeaderLogo={collapsedHeaderLogo}
    menuBarLogoSize={menuBarLogoSize}
    idleIntervalMin={idleIntervalMin}
    idleDurationMin={idleDurationMin}
    logoReaction={logoReaction}
    logoReactionKey={logoReactionKey}
    logoStashLevel={logoStashLevel}
    dragOverIsland={dragOverIsland}
    compactLeftSessions={compactLeftSessions}
    compactRightSessions={compactRightSessions}
    compactLeftOverflow={compactLeftOverflow}
    compactRightOverflow={compactRightOverflow}
    activeRequest={activeRequest}
    justResolved={justResolved}
    subviewSession={subviewSession}
    navigateBack={navigateBack}
    navigateBackFromHooks={navigateBackFromHooks}
    navigateBackFromTokens={navigateBackFromTokens}
    navigateBackFromUsage={navigateBackFromUsage}
    navigateBackToSettingsMain={navigateBackToSettingsMain}
    hooksBackTarget={hooksBackTarget}
    tokensBackTarget={tokensBackTarget}
    usageBackTarget={usageBackTarget}
    collapseIsland={collapseIsland}
    openAgentApp={openAgentApp}
    notchMetrics={notchMetrics}
    tabAgents={tabAgents}
    selectedAgent={selectedAgent}
    pendingCountByAgent={pendingCountByAgent}
    handleSelectAgent={handleSelectAgent}
    lyricsData={lyricsData}
    nowPlayingTrack={nowPlayingTrack}
    playbackPosition={playbackPosition}
    compactHeaderLayout={compactHeaderLayout}
    onCompactCounterWidthChange={onCompactCounterWidthChange}
    activeSessionTokens={activeSessionTokens}
    activeSessionTokenTotal={activeSessionTokenTotal}
    activeSessionCostTotal={activeSessionCostTotal}
    dailyTokens={dailyTokens}
    dailyTokenTotal={dailyTokenTotal}
    dailyCostTotal={dailyCostTotal}
    foldedCounterDisplay={foldedCounterDisplay}
    expandedCounterDisplay={expandedCounterDisplay}
    salary={salarySettings}
    maxCompactIcons={maxCompactIcons}
    handleControlMouseDown={handleControlMouseDown}
    handleOpenTokensFromCounter={handleOpenTokensFromCounter}
    stagedCount={stagedCount}
    handleOpenFileStation={handleOpenFileStation}
    handleOpenClipboard={handleOpenClipboard}
    handleOpenHistory={handleOpenHistory}
    menuOpen={menuOpen}
    setMenuOpen={setMenuOpen}
    handleArchiveAll={handleArchiveAll}
    handleOpenSettings={handleOpenSettings}
    updateDownloading={updateDownloading}
    updateDownloadProgress={updateDownloadProgress}
    offlineMode={!offlineReady || offlineMode}
    updateChecking={updateChecking}
    handleInstallUpdate={handleInstallUpdate}
    handleCheckForUpdates={handleCheckForUpdates}
    handleQuit={handleQuit}
    online={snapshot.online}
    pendingCount={snapshot.pendingCount}
    sessionsCount={sessions.length}
        />
        )}

        {(!isPresentationTransition || (phase === "opening" && openingRevealReady)) && panelView.kind !== "reminders" ? (
          <div
            className="island-panel"
            data-nav={navDirection ?? undefined}
          >
            <div key={panelAnimKey} className="island-panel-content">
                          <IslandPanelRouter
          energyMode={energyMode}
          onChangeEnergyMode={changeEnergyMode}
              presentationReady={presentationReady}
              panelView={panelView}
              sessions={sessions}
              sessionRequests={sessionRequests}
              turns={turns}
              working={workingSessions}
              reviewFor={session => {
                const request = [activeRequest, ...snapshot.recent].find(req =>
                  req?.status === "pending" && req.session === session.sessionId && req.agent === session.agent);
                if (!request) return;
                return () => {
                  setSelectedPendingId(request.id);
                  handleSelectAgent(session.agent);
                };
              }}
              navigationSeqRef={navigationSeqRef}
              setPanelView={setPanelView}
              applySnapshot={applySnapshot}
              hookHealth={snapshot.hookHealth}
              hookBusy={hookBusy}
              hookInstallError={hookInstallError}
              handleInstallClaudeHooks={handleInstallClaudeHooks}
              handleInstallCodexHooks={handleInstallCodexHooks}
              handleInstallZcodeHooks={handleInstallZcodeHooks}
              handleInstallGeminiHooks={handleInstallGeminiHooks}
              handleAntigravityHooks={handleAntigravityHooks}
              handleInstallOpencodeHooks={handleInstallOpencodeHooks}
              handleInstallDshHooks={handleInstallDshHooks}
              handleInstallPiHooks={handleInstallPiHooks}
              handleInstallCursorHooks={handleInstallCursorHooks}
              handleInstallAllHooks={handleInstallAllHooks}
              handleUninstallClaudeHooks={handleUninstallClaudeHooks}
              handleUninstallCodexHooks={handleUninstallCodexHooks}
              handleUninstallZcodeHooks={handleUninstallZcodeHooks}
              handleUninstallGeminiHooks={handleUninstallGeminiHooks}
              handleUninstallOpencodeHooks={handleUninstallOpencodeHooks}
              handleUninstallDshHooks={handleUninstallDshHooks}
              handleUninstallPiHooks={handleUninstallPiHooks}
              handleUninstallCursorHooks={handleUninstallCursorHooks}
              handleUninstallHooks={handleUninstallHooks}
              handleRemoveCompetingClaudeHooks={handleRemoveCompetingClaudeHooks}
              selectedAgentRequest={selectedAgentRequest}
              pendingQueueIndex={queueIndex}
              pendingQueueLength={pendingQueue.length}
              safeQueueCount={safeQueueCount}
              onSelectPrevPending={() => {
                if (pendingQueue.length <= 1) return;
                const prev = (queueIndex - 1 + pendingQueue.length) % pendingQueue.length;
                setSelectedPendingId(pendingQueue[prev]?.id ?? null);
              }}
              onSelectNextPending={() => {
                if (pendingQueue.length <= 1) return;
                const next = (queueIndex + 1) % pendingQueue.length;
                setSelectedPendingId(pendingQueue[next]?.id ?? null);
              }}
              onApproveAllSafe={() => void approveAllSafe(selectedAgent)}
              busyDecision={busyDecision}
              filteredSessions={filteredSessions}
              resolveActive={resolveActive}
              collapseIsland={collapseIsland}
              justResolved={justResolved}
              isExpandedChrome={isExpandedChrome}
              navigateToSession={navigateToSession}
              navigateToSubagent={navigateToSubagent}
              navigateToSubagentList={navigateToSubagentList}
              handleArchiveSession={handleArchiveSession}
              handleArchiveCompletedSubagents={handleArchiveCompletedSubagents}
              handlePinSession={handlePinSession}
              maxSubagentDisplay={maxSubagentDisplay}
              setMaxSubagentDisplay={setMaxSubagentDisplay}
              clipboardHistory={clipboardHistory}
              clipboardEnabled={clipboardEnabled}
              setClipboardHistory={setClipboardHistory}
              stageClipboardEntry={handleStageClipboardEntry}
              stagedFiles={stagedFiles}
              removeStaged={removeStaged}
              clearStaged={clearStaged}
              playStashReaction={playStashReaction}
              copyStagedPaths={handleCopyStagedPaths}
              onCopyStagedFly={handleStagedCopyFly}
              dailyTokens={dailyTokens}
              dailyTokensByModel={snapshot.dailyTokensByModel}
              dailyTokensByAgent={snapshot.dailyTokensByAgent}
              heatmapDisplay={heatmapDisplay}
              pricingRates={pricingRates}
              pricingModels={pricingModels}
              setPricingModels={setPricingModels}
              foldedCounterDisplay={foldedCounterDisplay}
              expandedCounterDisplay={expandedCounterDisplay}
              settingsBadgeDisplay={settingsBadgeDisplay}
              setFoldedCounterDisplay={setFoldedCounterDisplay}
              setExpandedCounterDisplay={setExpandedCounterDisplay}
              setSettingsBadgeDisplay={setSettingsBadgeDisplay}
              setHeatmapDisplay={setHeatmapDisplay}
              salarySettings={salarySettings}
              setSalarySettings={setSalarySettings}
              maxCompactIcons={maxCompactIcons}
              maxCompactIconLimit={maxCompactIconLimit}
              setMaxCompactIcons={setMaxCompactIcons}
              supportsMicroIsland={supportsMicroIsland}
              windowsPetSize={windowsPetSize}
              windowsPetSnapToEdge={windowsPetSnapToEdge}
              onChangePetSize={handleChangePetSize}
              onChangePetSnapToEdge={handleChangePetSnapToEdge}
              onResetPetPosition={handleResetPetPosition}
              foldedIslandSize={foldedIslandSize}
              handleChangeFoldedIslandSize={handleChangeFoldedIslandSize}
              compactIndicator={compactIndicator}
              setCompactIndicatorState={setCompactIndicatorState}
              preferredMonitorName={preferredMonitorName}
              handleChangePreferredMonitor={handleChangePreferredMonitor}
              mediaCardEnabled={mediaCardEnabled}
              handleChangeMediaCardEnabled={handleChangeMediaCardEnabled}
              artworkBackdropEnabled={artworkBackdropEnabled}
              handleChangeArtworkBackdropEnabled={handleChangeArtworkBackdropEnabled}
              lyricsEnabled={lyricsEnabled}
              handleChangeLyricsEnabled={handleChangeLyricsEnabled}
              bluetoothDevices={bluetoothDevices}
              bluetoothCardEnabled={bluetoothCardEnabled}
              bluetoothAlertEnabled={bluetoothAlertEnabled}
              bluetoothAlertThreshold={bluetoothAlertThreshold}
              handleChangeBluetoothCardEnabled={handleChangeBluetoothCardEnabled}
              handleChangeBluetoothAlertEnabled={handleChangeBluetoothAlertEnabled}
              handleChangeBluetoothAlertThreshold={handleChangeBluetoothAlertThreshold}
              clipboardLimit={clipboardLimit}
              handleChangeClipboardEnabled={handleChangeClipboardEnabled}
              handleChangeClipboardLimit={handleChangeClipboardLimit}
              clipboardAutoStage={clipboardAutoStage}
              handleChangeClipboardAutoStage={handleChangeClipboardAutoStage}
              clipboardSensitiveFilter={clipboardSensitiveFilter}
              handleChangeClipboardSensitiveFilter={handleChangeClipboardSensitiveFilter}
              offlineMode={offlineMode}
              handleChangeOfflineMode={handleChangeOfflineMode}
              handleExportDiagnostics={handleExportDiagnostics}
              retentionMinutes={retentionMinutes}
              setRetentionMinutes={setRetentionMinutes}
              subagentRetentionMinutes={subagentRetentionMinutes}
              setSubagentRetentionMinutes={setSubagentRetentionMinutes}
              idleIntervalMin={idleIntervalMin}
              setIdleIntervalMin={setIdleIntervalMin}
              idleDurationMin={idleDurationMin}
              setIdleDurationMin={setIdleDurationMin}
              approvalNoticeMode={approvalNoticeMode}
              handleChangeApprovalNoticeMode={handleChangeApprovalNoticeMode}
              globalShortcutView={globalShortcutView}
              handleChangeGlobalShortcutConfig={handleChangeGlobalShortcutConfig}
              language={language}
              handleChangeLanguage={handleChangeLanguage}
              handleOpenHooksFromSettings={handleOpenHooksFromSettings}
              handleOpenTokensFromSettings={handleOpenTokensFromSettings}
              handleOpenUsageFromSettings={handleOpenUsageFromSettings}
              availableRelease={updateState.status === "available" ? updateState : undefined}
              openSettingsSubpage={openSettingsSubpage}
              settingsTodayLabel={settingsTodayLabel}
              usageDisplaySummary={usageDisplaySummary}
              hooksSetupSummary={hooksSetupSummary}
              hooksNeedAttention={hooksNeedAttention}
              hooksNeedSetup={hooksNeedSetup}
              hookHealthAnalysis={hookHealthAnalysis}
              handleOpenHooks={handleOpenHooks}
            />
            </div>
            {isExpandedChrome && nowPlayingTrack && (mediaCardEnabled || (supportsMicroIsland && lyricsEnabled)) ? (
              <div className="island-panel-footer">
                {mediaCardEnabled && <NowPlayingCard
                  track={nowPlayingTrack}
                  livePosition={playbackPosition}
                  onCommand={(cmd) => {
                    sendMediaCommand(cmd).catch(() => undefined);
                  }}
                />}
                {supportsMicroIsland && lyricsEnabled && lyricsMatchTrack(lyricsData, nowPlayingTrack) && lyricsData!.lines.length > 0 && (
                  <div className="windows-pet-lyrics">
                    <LyricsMarquee lines={lyricsData!.lines} sample={playbackPosition} />
                  </div>
                )}
              </div>
            ) : null}
          </div>
        ) : null}
        <div
          className={`island-panel reminder-panel-host${
            isExpandedChrome && panelView.kind === "reminders" ? " is-visible" : ""
          }`}
          style={{ display: isExpandedChrome && panelView.kind === "reminders" ? undefined : "none" }}
        >
          <RemindersView snapshot={reminders} onChange={setReminders} focusToken={reminderFocusToken}
            visible={isExpandedChrome && panelView.kind === "reminders"} onCreated={() => { reminderCreated(); setReminderSaved(true); }}
            onAutostart={handleOpenSettings} loadError={reminderError}/>
        </div>
        {isSettingsExpanded && <PanelGrip onDragging={setWindowDragActive} />}
        {reminderAlertOpen && isExpandedChrome && snapshot.pendingCount === 0 && !dragOverIsland && <div className="reminder-alert" role="region" aria-label={t("reminders.title")} data-no-drag onPointerEnter={holdReminderAlert} onPointerDown={holdReminderAlert} onKeyDown={e => { holdReminderAlert(); e.stopPropagation(); }}>
          <div className="reminder-alert-head">{t("reminders.title")}<button type="button" onClick={dismissReminderAlert} aria-label={t("reminders.close")}>×</button></div>
          <OccurrenceItems snapshot={reminders} occurrences={pendingReminderOccurrences(reminders, Date.now()/1000)} busy={reminderAlertBusy} onAction={reminderAlertAction}/>
          {reminderAlertError && <p className="reminder-alert-error" role="alert">{reminderAlertError}</p>}
        </div>}
        {reminderSaved && <div className="stash-toast" role="status" data-no-drag><span className="stash-toast-text">{t("reminders.saved")}</span></div>}
        {focusEndedToast && <div className="stash-toast" role="status" data-no-drag><span className="stash-toast-text">{focusEndedToast}</span></div>}
        {turnSummary ? (
          <TurnSummaryToast
            event={turnSummary}
            onOpen={(event) => {
              openAgentApp(event.agent as AgentKind, event.cwd, event.sessionId).catch(() => undefined);
              setTurnSummary(null);
            }}
            onDismiss={() => setTurnSummary(null)}
          />
        ) : null}
        {updateNotice ? (
          <UpdateNotice notice={updateNotice} onDismiss={dismissUpdateNotice} />
        ) : null}
        {stashToast ? (
          <div
            key={stashToast.key}
            className={`stash-toast${stashToastLeaving ? " is-leaving" : ""}`}
            role="status"
            data-no-drag
          >
            <span className="stash-toast-text">{stashToast.text}</span>
          </div>
        ) : dragOverIsland ? (
          <div className="stash-feed-hint" role="status" data-no-drag>
            <span className="stash-toast-text">{t("fileStation.feedHint")}</span>
          </div>
        ) : null}
      </section>
    </main>
    </MascotEnvironmentProvider>
  );
}
