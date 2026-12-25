// Panel routing for the expanded island: maps the active PanelView to the
// matching View component. Extracted verbatim from App.renderPanel so App.tsx
// stays a hook-orchestration shell; all behavior lives in the leaf Views.
import { lazy, Suspense } from "react";
import { useTranslation } from "react-i18next";
import i18n from "../i18n";
import {
  archiveSubagent,
  beginStagedFilesDrag,
  clearClipboardHistory,
  copyClipboardEntry,
  copyStagedFilesToClipboard,
  copyStagedPathsToClipboard,
  deactivateAtoll,
  getClipboardHistory,
  revealPath,
  stageClipboardEntries,
  toggleClipboardFavorite,
  type ApprovalNoticeMode,
  type ClipboardEntry,
  type GlobalShortcutView,
  type HookHealthSnapshot,
  type IslandSnapshot,
  type PermissionRequest,
  type SessionSummary,
  type StagedFile,
} from "../tauri";
import type {
  AgentKind,
  Decision,
  FoldedIslandSize,
  PanelView,
  SettingsPage,
} from "../appTypes";
import type { CompactIndicatorMode, UsageDisplayMode } from "../displayPrefs";
import type { SalarySettings } from "../salarySettings";
import type { ModelPricingEntry, pricingRateMap } from "../pricing";
import type { TokenUsage } from "../tauri/types";
import type { AppLanguage } from "../i18n";
import type { ObservedTurn } from "../sessionWorkspace";
const TaskBoard = lazy(() => import("./TaskBoard"));
const ReleaseNotesView = lazy(() => import("./ReleaseNotesView"));
const ApprovalHistoryView = lazy(() =>
  import("../ApprovalHistoryView").then((m) => ({ default: m.ApprovalHistoryView })),
);
const ClipboardHistoryView = lazy(() =>
  import("../ClipboardHistoryView").then((m) => ({ default: m.ClipboardHistoryView })),
);
const FileStationView = lazy(() =>
  import("../FileStationView").then((m) => ({ default: m.FileStationView })),
);
const RulesSettingsView = lazy(() =>
  import("../RulesSettingsView").then((m) => ({ default: m.RulesSettingsView })),
);
import {
  BluetoothSettingsView,
  ClipboardSettingsView,
  IslandSettingsView,
  MascotSettingsView,
  MediaSettingsView,
  NotificationSettingsView,
  SessionSettingsView,
  ShortcutSettingsView,
} from "../SettingsPages";
const SettingsView = lazy(() =>
  import("../SettingsView").then((m) => ({ default: m.SettingsView })),
);
const TokenHeatmapView = lazy(() =>
  import("../TokenHeatmapView").then((m) => ({ default: m.TokenHeatmapView })),
);
const UsageSettingsView = lazy(() =>
  import("../UsageSettingsView").then((m) => ({ default: m.UsageSettingsView })),
);
import {
  ApprovalCard,
} from "./ApprovalCard";
import {
  HooksView,
  type HookMenuAgent,
} from "./HooksView";
import {
  IdleView,
} from "./IdleView";
const PlanApprovalCard = lazy(() =>
  import("./PlanApprovalCard").then((m) => ({ default: m.PlanApprovalCard })),
);
const PlanQuestionCard = lazy(() =>
  import("./PlanQuestionCard").then((m) => ({ default: m.PlanQuestionCard })),
);
import {
  SessionChatView,
} from "./SessionChatView";
import {
  SessionListView,
} from "./SessionListView";
import {
  SubagentDetailView,
} from "./SubagentDetailView";
import {
  SubagentListView,
} from "./SubagentListView";
import {
  DEFAULT_GLOBAL_SHORTCUTS,
  withShortcutAction,
} from "../shortcuts";
import {
  clampCompactIconLimit,
  clampIdleDuration,
  clampIdleInterval,
  clampMaxSubagentDisplay,
  clampRetentionMinutes,
} from "../settingsStorage";
import { getPlanModeType } from "../planMode";
import { hookAgentNote, type HookAgentKey, type HookHealthAnalysis } from "../hookHealth";
import { IS_MACOS } from "../platform";
import type { AtollReaction } from "../AtollLogo";
import type { BluetoothDeviceBattery, ShortcutAction } from "../tauri";

interface IslandPanelRouterProps {
  energyMode?: "auto" | "full";
  onChangeEnergyMode?: (mode: "auto" | "full") => void;
  presentationReady: boolean;
  panelView: PanelView;
  sessions: SessionSummary[];
  sessionRequests: PermissionRequest[];
  turns: ObservedTurn[];
  working: ReadonlySet<string>;
  reviewFor: (session: SessionSummary) => (() => void) | undefined;
  navigationSeqRef: { current: number };
  setPanelView: (view: PanelView) => void;
  applySnapshot: (snapshot: IslandSnapshot, options?: { mergeHookHealth?: boolean }) => void;

