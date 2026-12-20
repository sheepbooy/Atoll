import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { computeCompactPresentation, estimateCompactCounterWidths } from "./compactLayout";
import { markHookAgentConfigured } from "./hookAgentsConfigured";
import {
  IDLE_COLLAPSE_DELAY_MS,
  PANEL_EXIT_MS,
  RESOLVE_FEEDBACK_MS,
} from "./islandPresentation";
// Shared bridge lives in its own module so every App test file references the
// same mock objects; only the vi.mock declarations themselves are per-file.
import {
  appUpdateBridge,
  bridge,
  connectedHookHealth,
  emptyHookHealth,
  emptySnapshot,
  emitIslandHover,
  emitIslandOpen,
  emitPresentationSettled,
  emitRevealPhase,
  emitSnapshot,
  emitSettledPhase,
  flushCollapseAnimation,
  flushPanelExit,
  makeSession,
  makeSubagent,
  planQuestionRequest,
  planSingleQuestionRequest,
  request,
  resetAppTestBridge,
  waitForExpandedPanel,
  windowBridge,
} from "./test-utils/appTestBridge";
import { App } from "./App";
import { mockMotionPreference } from "./test-utils/motionPreference";

vi.mock("./appUpdate", () => ({
  checkAppUpdate: (...args: unknown[]) => appUpdateBridge.checkAppUpdate(...args),
  installAppUpdate: (...args: unknown[]) => appUpdateBridge.installAppUpdate(...args),
  getAppVersion: (...args: unknown[]) => appUpdateBridge.getAppVersion(...args),
  UPDATE_INITIAL_DELAY_MS: 3_000,
  UPDATE_RECHECK_MS: 6 * 60 * 60 * 1000,
  isTauriUpdateRuntime: () => true,
}));

vi.mock("./tauri", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./tauri")>();
  return {
    ...actual,
    ...bridge,
  };
});
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => windowBridge,
}));

const planApprovalRequest = {
  ...request,
  id: "plan-approval-1",
  command: "ExitPlanMode",
  detail: "Agent finished planning and wants approval to build.",
  toolInput: { plan: "# Plan\n1. Latch dismissed plan requests" },
};

const planSnapshot = {
  ...emptySnapshot,
  online: true,
  pendingCount: 1,
  activeRequest: planApprovalRequest,
  recent: [planApprovalRequest],
  hookHealth: connectedHookHealth,
};

