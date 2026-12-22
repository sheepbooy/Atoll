import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { makeSession } from "../test-utils/appTestBridge";
import { copyWorkspaceText, getSessionTranscript, getTokenHistory, sendSessionFollowup } from "../tauri";
import { readDraft, saveAlias, sessionKey, taskGroup, writeDraft, type ObservedTurn } from "../sessionWorkspace";
import { localDayKey } from "../tokenHeatmap";
import { SessionChatView } from "./SessionChatView";
import { ApprovalContext } from "./ApprovalContext";
import TaskBoard from "./TaskBoard";

vi.mock("../tauri", async (original) => ({
  ...await original<typeof import("../tauri")>(),
  getSessionTranscript: vi.fn(),
  copyWorkspaceText: vi.fn(),
  sendSessionFollowup: vi.fn(),
  getTokenHistory: vi.fn(),
}));

const source = makeSession([], { sessionId: "source", cwd: "/work/alpha", transcriptPath: "/demo" });
const target = makeSession([], { sessionId: "target", agent: "codex", cwd: "/work/beta" });
const sessions = [source, target];
const onOpen = vi.fn();
const chat = <SessionChatView {...source} sessions={sessions} requests={[]} onOpen={onOpen}/>;
const turn: ObservedTurn = {
  agent: source.agent, sessionId: source.sessionId, cwd: source.cwd, status: "completed",
  durationSecs: 57, deltaTokens: 68, deltaCostUsd: 0, receivedAt: Date.now(), files: ["app.ts"],
  testsPassed: 1, testsFailed: 0,
};
const board = <TaskBoard sessions={sessions} turns={[turn]} rates={{}} working={new Set([sessionKey(target)])}
  onOpen={onOpen} reviewFor={() => undefined}/>;
beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(getSessionTranscript).mockResolvedValue([{ role: "assistant", content: "newest" }]);
});
afterEach(() => {
  for (const session of sessions) {
    writeDraft(session, "");
    saveAlias(session, "");
  }
});

it("loads older messages, filters the loaded history and copies just the fenced code", async () => {
  const messages = Array.from({ length: 72 }, (_, i) => ({ role: "assistant" as const, content: "item " + i }));
  messages[0].content = "~~~ts\nconst answer = 42;\n~~~\n";
  vi.mocked(getSessionTranscript).mockImplementation(async (_, limit = 50) => messages.slice(-limit));
  render(chat);
  fireEvent.click(await screen.findByText("Load earlier"));
  fireEvent.click(await screen.findByText("Copy code"));
  expect(copyWorkspaceText).toHaveBeenCalledWith("const answer = 42;");
  expect(getSessionTranscript).toHaveBeenLastCalledWith("/demo", 100);
  await screen.findByText("Copied");
  fireEvent.change(screen.getByRole("searchbox"), { target: { value: "ANSWER" } });
  expect(screen.queryByText("item 71")).toBeNull();
  expect(screen.getByText("1 / 72")).toBeVisible();
  fireEvent.click(screen.getByText("Latest"));
  expect(screen.getByText("item 71")).toBeVisible();
});

it("keeps the previous top message in place when earlier history is prepended", async () => {
  const rows = Array.from({ length: 75 }, (_, i) => ({ role: "user" as const, content: "row " + i }));
  vi.mocked(getSessionTranscript).mockImplementation(async (_, limit = 50) => rows.slice(-limit));
  const { container } = render(chat);
  const earlier = await screen.findByText("Load earlier");
  const list = container.querySelector(".chat-messages") as HTMLElement;
  Object.defineProperties(list, {
    clientHeight: { value: 300 },
    scrollHeight: { get: () => list.childElementCount * 20 },
  });
  list.scrollTop = 80;
  fireEvent.scroll(list);
  fireEvent.click(earlier);
  await screen.findByText("row 0");
  expect(list.scrollTop).toBe(80 + 25 * 20);
});