  // Hook registration
  hookHealth: HookHealthSnapshot;
  hookBusy: HookAgentKey | "all" | false;
  hookInstallError: string | null;
  handleInstallClaudeHooks: () => void;
  handleInstallCodexHooks: () => void;
  handleInstallZcodeHooks: () => void;
  handleInstallGeminiHooks: () => void;
  handleAntigravityHooks: (install: boolean) => void;
  handleInstallOpencodeHooks: () => void;
  handleInstallDshHooks: () => void;
  handleInstallPiHooks: () => void;
  handleInstallCursorHooks: () => void;
  handleInstallAllHooks: () => void;
  handleUninstallClaudeHooks: () => void;
  handleUninstallCodexHooks: () => void;
  handleUninstallZcodeHooks: () => void;
  handleUninstallGeminiHooks: () => void;
  handleUninstallOpencodeHooks: () => void;
  handleUninstallDshHooks: () => void;
  handleUninstallPiHooks: () => void;
  handleUninstallCursorHooks: () => void;
  handleUninstallHooks: () => void;
  handleRemoveCompetingClaudeHooks: () => void;

  // Approvals
  selectedAgentRequest: PermissionRequest | null;
  pendingQueueIndex?: number;
  pendingQueueLength?: number;
  safeQueueCount?: number;
  onSelectPrevPending?: () => void;
  onSelectNextPending?: () => void;
  onApproveAllSafe?: () => void;
  busyDecision: Decision | null;
  filteredSessions: SessionSummary[];
  resolveActive: (
    request: PermissionRequest,
    decision: "approved" | "denied",
    alwaysAllow?: boolean,
    note?: string,
    ruleScope?: import("../tauri").ApprovalRuleScope,
    updatedInput?: unknown,
  ) => void;
  collapseIsland: (skipAnimation?: boolean) => void;
  justResolved: boolean;
  isExpandedChrome: boolean;

  // Session list actions
  navigateToSession: (sessionId: string) => void;
  navigateToSubagent: (sessionId: string, agentId: string) => void;
  navigateToSubagentList: (sessionId: string) => void;
  handleArchiveSession: (sessionId: string) => void;
  handleArchiveCompletedSubagents: (sessionId: string) => void;
  handlePinSession: (sessionId: string, pinned: boolean) => void;
  maxSubagentDisplay: number;
  setMaxSubagentDisplay: (value: number) => void;

  // Clipboard panel
  clipboardHistory: ClipboardEntry[];
  clipboardEnabled: boolean;
  setClipboardHistory: (entries: ClipboardEntry[]) => void;
  /** Stage a clipboard history entry into the file station. */
  stageClipboardEntry: (id: string) => Promise<boolean>;

  // File station panel
  stagedFiles: StagedFile[];
  removeStaged: (id: string) => void;
  clearStaged: () => void;
  playStashReaction: (
    reaction: AtollReaction,
    options?: { spitAngle?: number },
  ) => void;
  /** Copy staged paths as newline-joined text. */
  copyStagedPaths: (ids: string[]) => void;
  /** 复制飞行 + 岛身 micro squash（App 实现；originRect 为发起行位置）。 */
  onCopyStagedFly: (originRect: DOMRect | null) => void;

  // Settings: usage & pricing
  dailyTokens: TokenUsage;
  dailyTokensByModel: IslandSnapshot["dailyTokensByModel"];
  dailyTokensByAgent: IslandSnapshot["dailyTokensByAgent"];
  heatmapDisplay: UsageDisplayMode;
  pricingRates: ReturnType<typeof pricingRateMap>;
  pricingModels: ModelPricingEntry[];
  setPricingModels: (models: ModelPricingEntry[]) => void;
  foldedCounterDisplay: UsageDisplayMode;
  expandedCounterDisplay: UsageDisplayMode;
  settingsBadgeDisplay: UsageDisplayMode;
  setFoldedCounterDisplay: (mode: UsageDisplayMode) => void;
  setExpandedCounterDisplay: (mode: UsageDisplayMode) => void;
  setSettingsBadgeDisplay: (mode: UsageDisplayMode) => void;
  setHeatmapDisplay: (mode: UsageDisplayMode) => void;
  salarySettings: SalarySettings;
  setSalarySettings: (settings: SalarySettings) => void;

  // Settings: island
  maxCompactIcons: number;
  maxCompactIconLimit: number;
  setMaxCompactIcons: (value: number) => void;
  supportsMicroIsland: boolean;
  windowsPetSize?: import("../tauri").WindowsPetSize;
  windowsPetSnapToEdge?: boolean;
  onChangePetSize?: (size: import("../tauri").WindowsPetSize) => void;
  onChangePetSnapToEdge?: (enabled: boolean) => void;
  onResetPetPosition?: () => void;
  foldedIslandSize: FoldedIslandSize;
  handleChangeFoldedIslandSize: (small: boolean) => void;
  compactIndicator: CompactIndicatorMode;
  setCompactIndicatorState: (mode: CompactIndicatorMode) => void;
  preferredMonitorName: string | null;
  handleChangePreferredMonitor: (name: string | null) => void;