describe("App", () => {
  beforeEach(() => {
    resetAppTestBridge();
  });

  it("keeps repeated collapse clicks inside the same panel exit", async () => {
    bridge.getSnapshot.mockResolvedValue({ ...emptySnapshot, online: true, sessions: [makeSession([])], hookHealth: connectedHookHealth });
    const { container } = render(<App />);
    fireEvent.pointerEnter(screen.getByLabelText("Atoll"));
    await waitFor(() => expect(container.querySelector(".is-opening")).not.toBeNull());
    await emitSettledPhase("expanded");
    vi.useFakeTimers();
    try {
      bridge.setIslandPresentation.mockClear();
      const collapse = screen.getByRole("button", { name: "Collapse Atoll" });
      fireEvent.click(collapse);
      fireEvent.click(collapse);
      expect(container.querySelector(".is-panel-exiting")).not.toBeNull();
      expect(bridge.setIslandPresentation).not.toHaveBeenCalled();
      await flushPanelExit();
      expect(bridge.setIslandPresentation).toHaveBeenCalledOnce();
      await emitSettledPhase("compact");
      expect(container.querySelector(".is-closing")).toBeNull();
    } finally { vi.useRealTimers(); }
  });

  it("settles immediately with reduced motion without waiting for a fallback event", async () => {
    mockMotionPreference(true);
    try {
      bridge.getSnapshot.mockResolvedValue({ ...emptySnapshot, online: true, sessions: [makeSession([])], hookHealth: connectedHookHealth });
      const { container } = render(<App />);
      fireEvent.pointerEnter(screen.getByLabelText("Atoll"));
      await waitFor(() => expect(container.querySelector(".island-panel")).not.toBeNull());
      const collapse = await screen.findByRole("button", { name: "Collapse Atoll" });
      bridge.setIslandPresentation.mockClear();
      fireEvent.click(collapse);
      await waitFor(() => expect(container.querySelector(".is-closing")).toBeNull());
      expect(bridge.setIslandPresentation).toHaveBeenCalledOnce();
      expect(container.querySelector(".is-compact")).not.toBeNull();
    } finally { vi.unstubAllGlobals(); }
  });

  it("ignores a rejected close after a hotkey has reopened the island", async () => {
    bridge.getSnapshot.mockResolvedValue({ ...emptySnapshot, online: true, sessions: [makeSession([])], hookHealth: connectedHookHealth });
    const { container } = render(<App />);
    fireEvent.pointerEnter(screen.getByLabelText("Atoll"));
    await waitFor(() => expect(container.querySelector(".is-opening")).not.toBeNull());
    await emitSettledPhase("expanded");
    let rejectClose: (reason: Error) => void = () => undefined;
    bridge.setIslandPresentation.mockImplementationOnce(() => new Promise<void>((_resolve, reject) => { rejectClose = reject; }));
    vi.useFakeTimers();
    try {
      fireEvent.click(screen.getByRole("button", { name: "Collapse Atoll" }));
      await flushPanelExit();
      expect(container.querySelector(".is-closing")).not.toBeNull();
      await act(async () => { emitIslandOpen?.("summon"); });
      await emitSettledPhase("expanded");
      await act(async () => { rejectClose(new Error("superseded")); });
      expect(container.querySelector(".island-panel")).not.toBeNull();
      expect(container.querySelector(".is-closing")).toBeNull();
    } finally { vi.useRealTimers(); }
  });

  it("retargets a closing island and ignores the superseded completion", async () => {
    const session = makeSession([]);
    const base = { ...emptySnapshot, online: true, sessions: [session], hookHealth: connectedHookHealth };
    bridge.getSnapshot.mockResolvedValue(base);
    const { container } = render(<App />);
    fireEvent.pointerEnter(screen.getByLabelText("Atoll"));
    await waitFor(() => expect(container.querySelector(".is-opening")).not.toBeNull());
    await emitSettledPhase("expanded");
    vi.useFakeTimers();
    bridge.setIslandPresentation.mockClear();
    fireEvent.click(screen.getByRole("button", { name: "Collapse Atoll" }));
    await flushPanelExit();
    const first = bridge.setIslandPresentation.mock.calls[bridge.setIslandPresentation.mock.calls.length - 1][0];
    expect(first.mode).toBe("compact");
    await act(async () => { emitSnapshot?.({ ...base, sessions: [] }); });
    const final = bridge.setIslandPresentation.mock.calls[bridge.setIslandPresentation.mock.calls.length - 1][0];
    expect(final.mode).toBe("dormant");
    expect(final.transitionId).not.toBe(first.transitionId);
    await act(async () => { emitPresentationSettled?.("compact", first.transitionId); });
    expect(container.querySelector(".is-closing")).not.toBeNull();
    await emitSettledPhase("dormant");
    expect(container.querySelector(".is-dormant")).not.toBeNull();
    const callCount = bridge.setIslandPresentation.mock.calls.length;
    await act(async () => {
      emitSnapshot?.({ ...base, sessions: [] });
      await vi.advanceTimersByTimeAsync(2500);
    });
    expect(bridge.setIslandPresentation.mock.calls).toHaveLength(callCount);
    vi.useRealTimers();
  });

  it("keeps the settings size when expanded header wings are remeasured", async () => {
    const width = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(200);
    bridge.getSnapshot.mockResolvedValue({ ...emptySnapshot, online: true, hookHealth: connectedHookHealth });
    render(<App />);
    fireEvent.pointerEnter(screen.getByLabelText("Atoll"));
    await waitFor(() => expect(screen.getByTitle("Drag window")).toBeInTheDocument());
    await emitSettledPhase("expanded");
    fireEvent.click(screen.getByRole("button", { name: "More options" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Settings" }));
    width.mockReturnValue(300);
    fireEvent(window, new Event("resize"));
    await waitFor(() => expect(bridge.setIslandPresentation.mock.calls.some(([options]) =>
      options.expandedWingRight && options.expandedSettings === true,
    )).toBe(true));
  });

  it("collapses to a persistent capsule that can be reopened", async () => {
    const { container } = render(<App />);
    await waitFor(() => expect(container.querySelector(".is-opening, .is-expanded")).not.toBeNull());
    await emitSettledPhase("expanded");
    const collapseButton = await screen.findByRole("button", { name: "Collapse Atoll" });

    vi.useFakeTimers();
    expect(fireEvent.mouseDown(collapseButton)).toBe(false);
    fireEvent.click(collapseButton);
    expect(collapseButton).not.toHaveFocus();
    await flushPanelExit();
    expect(container.querySelector(".is-closing")).not.toBeNull();

    await emitSettledPhase("compact");
    expect(bridge.setIslandPresentation).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "compact", compactWidth: expect.any(Number), compactLeftWidth: expect.any(Number) })
    );
    expect(container.querySelector(".is-compact")).not.toBeNull();

    fireEvent.click(screen.getByLabelText("Atoll"));
    await emitSettledPhase("expanded");
    expect(bridge.setIslandPresentation).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "expanded", compactWidth: expect.any(Number), expandedIdle: false, compactLeftWidth: expect.any(Number), animate: true, snap: false, expandedPlan: false, expandedSettings: false })
    );
    expect(container.querySelector(".is-expanded")).not.toBeNull();
    vi.useRealTimers();
  });

  it("still auto-collapses after the more button is clicked with a pointer", async () => {
    bridge.getSnapshot.mockResolvedValue({
      online: true,
      pendingCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [],
      hookHealth: connectedHookHealth,
    });
    const user = userEvent.setup();
    const { container } = render(<App />);
    const island = screen.getByLabelText("Atoll");

    fireEvent.pointerEnter(island);
    await waitFor(() => expect(container.querySelector(".is-expanded")).not.toBeNull());
    await emitSettledPhase("expanded");
    await waitFor(() =>
      expect(container.querySelector(".is-expanded:not(.is-opening)")).not.toBeNull(),
    );

    const moreButton = screen.getByRole("button", { name: "More options" });
    await user.click(moreButton);
    expect(moreButton).not.toHaveFocus();

    fireEvent.pointerLeave(island);
    await waitFor(
      () => expect(container.querySelector(".is-closing")).not.toBeNull(),
      { timeout: 1500 },
    );
    await emitSettledPhase("compact");
    await waitFor(
      () => expect(container.querySelector(".is-compact")).not.toBeNull(),
      { timeout: 1500 },
    );
  });

  it("auto-collapses after leaving a session opened from the list", async () => {
    const session = {
      sessionId: "session-1",
      agent: "claude" as const,
      cwd: "/tmp/project",
      pendingCount: 0,
      totalCount: 2,
      lastActivity: "2026-06-10T08:00:00Z",
      transcriptPath: null,
    };
    bridge.getSnapshot.mockResolvedValue({
      online: true,
      pendingCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [session],
      hookHealth: connectedHookHealth,
    });
    bridge.getSessionRequests.mockResolvedValue([]);
    bridge.getSessionTranscript.mockResolvedValue([]);
    const user = userEvent.setup();
    const { container } = render(<App />);
    const island = screen.getByLabelText("Atoll");

    fireEvent.pointerEnter(island);
    await waitFor(() => expect(container.querySelector(".is-expanded")).not.toBeNull());
    await emitSettledPhase("expanded");

    await user.click(await screen.findByRole("button", { name: /project/i }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Back" })).toBeInTheDocument(),
    );

    fireEvent.pointerLeave(island);
    await waitFor(
      () => expect(container.querySelector(".is-closing")).not.toBeNull(),
      { timeout: 1500 },
    );
    await emitSettledPhase("compact");
    await waitFor(
      () => expect(container.querySelector(".is-compact")).not.toBeNull(),
      { timeout: 1500 },
    );
  });

  it("collapses once after returning from a session even if tokens update mid-animation", async () => {
    const session = {
      sessionId: "session-1",
      agent: "claude" as const,
      cwd: "/tmp/project",
      pendingCount: 0,
      totalCount: 2,
      lastActivity: "2026-06-10T08:00:00Z",
      transcriptPath: null,
    };
    const lowTokens = {
      inputTokens: 100,
      outputTokens: 50,
      cacheReadTokens: 0,
      cacheCreationTokens: 0,
    };
    const highTokens = {
      inputTokens: 50_000_000,
      outputTokens: 50_000_000,
      cacheReadTokens: 0,
      cacheCreationTokens: 0,
    };
    const noNotch = { hasNotch: false, width: 0, height: 0 };
    const expectedCompactWidth = computeCompactPresentation(
      noNotch,
      1,
      3,
      lowTokens.inputTokens + lowTokens.outputTokens,
      0,
      { counterWidths: estimateCompactCounterWidths("tokens", lowTokens.inputTokens + lowTokens.outputTokens) },
    ).windowWidth;

    const baseSnapshot = {
      online: true,
      pendingCount: 0,
      archivedCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [session],
      dailyTokens: lowTokens,
      activeSessionTokens: lowTokens,
      hookHealth: connectedHookHealth,
    };
    bridge.getSnapshot.mockResolvedValue(baseSnapshot);
    bridge.getSessionRequests.mockResolvedValue([]);
    bridge.getSessionTranscript.mockResolvedValue([]);

    const user = userEvent.setup();
    const { container } = render(<App />);
    const island = screen.getByLabelText("Atoll");

    fireEvent.pointerEnter(island);
    await waitFor(() => expect(container.querySelector(".is-expanded")).not.toBeNull());
    await emitSettledPhase("expanded");

    await user.click(await screen.findByRole("button", { name: /project/i }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Back" })).toBeInTheDocument(),
    );
    await user.click(screen.getByRole("button", { name: "Back" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Collapse Atoll" })).toBeInTheDocument(),
    );

    await act(async () => {
      emitSnapshot?.({
        ...baseSnapshot,
        dailyTokens: highTokens,
        activeSessionTokens: lowTokens,
      });
    });

    bridge.setIslandPresentation.mockClear();
    bridge.setCompactLayout.mockClear();

    vi.useFakeTimers();
    fireEvent.click(screen.getByRole("button", { name: "Collapse Atoll" }));
    await flushPanelExit();
    expect(container.querySelector(".is-closing")).not.toBeNull();

    await act(async () => {
      emitSnapshot?.({
        ...baseSnapshot,
        dailyTokens: {
          inputTokens: 99_000_000,
          outputTokens: 99_000_000,
          cacheReadTokens: 0,
          cacheCreationTokens: 0,
        },
        activeSessionTokens: lowTokens,
      });
    });

    await emitSettledPhase("compact");

    const compactAnimatedCalls = bridge.setIslandPresentation.mock.calls.filter(
      (call) => call[0].mode === "compact" && call[0].animate !== false,
    );
    expect(compactAnimatedCalls).toHaveLength(1);
    expect(compactAnimatedCalls[0]?.[0].compactWidth).toBe(expectedCompactWidth);
    expect(container.querySelector(".is-compact")).not.toBeNull();
    vi.useRealTimers();
  });

  it("does not reopen from a stale hover event after manual collapse", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { container } = render(<App />);

    await waitFor(() => expect(emitIslandHover).not.toBeNull());
    await waitFor(() =>
      expect(container.querySelector(".is-expanded")).not.toBeNull(),
    );
    await emitSettledPhase("expanded");
    const collapseButton = await screen.findByRole("button", { name: "Collapse Atoll" });

    fireEvent.click(collapseButton);
    emitIslandHover?.({ hovering: true, cursorOverWindow: true });
    await flushPanelExit();
    expect(container.querySelector(".is-closing")).not.toBeNull();
    await emitSettledPhase("compact");

    expect(bridge.setIslandPresentation).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "compact", compactWidth: expect.any(Number), compactLeftWidth: expect.any(Number) })
    );
    expect(container.querySelector(".is-compact")).not.toBeNull();

    emitIslandHover?.({ hovering: false, cursorOverWindow: false });
    fireEvent.pointerEnter(screen.getByLabelText("Atoll"));
    await emitSettledPhase("expanded");
    expect(bridge.setIslandPresentation).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "expanded", compactWidth: expect.any(Number), expandedIdle: false, compactLeftWidth: expect.any(Number), animate: true, snap: false, expandedPlan: false, expandedSettings: false })
    );
    vi.useRealTimers();
  });

  it("does not re-expand from snapshot updates after collapsing a pending plan", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    bridge.getSnapshot.mockResolvedValue(planSnapshot);
    const { container } = render(<App />);

    await waitFor(() => expect(emitSnapshot).not.toBeNull());
    await waitFor(() =>
      expect(container.querySelector(".is-opening, .is-expanded")).not.toBeNull(),
    );
    await emitSettledPhase("expanded");
    const collapseButton = await screen.findByRole("button", { name: "Collapse Atoll" });

    fireEvent.click(collapseButton);
    await flushPanelExit();
    expect(container.querySelector(".is-closing")).not.toBeNull();
    await emitSettledPhase("compact");
    expect(container.querySelector(".is-compact")).not.toBeNull();
    bridge.setIslandPresentation.mockClear();

    // Repeated refreshes of the same pending plan must not pop it back open.
    await act(async () => {
      emitSnapshot?.(planSnapshot);
      emitSnapshot?.({
        ...planSnapshot,
        dailyTokens: { ...emptySnapshot.dailyTokens, inputTokens: 5_000 },
      });
    });
    expect(bridge.setIslandPresentation).not.toHaveBeenCalled();
    expect(container.querySelector(".is-compact")).not.toBeNull();

    // A brand-new plan request (different id) still auto-expands.
    const followUpPlan = { ...planApprovalRequest, id: "plan-approval-2" };
    await act(async () => {
      emitSnapshot?.({
        ...planSnapshot,
        pendingCount: 2,
        activeRequest: followUpPlan,
        recent: [planApprovalRequest, followUpPlan],
      });
    });
    expect(container.querySelector(".is-opening, .is-expanded")).not.toBeNull();
    await emitSettledPhase("expanded");
    expect(container.querySelector(".is-expanded")).not.toBeNull();
    vi.useRealTimers();
  });

  it("still re-expands for a non-plan approval after collapsing a pending plan", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    bridge.getSnapshot.mockResolvedValue(planSnapshot);
    const { container } = render(<App />);

    await waitFor(() => expect(emitSnapshot).not.toBeNull());
    await waitFor(() =>
      expect(container.querySelector(".is-opening, .is-expanded")).not.toBeNull(),
    );
    await emitSettledPhase("expanded");
    const collapseButton = await screen.findByRole("button", { name: "Collapse Atoll" });

    fireEvent.click(collapseButton);
    await flushPanelExit();
    await emitSettledPhase("compact");
    bridge.setIslandPresentation.mockClear();

    // A tool approval arriving on top of the dismissed plan keeps the
    // insistent behavior: the island pops back open.
    await act(async () => {
      emitSnapshot?.({
        ...planSnapshot,
        pendingCount: 2,
        activeRequest: request,
        recent: [planApprovalRequest, request],
      });
    });
    expect(container.querySelector(".is-opening, .is-expanded")).not.toBeNull();
    vi.useRealTimers();
  });

  it("summon hotkey toggles: holds the island open, then collapses on the second press", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    bridge.getSnapshot.mockResolvedValue({
      online: true,
      pendingCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [],
      hookHealth: connectedHookHealth,
    });
    const { container } = render(<App />);

    await waitFor(() => expect(emitIslandOpen).not.toBeNull());
    await waitFor(() =>
      expect(container.querySelector(".is-compact")).not.toBeNull(),
    );

    // First press → expand and HOLD: past the idle delay it must stay open.
    act(() => {
      emitIslandOpen?.("summon");
    });
    await emitSettledPhase("expanded");
    await waitFor(() =>
      expect(container.querySelector(".is-expanded")).not.toBeNull(),
    );
    await act(async () => {
      await vi.advanceTimersByTimeAsync(IDLE_COLLAPSE_DELAY_MS * 4);
    });
    expect(container.querySelector(".is-expanded")).not.toBeNull();

    // Second press while expanded → collapse.
    act(() => {
      emitIslandOpen?.("summon");
    });
    await flushPanelExit();
    expect(container.querySelector(".is-closing")).not.toBeNull();
    await emitSettledPhase("compact");
    expect(container.querySelector(".is-compact")).not.toBeNull();

    vi.useRealTimers();
  });

  it("non-summon open requests still expand then idle-collapse", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    bridge.getSnapshot.mockResolvedValue({
      online: true,
      pendingCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [],
      hookHealth: connectedHookHealth,
    });
    const { container } = render(<App />);

    await waitFor(() => expect(emitIslandOpen).not.toBeNull());
    await waitFor(() =>
      expect(container.querySelector(".is-compact")).not.toBeNull(),
    );

    act(() => {
      emitIslandOpen?.("focus");
    });
    await emitSettledPhase("expanded");
    await waitFor(() =>
      expect(container.querySelector(".is-expanded")).not.toBeNull(),
    );

    // The idle collapse scheduled by a focus open pulls the island back in.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(IDLE_COLLAPSE_DELAY_MS * 4);
    });
    await flushPanelExit();
    expect(container.querySelector(".is-closing")).not.toBeNull();
    await emitSettledPhase("compact");
    expect(container.querySelector(".is-compact")).not.toBeNull();

    vi.useRealTimers();
  });

  it("automatically collapses after the final approval while still focused and hovered", async () => {
    const { container } = render(<App />);
    await waitFor(() => expect(container.querySelector(".is-opening, .is-expanded")).not.toBeNull());
    await emitSettledPhase("expanded");
    const island = screen.getByLabelText("Atoll");
    const approveButton = await screen.findByRole("button", { name: "Approve" });

    fireEvent.pointerEnter(island);
    fireEvent.focus(approveButton);
    bridge.setIslandPresentation.mockClear();

    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      fireEvent.click(approveButton);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(RESOLVE_FEEDBACK_MS + PANEL_EXIT_MS);
      });
      await emitSettledPhase("dormant");
      expect(bridge.setIslandPresentation).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "dormant" })
      );
      expect(container.querySelector(".is-dormant")).not.toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("does not cancel opening when hover, focus, and click arrive together", async () => {
    bridge.getSnapshot.mockResolvedValue({
      online: true,
      pendingCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [],
      hookHealth: connectedHookHealth,
    });
    const { container } = render(<App />);
    const island = screen.getByLabelText("Atoll");

    fireEvent.pointerEnter(island);
    fireEvent.focus(island);
    fireEvent.click(island);

    await waitFor(() => expect(container.querySelector(".is-expanded")).not.toBeNull());
  });

  it("releases focus after dragging so leaving can collapse the island", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    bridge.getSnapshot.mockResolvedValue({
      online: true,
      pendingCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [],
      hookHealth: connectedHookHealth,
    });
    render(<App />);
    const island = screen.getByLabelText("Atoll");
    const header = screen.getByTitle("Hover to open");

    fireEvent.focus(island);
    await waitFor(() => expect(screen.getByTitle("Drag window")).toBeInTheDocument());
    await emitSettledPhase("expanded");
    fireEvent.mouseDown(header, { button: 0 });
    await waitFor(() => expect(windowBridge.startDragging).toHaveBeenCalledOnce());

    vi.useFakeTimers();
    fireEvent.pointerLeave(island);
    await vi.advanceTimersByTimeAsync(500);
    await flushPanelExit();
    await emitSettledPhase("dormant");
    // No active sessions → super-collapses into the dormant drawer.
    expect(bridge.setIslandPresentation).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "dormant" })
    );
    vi.useRealTimers();
    Reflect.deleteProperty(window, "__TAURI_INTERNALS__");
  });

  it("merges session updates during closing transition", async () => {
    const cursorSession = {
      sessionId: "session-cursor-ask",
      agent: "cursor" as const,
      cwd: "/tmp/ask-project",
      pendingCount: 0,
      totalCount: 0,
      lastActivity: "2026-06-10T08:00:00Z",
      transcriptPath: null,
      pinned: false,
      sessionHost: "unknown" as const,
      activeSubagents: [],
    };
    const baseSnapshot = {
      online: true,
      pendingCount: 0,
      archivedCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [],
      dailyTokens: emptySnapshot.dailyTokens,
      activeSessionTokens: emptySnapshot.activeSessionTokens,
      hookHealth: connectedHookHealth,
    };

    bridge.getSnapshot.mockResolvedValue(baseSnapshot);
    const { container } = render(<App />);
    const island = screen.getByLabelText("Atoll");

    fireEvent.pointerEnter(island);
    await waitFor(() => expect(container.querySelector(".is-expanded")).not.toBeNull());
    await emitSettledPhase("expanded");
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Collapse Atoll" })).toBeInTheDocument(),
    );

    vi.useFakeTimers();
    fireEvent.click(screen.getByRole("button", { name: "Collapse Atoll" }));
    await flushPanelExit();
    expect(container.querySelector(".is-closing")).not.toBeNull();

    await act(async () => {
      emitSnapshot?.({
        ...baseSnapshot,
        sessions: [cursorSession],
      });
      await emitPresentationSettled?.("compact");
    });

    vi.useRealTimers();

    await waitFor(() =>
      expect(container.querySelector(".compact-session-dot")).not.toBeNull(),
    );
  });

  it("reveals panel content mid-flight before settled and clears on collapse", async () => {
    bridge.getSnapshot.mockResolvedValue({
      ...emptySnapshot,
      online: true,
      sessions: [makeSession([])],
      hookHealth: connectedHookHealth,
    });
    const { container } = render(<App />);
    const island = screen.getByLabelText("Atoll");

    fireEvent.pointerEnter(island);
    await waitFor(() => expect(container.querySelector(".is-opening")).not.toBeNull());
    expect(container.querySelector(".is-reveal-ready")).toBeNull();
    expect(container.querySelector(".island-panel:not(.reminder-panel-host)")).toBeNull();

    await emitRevealPhase("expanded");
    expect(container.querySelector(".is-opening")).not.toBeNull();
    expect(container.querySelector(".is-reveal-ready")).not.toBeNull();
    expect(container.querySelector(".island-panel:not(.reminder-panel-host)")).not.toBeNull();

    await emitSettledPhase("expanded");
    expect(container.querySelector(".is-expanded")).not.toBeNull();
    expect(container.querySelector(".island-panel:not(.reminder-panel-host)")).not.toBeNull();

    vi.useFakeTimers();
    try {
      fireEvent.click(screen.getByRole("button", { name: "Collapse Atoll" }));
      await flushPanelExit();
      expect(container.querySelector(".is-closing")).not.toBeNull();
      expect(container.querySelector(".is-reveal-ready")).toBeNull();
      await emitSettledPhase("compact");
      expect(container.querySelector(".is-compact")).not.toBeNull();
      expect(container.querySelector(".is-reveal-ready")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("pulses compact island on new pending approval in notify mode and skips under reduced motion", async () => {
    window.localStorage.setItem("atoll:folded-island-size", "regular");
    bridge.usesMicroIsland.mockResolvedValue(true);
    bridge.getApprovalNoticeMode.mockResolvedValue("notify");
    const baseSnapshot = {
      ...emptySnapshot,
      online: true,
      sessions: [makeSession([])],
      hookHealth: connectedHookHealth,
    };
    bridge.getSnapshot.mockResolvedValue(baseSnapshot);

    const { container, unmount } = render(<App />);
    await waitFor(() => expect(container.querySelector(".is-compact")).not.toBeNull());
    bridge.pulseIslandShape.mockClear();

    await act(async () => {
      emitSnapshot?.({
        ...baseSnapshot,
        pendingCount: 1,
        activeRequest: request,
        recent: [request],
      });
    });

    await waitFor(() =>
      expect(bridge.pulseIslandShape).toHaveBeenCalledWith({
        widthDelta: 14,
        heightDelta: 3,
        outMs: 130,
        backMs: 240,
      }),
    );
    unmount();

    mockMotionPreference(true);
    try {
      bridge.pulseIslandShape.mockClear();
      const reduced = render(<App />);
      await waitFor(() => expect(reduced.container.querySelector(".is-compact")).not.toBeNull());
      await act(async () => {
        emitSnapshot?.({
          ...baseSnapshot,
          pendingCount: 1,
          activeRequest: { ...request, id: "request-reduced-motion" },
          recent: [{ ...request, id: "request-reduced-motion" }],
        });
      });
      expect(bridge.pulseIslandShape).not.toHaveBeenCalled();
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
