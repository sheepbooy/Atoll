import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { computeCollapsedWindowWidth } from "./compactLayout";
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

describe("App", () => {
  beforeEach(() => {
    resetAppTestBridge();
  });

  it("navigates to another agent from the board and returns to the board", async () => {
    bridge.getSnapshot.mockResolvedValue({
      ...emptySnapshot, online: true, hookHealth: connectedHookHealth,
      sessions: [makeSession([]), makeSession([], { agent: "codex", sessionId: "other", cwd: "/tmp/other-app" })],
    });
    const { container } = render(<App />);
    await waitForExpandedPanel(container);
    fireEvent.click(screen.getByRole("button", { name: "Task board" }));
    fireEvent.click(await screen.findByText("other-app"));
    expect(await screen.findByRole("searchbox", { name: "Search loaded messages" })).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByText("Daily report")).toBeVisible();
  });

  it("loads Cursor session detail from a known transcript path without resolving by session", async () => {
    const session = {
      sessionId: "cursor-session-1",
      agent: "cursor" as const,
      cwd: "/tmp/cursor-project",
      pendingCount: 0,
      totalCount: 1,
      lastActivity: "2026-06-10T08:00:00Z",
      transcriptPath: "/tmp/cursor-project/transcript.jsonl",
      pinned: false,
      sessionHost: "cursorIde" as const,
      activeSubagents: [],
    };
    bridge.getSnapshot.mockResolvedValue({
      ...emptySnapshot,
      online: true,
      sessions: [session],
      hookHealth: connectedHookHealth,
    });
    bridge.getSessionRequests.mockResolvedValue([]);
    bridge.getSessionTranscript.mockResolvedValue([
      { role: "user", content: "hello cursor" },
    ]);
    bridge.getSessionChat.mockClear();
    bridge.getSessionTranscript.mockClear();
    const user = userEvent.setup();
    const { container } = render(<App />);

    await waitForExpandedPanel(container);
    await user.click(await screen.findByRole("button", { name: /cursor-project/i }));

    await waitFor(() =>
      expect(bridge.getSessionTranscript).toHaveBeenCalledWith(
        "/tmp/cursor-project/transcript.jsonl",
      ),
    );
    expect(bridge.getSessionChat).not.toHaveBeenCalled();
    expect(screen.getByText("hello cursor")).toBeInTheDocument();
    expect(bridge.setIslandPresentation).toHaveBeenLastCalledWith(
      expect.objectContaining({ mode: "expanded", expandedSettings: true }),
    );
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(bridge.setIslandPresentation).toHaveBeenLastCalledWith(
      expect.objectContaining({ mode: "expanded", expandedSettings: false }),
    );
  });

  it.each(["antigravity", "dsh"] as const)(
    "loads and refreshes %s session history and keeps its launch button in the header",
    async (agent) => {
      const session = makeSession([], { agent, cwd: "/tmp/agent-project" });
      const secondSession = makeSession([], {
        agent,
        sessionId: "second-session",
        cwd: "/tmp/other-project",
      });
      bridge.getSnapshot.mockResolvedValue({
        ...emptySnapshot,
        online: true,
        sessions: [session, secondSession],
        hookHealth: connectedHookHealth,
      });
      bridge.getSessionTranscript.mockClear();
      let completeInitialLoad!: (messages: []) => void;
      bridge.getSessionChat
        .mockImplementationOnce(() => new Promise((resolve) => { completeInitialLoad = resolve; }))
        .mockRejectedValueOnce(new Error("Log read failed"))
        .mockResolvedValueOnce([
          { role: "user", content: "hello from the user" },
          { role: "assistant", content: "reply from the agent" },
        ])
        .mockResolvedValue([]);
      const { container } = render(<App />);
      await waitForExpandedPanel(container);

      vi.useFakeTimers();
      try {
        fireEvent.click(screen.getByRole("button", { name: /agent-project/i }));
        expect(bridge.getSessionChat).toHaveBeenCalledWith(session.sessionId);
        expect(bridge.getSessionTranscript).not.toHaveBeenCalled();
        expect(screen.getByText("Loading conversation...")).toBeInTheDocument();
        await act(async () => completeInitialLoad([]));
        expect(screen.getByText("No conversation history.")).toBeInTheDocument();

        await act(async () => vi.advanceTimersByTimeAsync(2000));
        expect(screen.getByText("Transcript unavailable.")).toBeInTheDocument();
        await act(async () => vi.advanceTimersByTimeAsync(2000));
        expect(screen.getByText("hello from the user")).toBeInTheDocument();
        expect(screen.getByText("reply from the agent")).toBeInTheDocument();

        const expectedJumpLabel = agent === "antigravity" ? "Open Antigravity" : "Terminal";
        const back = screen.getByRole("button", { name: "Back" });
        const open = screen.getByRole("button", { name: expectedJumpLabel });
        expect(back.parentElement).toHaveClass("header-main");
        expect(open.parentElement).toHaveClass("island-header");
        fireEvent.click(back);
        expect(container.querySelector(".header-actions")).not.toBeNull();
        fireEvent.click(screen.getByRole("button", { name: /other-project/i }));
        expect(screen.queryByText("reply from the agent")).toBeNull();
        expect(bridge.getSessionChat).toHaveBeenLastCalledWith(secondSession.sessionId);
        fireEvent.click(screen.getByRole("button", { name: expectedJumpLabel }));
        expect(bridge.openAgentApp).toHaveBeenCalledWith(agent, secondSession.cwd, secondSession.sessionId);
      } finally {
        vi.useRealTimers();
      }
    },
  );

  it("opens the subagent list with counts, archive action, and detail navigation", async () => {
    const subagents = [
      makeSubagent(1, { agentType: "worker-alpha" }),
      makeSubagent(2, {
        agentType: "worker-beta",
        completedAt: "2026-06-10T08:04:00Z",
        lastMessage: "done",
      }),
      makeSubagent(3, { agentType: "worker-gamma" }),
    ];
    const session = makeSession(subagents);
    const snapshot = {
      ...emptySnapshot,
      online: true,
      sessions: [session],
      hookHealth: connectedHookHealth,
    };
    bridge.getSnapshot.mockResolvedValue(snapshot);
    bridge.archiveCompletedSubagents.mockResolvedValue(snapshot);
    bridge.getSessionTranscript.mockResolvedValue([]);
    const user = userEvent.setup();
    const { container } = render(<App />);

    await waitForExpandedPanel(container);
    await user.click(screen.getByTitle("View all subagents"));

    expect(screen.getByText("Subagents (3)")).toBeInTheDocument();
    expect(screen.getByText("2 running")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Archive completed/i }));
    expect(bridge.archiveCompletedSubagents).toHaveBeenCalledWith(
      "session-subagents",
    );

    await user.click(screen.getByRole("button", { name: /worker-alpha/i }));
    expect(bridge.setIslandPresentation).toHaveBeenLastCalledWith(
      expect.objectContaining({ mode: "expanded", expandedSettings: true }),
    );
    expect(
      screen.getByRole("heading", { name: "worker-alpha" }),
    ).toBeInTheDocument();
  });

  it("virtualizes large subagent lists while preserving scroll navigation", async () => {
    const subagents = Array.from({ length: 80 }, (_, index) =>
      makeSubagent(index),
    );
    const session = makeSession(subagents);
    bridge.getSnapshot.mockResolvedValue({
      ...emptySnapshot,
      online: true,
      sessions: [session],
      hookHealth: connectedHookHealth,
    });
    bridge.getSessionTranscript.mockResolvedValue([]);
    const user = userEvent.setup();
    const { container } = render(<App />);

    await waitForExpandedPanel(container);
    await user.click(screen.getByTitle("View all subagents"));

    expect(screen.getByText("Subagents (80)")).toBeInTheDocument();
    expect(
      container.querySelectorAll(".subagent-list-item").length,
    ).toBeLessThan(80);
    expect(screen.queryByText("worker-000")).not.toBeInTheDocument();

    const listBody = container.querySelector(".subagent-list-body");
    expect(listBody).not.toBeNull();
    fireEvent.scroll(listBody!, {
      target: { scrollTop: 80 * 52 },
    });

    await waitFor(() =>
      expect(screen.getByText("worker-000")).toBeInTheDocument(),
    );
    await user.click(screen.getByRole("button", { name: /worker-000/i }));
    expect(
      screen.getByRole("heading", { name: "worker-000" }),
    ).toBeInTheDocument();
  });
});