  // Settings: media & clipboard & sessions & mascot
  mediaCardEnabled: boolean;
  handleChangeMediaCardEnabled: (enabled: boolean) => void;
  artworkBackdropEnabled: boolean;
  handleChangeArtworkBackdropEnabled: (enabled: boolean) => void;
  lyricsEnabled: boolean;
  handleChangeLyricsEnabled: (enabled: boolean) => void;

  // Settings & card: Bluetooth battery
  bluetoothDevices: BluetoothDeviceBattery[];
  bluetoothCardEnabled: boolean;
  bluetoothAlertEnabled: boolean;
  bluetoothAlertThreshold: number;
  handleChangeBluetoothCardEnabled: (enabled: boolean) => void;
  handleChangeBluetoothAlertEnabled: (enabled: boolean) => void;
  handleChangeBluetoothAlertThreshold: (threshold: number) => void;

  clipboardLimit: number;
  handleChangeClipboardLimit: (limit: number) => void;
  handleChangeClipboardEnabled: (enabled: boolean) => void;
  clipboardAutoStage: boolean;
  handleChangeClipboardAutoStage: (enabled: boolean) => void;
  clipboardSensitiveFilter?: boolean;
  handleChangeClipboardSensitiveFilter?: (enabled: boolean) => void;
  offlineMode?: boolean;
  handleChangeOfflineMode?: (enabled: boolean) => void;
  handleExportDiagnostics?: () => Promise<string | null>;
  retentionMinutes: number;
  setRetentionMinutes: (minutes: number) => void;
  subagentRetentionMinutes: number;
  setSubagentRetentionMinutes: (minutes: number) => void;
  idleIntervalMin: number;
  setIdleIntervalMin: (value: number) => void;
  idleDurationMin: number;
  setIdleDurationMin: (value: number) => void;

  // Settings: notifications, shortcuts, language, main page
  approvalNoticeMode: ApprovalNoticeMode;
  handleChangeApprovalNoticeMode: (mode: ApprovalNoticeMode) => void;
  globalShortcutView: GlobalShortcutView | null;
  handleChangeGlobalShortcutConfig: (config: GlobalShortcutView["config"]) => void;
  language: AppLanguage;
  handleChangeLanguage: (language: AppLanguage) => void;
  handleOpenHooksFromSettings: () => void;
  handleOpenTokensFromSettings: () => void;
  handleOpenUsageFromSettings: () => void;
  availableRelease?: { version: string; notes?: string };
  openSettingsSubpage: (
    page: Exclude<SettingsPage, "main" | "hooks" | "tokens" | "usage">,
  ) => void;
  settingsTodayLabel: string;
  usageDisplaySummary: string;
  hooksSetupSummary: string;
  hooksNeedAttention: boolean;
  hooksNeedSetup: boolean;
  hookHealthAnalysis: HookHealthAnalysis;
  handleOpenHooks: () => void;
}