it("keeps drafts across navigation, IME composition and failed delivery", async () => {
  vi.mocked(sendSessionFollowup).mockRejectedValueOnce(new Error("offline"))
    .mockResolvedValueOnce({ mode: "dispatched", message: "" });
  const view = render(chat);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "try again" } });
  view.unmount();
  render(chat);
  const input = screen.getByRole("textbox");
  expect(input).toHaveValue("try again");
  fireEvent.keyDown(input, { key: "Enter", isComposing: true });
  fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
  expect(sendSessionFollowup).not.toHaveBeenCalled();
  fireEvent.keyDown(input, { key: "Enter" });
  await screen.findByText("offline");
  expect(readDraft(source)).toBe("try again");
  fireEvent.keyDown(input, { key: "Enter" });
  await waitFor(() => expect(input).toHaveValue(""));
  expect(readDraft(source)).toBe("");
});

it("hands off an editable excerpt without overwriting or sending the destination draft", async () => {
  writeDraft(target, "existing draft");
  render(chat);
  await screen.findByText("newest");
  fireEvent.click(screen.getByText("Hand off"));
  fireEvent.change(screen.getByRole("combobox"), { target: { value: sessionKey(target) } });
  const editor = screen.getByRole("textbox", { name: "Hand off" });
  expect((editor as HTMLTextAreaElement).value).toContain("newest");
  fireEvent.change(editor, { target: { value: "reviewed" } });
  fireEvent.click(screen.getByText("Append to draft"));
  expect(readDraft(target)).toBe("existing draft\n\nreviewed");
  expect(onOpen).toHaveBeenCalledWith(target.sessionId);
  expect(sendSessionFollowup).not.toHaveBeenCalled();
});

it("loads approval context only on demand, skipping tool events and older text", async () => {
  vi.mocked(getSessionTranscript).mockResolvedValue([
    { role: "user", content: "older" }, { role: "user", content: "first" },
    { role: "assistant", content: "second" }, { role: "assistant", content: "sensitive", toolName: "Bash" },
    { role: "user", content: "third" },
  ]);
  render(<ApprovalContext session={source}/>);
  expect(getSessionTranscript).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Recent conversation"));
  expect(await screen.findByText("first")).toBeVisible();
  expect(screen.queryByText("older")).toBeNull();
  expect(screen.queryByText("sensitive")).toBeNull();
});

it("prioritizes pending reviews, groups live sessions, and searches local aliases", () => {
  expect(taskGroup({ ...source, pendingCount: 2 }, new Set(), turn)).toBe("pending");
  expect(taskGroup(source, new Set(), { ...turn, status: "failed" })).toBe("attention");
  const { container } = render(board);
  expect(container.querySelector('[data-group="completed"]')).toHaveTextContent("alpha");
  expect(container.querySelector('[data-group="running"]')).toHaveTextContent("beta");
  fireEvent.click(screen.getByText("alpha").closest("article")!.querySelector('[title="Rename session"]')!);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Release build" } });
  fireEvent.click(screen.getByText("Save"));
  fireEvent.change(screen.getByRole("searchbox"), { target: { value: "release" } });
  expect(screen.queryByText("beta")).toBeNull();
  fireEvent.click(screen.getByText("Release build"));
  expect(onOpen).toHaveBeenCalledWith(source.sessionId);
  fireEvent.click(screen.getByTitle("Rename session"));
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "" } });
  fireEvent.click(screen.getByText("Save"));
  expect(screen.getByText("No matches")).toBeVisible();
});

it("combines local-day usage with observed turns and never prices unknown models as free", async () => {
  const usage = { inputTokens: 98, outputTokens: 2, cacheReadTokens: 0, cacheCreationTokens: 0 };
  vi.mocked(getTokenHistory).mockResolvedValue({ timezone: "local", days: [{
    date: localDayKey(new Date()), ...usage, byAgent: {}, byProject: { alpha: usage },
    byProjectModel: { alpha: { unknown: usage } },
  }] });
  render(board);
  fireEvent.click(screen.getByText("Daily report"));
  fireEvent.click(await screen.findByText("Copy report"));
  const report = vi.mocked(copyWorkspaceText).mock.calls[0][0];
  expect(report).toContain("alpha · 100 tok · Pricing incomplete");
  expect(report).toContain("app.ts");
  expect(report).toContain("1 passed, 0 failed");
  await screen.findByText("Copied");
});