export function IslandPanelRouter(props: IslandPanelRouterProps) {
  const {
    panelView,
    sessions,
    sessionRequests,
    navigationSeqRef,
    setPanelView,
    applySnapshot,
    hookHealth,
    hookBusy,
    hookInstallError,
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
    selectedAgentRequest,
    busyDecision,
    filteredSessions,
    resolveActive,
    collapseIsland,
    justResolved,
    isExpandedChrome,
    navigateToSession,
    navigateToSubagent,
    navigateToSubagentList,
    handleArchiveSession,
    handleArchiveCompletedSubagents,
    handlePinSession,
    maxSubagentDisplay,
    setMaxSubagentDisplay,
    clipboardHistory,
    clipboardEnabled,
    setClipboardHistory,
    stageClipboardEntry,
    stagedFiles,
    removeStaged,
    clearStaged,
    playStashReaction,
    copyStagedPaths,
    onCopyStagedFly,
    dailyTokens,
    dailyTokensByModel,
    dailyTokensByAgent,
    heatmapDisplay,
    pricingRates,
    pricingModels,
    setPricingModels,
    foldedCounterDisplay,
    expandedCounterDisplay,
    settingsBadgeDisplay,
    setFoldedCounterDisplay,
    setExpandedCounterDisplay,
    salarySettings,
    setSalarySettings,
    setSettingsBadgeDisplay,
    setHeatmapDisplay,
    maxCompactIcons,
    maxCompactIconLimit,
    setMaxCompactIcons,
    supportsMicroIsland,
    windowsPetSize,
    windowsPetSnapToEdge,
    onChangePetSize,
    onChangePetSnapToEdge,
    onResetPetPosition,
    foldedIslandSize,
    handleChangeFoldedIslandSize,
    compactIndicator,
    setCompactIndicatorState,
    preferredMonitorName,
    handleChangePreferredMonitor,
    mediaCardEnabled,
    handleChangeMediaCardEnabled,
    artworkBackdropEnabled,
    handleChangeArtworkBackdropEnabled,
    lyricsEnabled,
    handleChangeLyricsEnabled,
    bluetoothDevices,
    bluetoothCardEnabled,
    bluetoothAlertEnabled,
    bluetoothAlertThreshold,
    handleChangeBluetoothCardEnabled,
    handleChangeBluetoothAlertEnabled,
    handleChangeBluetoothAlertThreshold,
    clipboardLimit,
    handleChangeClipboardLimit,
    handleChangeClipboardEnabled,
    clipboardAutoStage,
    handleChangeClipboardAutoStage,
    clipboardSensitiveFilter,
    handleChangeClipboardSensitiveFilter,
    offlineMode,
    handleChangeOfflineMode,
    handleExportDiagnostics,
    retentionMinutes,
    setRetentionMinutes,
    subagentRetentionMinutes,
    setSubagentRetentionMinutes,
    idleIntervalMin,
    setIdleIntervalMin,
    idleDurationMin,
    setIdleDurationMin,
    approvalNoticeMode,
    handleChangeApprovalNoticeMode,
    globalShortcutView,
    handleChangeGlobalShortcutConfig,
    language,
    handleChangeLanguage,
    handleOpenHooksFromSettings,
    handleOpenTokensFromSettings,
    handleOpenUsageFromSettings,
    openSettingsSubpage,
    settingsTodayLabel,
    usageDisplaySummary,
    hooksSetupSummary,
    hooksNeedAttention,
    hooksNeedSetup,
    hookHealthAnalysis,
    handleOpenHooks,
  } = props;
  const { t: tSettings } = useTranslation("settings");

  const claudeHookStatus = hookHealth?.claude ?? null;
  const codexHookStatus = hookHealth?.codex ?? null;
  const cursorHookStatus = hookHealth?.cursor ?? null;
  const zcodeHookStatus = hookHealth?.zcode ?? null;
  const geminiHookStatus = hookHealth?.gemini ?? null;
  const opencodeHookStatus = hookHealth?.opencode ?? null;
  const dshHookStatus = hookHealth?.dsh ?? null;
  const piHookStatus = hookHealth?.pi ?? null;

  const hookMenuAgents: HookMenuAgent[] = [
    {
      key: "claude",
      label: "Claude Code",
      status: claudeHookStatus,
      note: claudeHookStatus.settingsPath
        ? i18n.t("register.withPath", {
            ns: "hooks",
            path: claudeHookStatus.settingsPath,
            note: hookAgentNote("claude"),
          })
        : i18n.t("register.claude", {
            ns: "hooks",
            note: hookAgentNote("claude"),
          }),
      onInstall: handleInstallClaudeHooks,
      onUninstall: handleUninstallClaudeHooks,
      onRemoveCompetingHooks: handleRemoveCompetingClaudeHooks,
    },
    {
      key: "codex",
      label: "Codex",
      status: codexHookStatus,
      note: codexHookStatus.settingsPath
        ? i18n.t("register.withPath", {
            ns: "hooks",
            path: codexHookStatus.settingsPath,
            note: hookAgentNote("codex"),
          })
        : i18n.t("register.codex", {
            ns: "hooks",
            note: hookAgentNote("codex"),
          }),
      onInstall: handleInstallCodexHooks,
      onUninstall: handleUninstallCodexHooks,
    },
    {
      key: "cursor",
      label: "Cursor",
      status: cursorHookStatus,
      note: cursorHookStatus.settingsPath
        ? i18n.t("register.withPath", {
            ns: "hooks",
            path: cursorHookStatus.settingsPath,
            note: hookAgentNote("cursor"),
          })
        : i18n.t("register.cursor", {
            ns: "hooks",
            note: hookAgentNote("cursor"),
          }),
      onInstall: handleInstallCursorHooks,
      onUninstall: handleUninstallCursorHooks,
    },
    {
      key: "zcode",
      label: "ZCode",
      status: zcodeHookStatus,
      note: zcodeHookStatus.settingsPath
        ? i18n.t("register.withPath", {
            ns: "hooks",
            path: zcodeHookStatus.settingsPath,
            note: hookAgentNote("zcode"),
          })
        : i18n.t("register.zcode", {
            ns: "hooks",
            note: hookAgentNote("zcode"),
          }),
      onInstall: handleInstallZcodeHooks,
      onUninstall: handleUninstallZcodeHooks,
    },
    {
      key: "gemini",
      label: "Gemini CLI",
      status: geminiHookStatus,
      note: geminiHookStatus.settingsPath
        ? i18n.t("register.withPath", {
            ns: "hooks",
            path: geminiHookStatus.settingsPath,
            note: hookAgentNote("gemini"),
          })
        : i18n.t("register.gemini", {
            ns: "hooks",
            note: hookAgentNote("gemini"),
          }),
      onInstall: handleInstallGeminiHooks,
      onUninstall: handleUninstallGeminiHooks,
    },
    ...(IS_MACOS ? [{
      key: "antigravity",
      label: "Antigravity CLI / App",
      status: hookHealth?.antigravity ?? null,
      note: hookAgentNote("antigravity"),
      onInstall: () => handleAntigravityHooks(true),
      onUninstall: () => handleAntigravityHooks(false),
    }] : []),
    {
      key: "opencode",
      label: "OpenCode",
      status: opencodeHookStatus,
      note: opencodeHookStatus.settingsPath
        ? i18n.t("register.withPath", {
            ns: "hooks",
            path: opencodeHookStatus.settingsPath,
            note: hookAgentNote("opencode"),
          })
        : i18n.t("register.opencode", {
            ns: "hooks",
            note: hookAgentNote("opencode"),
          }),
      onInstall: handleInstallOpencodeHooks,
      onUninstall: handleUninstallOpencodeHooks,
    },
    {
      key: "dsh",
      label: "DeepSeek Harness",
      status: dshHookStatus,
      note: dshHookStatus.settingsPath
        ? i18n.t("register.withPath", {
            ns: "hooks",
            path: dshHookStatus.settingsPath,
            note: hookAgentNote("dsh"),
          })
        : i18n.t("register.dsh", {
            ns: "hooks",
            note: hookAgentNote("dsh"),
          }),
      onInstall: handleInstallDshHooks,
      onUninstall: handleUninstallDshHooks,
    },
    {
      key: "pi",
      label: "Pi",
      status: piHookStatus,
      note: piHookStatus.settingsPath
        ? i18n.t("register.withPath", {
            ns: "hooks",
            path: piHookStatus.settingsPath,
            note: hookAgentNote("pi"),
          })
        : i18n.t("register.pi", {
            ns: "hooks",
            note: hookAgentNote("pi"),
          }),
      onInstall: handleInstallPiHooks,
      onUninstall: handleUninstallPiHooks,
    },
  ];

  const subviewSession =
    panelView.kind === "session" || panelView.kind === "subagent" || panelView.kind === "subagentList"
      ? sessions.find((session) => session.sessionId === panelView.sessionId)
      : undefined;
  const subviewSubagent =
    panelView.kind === "subagent"
      ? subviewSession?.activeSubagents?.find((sub) => sub.agentId === panelView.agentId)
      : undefined;

  if (panelView.kind === "board") {
    return <Suspense fallback={null}>
      <TaskBoard sessions={sessions} working={props.working} turns={props.turns} rates={pricingRates}
        onOpen={navigateToSession} reviewFor={props.reviewFor} />
    </Suspense>;
  }

  if (panelView.kind === "subagent") {
    if (!subviewSubagent) {
      return null;
    }
    return (
      <SubagentDetailView
        agentId={subviewSubagent.agentId}
        agent={subviewSession?.agent ?? "other"}
        agentType={subviewSubagent.agentType}
        startedAt={subviewSubagent.startedAt}
        completedAt={subviewSubagent.completedAt ?? null}
        lastMessage={subviewSubagent.lastMessage ?? null}
        transcriptPath={subviewSubagent.agentTranscriptPath ?? null}
        onArchive={async () => {
          const next = await archiveSubagent(subviewSubagent.agentId).catch(() => null);
          if (next) {
            applySnapshot(next);
            ++navigationSeqRef.current;
            setPanelView({ kind: "home" });
          }
        }}
      />
    );
  }

  if (panelView.kind === "subagentList") {
    const session = sessions.find((s) => s.sessionId === panelView.sessionId);
    if (!session) return null;
    return (
      <SubagentListView
        subagents={session.activeSubagents ?? []}
        agent={session.agent}
        onSelectSubagent={(agentId) => navigateToSubagent(panelView.sessionId, agentId)}
        onArchiveCompletedSubagents={() => handleArchiveCompletedSubagents(panelView.sessionId)}
      />
    );
  }

  if (panelView.kind === "session") {
    const session = sessions.find((s) => s.sessionId === panelView.sessionId);
    return (
      <SessionChatView
        key={panelView.sessionId}
        sessionId={panelView.sessionId}
        transcriptPath={session?.transcriptPath ?? null}
        requests={sessionRequests}
        sessions={sessions}
        onOpen={navigateToSession}
        agent={session?.agent ?? "cursor"}
      />
    );
  }

  if (panelView.kind === "clipboard") {
    return (
      <Suspense fallback={null}>
      <ClipboardHistoryView
        entries={clipboardHistory}
        enabled={clipboardEnabled}
        onCopy={(id) => {
          copyClipboardEntry(id).catch(() => undefined);
        }}
        onClear={() => {
          clearClipboardHistory()
            .then(() => getClipboardHistory())
            .then(setClipboardHistory)
            .catch(() => undefined);
        }}
        onToggleFavorite={(id) => {
          toggleClipboardFavorite(id)
            .then((changed) => {
              if (!changed) return;
              return getClipboardHistory().then(setClipboardHistory);
            })
            .catch(() => undefined);
        }}
        onStageEntry={stageClipboardEntry}
      />
      </Suspense>
    );
  }

  if (panelView.kind === "fileStation") {
    return (
      <Suspense fallback={null}>
      <FileStationView
        files={stagedFiles}
        onCopy={(id, originRect) => {
          copyStagedFilesToClipboard([id]).catch(() => undefined);
          onCopyStagedFly(originRect);
        }}
        onCopyPaths={(ids) => {
          copyStagedPaths(ids);
        }}
        onReveal={(path) => {
          revealPath(path).catch(() => undefined);
        }}
        onRemove={removeStaged}
        onClear={clearStaged}
        onDragOut={(ids, dragAngle, originRect) => {
          // 先锚定原生拖拽会话，成功才播 spit（否则动画会"说谎"）；
          // 锚定失败回退为复制到剪贴板 + 飞行动画。
          void beginStagedFilesDrag(ids)
            .then((anchored) => {
              if (anchored) {
                playStashReaction("spit", { spitAngle: dragAngle });
              } else {
                copyStagedFilesToClipboard(ids).catch(() => undefined);
                onCopyStagedFly(originRect);
              }
            })
            .catch(() => undefined);
        }}
      />
      </Suspense>
    );
  }

  if (panelView.kind === "history") {
    return (
      <Suspense fallback={null}>
        <ApprovalHistoryView />
      </Suspense>
    );
  }

  if (panelView.kind === "settings") {
    if (panelView.page === "releaseNotes") {
      return (
        <Suspense fallback={null}>
          <ReleaseNotesView available={props.availableRelease} />
        </Suspense>
      );
    }

    if (panelView.page === "hooks") {
      return (
        <HooksView
          agents={hookMenuAgents}
          hookBusy={hookBusy}
          hookInstallError={hookInstallError}
          onInstallAll={handleInstallAllHooks}
          onUninstallAll={handleUninstallHooks}
        />
      );
    }

    if (panelView.page === "tokens") {
      return (
        <Suspense fallback={null}>
          <TokenHeatmapView
            presentationReady={props.presentationReady}
            todayTokens={dailyTokens}
            todayTokensByModel={dailyTokensByModel}
            todayTokensByAgent={dailyTokensByAgent}
            displayMode={heatmapDisplay}
            pricingRates={pricingRates}
            salarySettings={salarySettings}
          />
        </Suspense>
      );
    }

    if (panelView.page === "usage") {
      return (
        <Suspense fallback={null}>
          <UsageSettingsView
            foldedCounterDisplay={foldedCounterDisplay}
            expandedCounterDisplay={expandedCounterDisplay}
            settingsBadgeDisplay={settingsBadgeDisplay}
            heatmapDisplay={heatmapDisplay}
            onChangeFoldedCounterDisplay={setFoldedCounterDisplay}
            onChangeExpandedCounterDisplay={setExpandedCounterDisplay}
            onChangeSettingsBadgeDisplay={setSettingsBadgeDisplay}
            onChangeHeatmapDisplay={setHeatmapDisplay}
            salarySettings={salarySettings}
            onChangeSalarySettings={setSalarySettings}
            pricingModels={pricingModels}
            onPricingModelsChange={setPricingModels}
          />
        </Suspense>
      );
    }

    if (panelView.page === "island") {
      return (
        <IslandSettingsView
          energyMode={props.energyMode}
          onChangeEnergyMode={props.onChangeEnergyMode}
          maxCompactIcons={maxCompactIcons}
          maxCompactIconLimit={maxCompactIconLimit}
          onChangeMaxCompactIcons={(nextValue) =>
            setMaxCompactIcons(clampCompactIconLimit(nextValue, maxCompactIconLimit))
          }
          showFoldedIslandSizeSetting={false}
          showFoldedIconLimit={!supportsMicroIsland}
          isWindowsPet={supportsMicroIsland}
          windowsPetSize={windowsPetSize}
          windowsPetSnapToEdge={windowsPetSnapToEdge}
          onChangePetSize={onChangePetSize}
          onChangePetSnapToEdge={onChangePetSnapToEdge}
          onResetPetPosition={onResetPetPosition}
          foldedIslandSize={foldedIslandSize}
          onChangeFoldedIslandSize={handleChangeFoldedIslandSize}
          maxSubagentDisplay={maxSubagentDisplay}
          onChangeMaxSubagentDisplay={(nextValue) =>
            setMaxSubagentDisplay(clampMaxSubagentDisplay(nextValue))
          }
          showCompactIndicator={IS_MACOS}
          compactIndicator={compactIndicator}
          onChangeCompactIndicator={setCompactIndicatorState}
          preferredMonitorName={preferredMonitorName}
          onChangePreferredMonitor={handleChangePreferredMonitor}
        />
      );
    }

    if (panelView.page === "media") {
      return (
        <MediaSettingsView
          mediaCardEnabled={mediaCardEnabled}
          onChangeMediaCardEnabled={handleChangeMediaCardEnabled}
          artworkBackdropEnabled={artworkBackdropEnabled}
          onChangeArtworkBackdropEnabled={handleChangeArtworkBackdropEnabled}
          lyricsEnabled={lyricsEnabled}
          onChangeLyricsEnabled={handleChangeLyricsEnabled}
        />
      );
    }

    if (panelView.page === "bluetooth") {
      return (
        <BluetoothSettingsView
          bluetoothCardEnabled={bluetoothCardEnabled}
          onChangeBluetoothCardEnabled={handleChangeBluetoothCardEnabled}
          bluetoothAlertEnabled={bluetoothAlertEnabled}
          onChangeBluetoothAlertEnabled={handleChangeBluetoothAlertEnabled}
          bluetoothAlertThreshold={bluetoothAlertThreshold}
          onChangeBluetoothAlertThreshold={handleChangeBluetoothAlertThreshold}
        />
      );
    }

    if (panelView.page === "clipboard") {
      return (
        <ClipboardSettingsView
          clipboardHistoryEnabled={clipboardEnabled}
          onChangeClipboardHistoryEnabled={handleChangeClipboardEnabled}
          clipboardLimit={clipboardLimit}
          onChangeClipboardLimit={handleChangeClipboardLimit}
          clipboardAutoStage={clipboardAutoStage}
          onChangeClipboardAutoStage={handleChangeClipboardAutoStage}
          clipboardSensitiveFilter={clipboardSensitiveFilter}
          onChangeClipboardSensitiveFilter={handleChangeClipboardSensitiveFilter}
        />
      );
    }

    if (panelView.page === "sessions") {
      return (
        <SessionSettingsView
          retentionMinutes={retentionMinutes}
          onChangeRetentionMinutes={(nextValue) =>
            setRetentionMinutes(clampRetentionMinutes(nextValue))
          }
          subagentRetentionMinutes={subagentRetentionMinutes}
          onChangeSubagentRetentionMinutes={(nextValue) =>
            setSubagentRetentionMinutes(clampRetentionMinutes(nextValue))
          }
        />
      );
    }

    if (panelView.page === "mascot") {
      return (
        <MascotSettingsView
          idleIntervalMin={idleIntervalMin}
          onChangeIdleInterval={(v) => setIdleIntervalMin(clampIdleInterval(v))}
          idleDurationMin={idleDurationMin}
          onChangeIdleDuration={(v) => setIdleDurationMin(clampIdleDuration(v))}
        />
      );
    }

    if (panelView.page === "notifications") {
      return (
        <NotificationSettingsView
          mode={approvalNoticeMode}
          onChangeMode={handleChangeApprovalNoticeMode}
        />
      );
    }

    if (panelView.page === "rules") {
      return (
        <Suspense fallback={null}>
          <RulesSettingsView />
        </Suspense>
      );
    }

    if (panelView.page === "shortcuts") {
      return (
        <ShortcutSettingsView
          config={globalShortcutView?.config ?? DEFAULT_GLOBAL_SHORTCUTS}
          errors={globalShortcutView?.errors}
          onChangeEnabled={(enabled) =>
            handleChangeGlobalShortcutConfig({
              ...(globalShortcutView?.config ?? DEFAULT_GLOBAL_SHORTCUTS),
              enabled,
            })
          }
          onChangeAccelerator={(action: ShortcutAction, value: string) =>
            handleChangeGlobalShortcutConfig(
              withShortcutAction(
                globalShortcutView?.config ?? DEFAULT_GLOBAL_SHORTCUTS,
                action,
                value,
              ),
            )
          }
        />
      );
    }

    return (
      <Suspense fallback={null}>
        <SettingsView
          language={language}
          onChangeLanguage={handleChangeLanguage}
          onOpenHooks={handleOpenHooksFromSettings}
          onOpenTokens={handleOpenTokensFromSettings}
          onOpenUsage={handleOpenUsageFromSettings}
          onOpenReleaseNotes={() => openSettingsSubpage("releaseNotes")}
          availableVersion={props.availableRelease?.version}
          onOpenIsland={() => openSettingsSubpage("island")}
          onOpenMedia={() => openSettingsSubpage("media")}
          onOpenBluetooth={() => openSettingsSubpage("bluetooth")}
          onOpenClipboard={() => openSettingsSubpage("clipboard")}
          onOpenSessions={() => openSettingsSubpage("sessions")}
          onOpenMascot={() => openSettingsSubpage("mascot")}
          onOpenNotifications={() => openSettingsSubpage("notifications")}
          onOpenRules={() => openSettingsSubpage("rules")}
          onOpenShortcuts={() => openSettingsSubpage("shortcuts")}
          noticeModeLabel={tSettings(
            approvalNoticeMode === "notify"
              ? "notice.modeNotify"
              : "notice.modeInterrupt",
          )}
          todayLabel={settingsTodayLabel}
          todayBadgeMode={settingsBadgeDisplay}
          salarySettings={salarySettings}
          usageDisplaySummary={usageDisplaySummary}
          hooksSummary={hooksSetupSummary}
          hooksNeedAttention={hooksNeedAttention}
          hooksAllConnected={hookHealthAnalysis.allConnected}
          showMediaSettings={true}
          showBluetoothSettings={IS_MACOS}
          mediaCardEnabled={mediaCardEnabled}
          bluetoothCardEnabled={bluetoothCardEnabled}
          clipboardHistoryEnabled={clipboardEnabled}
          shortcutsEnabled={globalShortcutView?.config.enabled ?? true}
          offlineMode={offlineMode}
          onChangeOfflineMode={handleChangeOfflineMode}
          onExportDiagnostics={handleExportDiagnostics}
        />
      </Suspense>
    );
  }

  if (selectedAgentRequest) {
    const planModeType = getPlanModeType(selectedAgentRequest);
    const handlePlanResolve = (nextSnapshot: IslandSnapshot) => {
      applySnapshot(nextSnapshot);
      if (nextSnapshot.pendingCount === 0) {
        collapseIsland(true);
        deactivateAtoll(
          selectedAgentRequest.agent,
          selectedAgentRequest.session,
          selectedAgentRequest.cwd,
        ).catch(() => undefined);
      }
    };

    if (planModeType === "question") {
      return (
        <Suspense fallback={null}>
          <PlanQuestionCard
            request={selectedAgentRequest}
            onResolve={handlePlanResolve}
          />
        </Suspense>
      );
    }

    if (planModeType === "exitPlan") {
      return (
        <Suspense fallback={null}>
          <PlanApprovalCard
            request={selectedAgentRequest}
            onResolve={handlePlanResolve}
          />
        </Suspense>
      );
    }

    return (
      <ApprovalCard
        request={selectedAgentRequest}
        busyDecision={busyDecision}
        sessions={filteredSessions}
        onApprove={() => resolveActive(selectedAgentRequest, "approved")}
        onApproveWithInput={(updatedInput) =>
          resolveActive(selectedAgentRequest, "approved", false, "", undefined, updatedInput)
        }
        onDeny={(note) => resolveActive(selectedAgentRequest, "denied", false, note ?? "")}
        onAlwaysApprove={() => resolveActive(selectedAgentRequest, "approved", true)}
        onCreateRule={(scope) => resolveActive(selectedAgentRequest, "approved", false, "", scope)}
        onViewSession={navigateToSession}
        queueIndex={props.pendingQueueIndex}
        queueLength={props.pendingQueueLength}
        safeQueueCount={props.safeQueueCount}
        onSelectPrev={props.onSelectPrevPending}
        onSelectNext={props.onSelectNextPending}
        onApproveAllSafe={props.onApproveAllSafe}
      />
    );
  }

  if (filteredSessions.length > 0) {
    return (
      <SessionListView
        sessions={filteredSessions}
        activeRequest={selectedAgentRequest}
        justResolved={justResolved}
        isExpanded={isExpandedChrome}
        maxSubagentDisplay={maxSubagentDisplay}
        onSelectSession={navigateToSession}
        onSelectSubagent={navigateToSubagent}
        onArchiveSession={handleArchiveSession}
        onArchiveCompletedSubagents={handleArchiveCompletedSubagents}
        onPinSession={handlePinSession}
        onViewSubagentList={navigateToSubagentList}
      />
    );
  }

  return (
    <IdleView
      needsHookSetup={hooksNeedSetup}
      needsReconnect={hookHealthAnalysis.needsReconnect}
      disconnectedAgents={hookHealthAnalysis.disconnectedAgents}
      retrustAgents={hookHealthAnalysis.retrustAgents}
      onOpenHooks={handleOpenHooks}
    />
  );
}
