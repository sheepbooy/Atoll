import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { getTokenHistory, type TokenHistoryDay, type TokenUsage } from "./tauri";
import { TokenHeatmapView } from "./TokenHeatmapView";

vi.mock("./tauri", async (importOriginal) => ({
  ...await importOriginal<typeof import("./tauri")>(),
  getTokenHistory: vi.fn(),
}));

function usage(inputTokens: number): TokenUsage {
  return { inputTokens, outputTokens: 0, cacheReadTokens: 0, cacheCreationTokens: 0 };
}

function day(date: string, byAgent: Record<string, TokenUsage>): TokenHistoryDay {
  return {
    date,
    ...usage(Object.values(byAgent).reduce((total, agent) => total + agent.inputTokens, 0)),
    byAgent,
  };
}

afterEach(() => vi.useRealTimers());

it("filters the agent breakdown to the date range or the selected heatmap day", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 11, 2, 12));
  vi.mocked(getTokenHistory).mockResolvedValue({
    timezone: "Asia/Shanghai",
    days: [
      day("2026-02-17", { opencode: usage(10) }),
      day("2026-09-01", { gemini: usage(20) }),
      day("2026-09-02", { pi: usage(30) }),
      day("2026-11-30", { codex: usage(40), cursor: usage(0) }),
      day("2026-12-02", { claude: usage(50) }),
    ],
  });

  render(
    <TokenHeatmapView
      todayTokens={usage(80)}
      todayTokensByAgent={{ claude: usage(50), antigravity: usage(30) }}
    />,
  );
  const breakdown = within(await screen.findByRole("region", { name: "Agent breakdown" }));
  const startDate = breakdown.getByLabelText("Start date");
  const endDate = breakdown.getByLabelText("End date");
  expect(startDate).toHaveValue("2026-09-02");
  expect(endDate).toHaveValue("2026-12-02");
  expect(getTokenHistory).toHaveBeenCalledWith(365);
  expect(await breakdown.findByText("Claude")).toBeInTheDocument();
  expect(breakdown.getByText("Codex")).toBeInTheDocument();
  expect(breakdown.getByText("Pi")).toBeInTheDocument();
  expect(breakdown.getByText("Antigravity")).toBeInTheDocument();
  expect(breakdown.queryByText("Gemini")).not.toBeInTheDocument();
  expect(breakdown.queryByText("Cursor")).not.toBeInTheDocument();

  fireEvent.change(startDate, { target: { value: "2026-02-01" } });
  fireEvent.change(endDate, { target: { value: "2026-02-28" } });
  expect(breakdown.getByText("OpenCode")).toBeInTheDocument();
  expect(breakdown.queryByText("Claude")).not.toBeInTheDocument();

  const novemberDay = screen.getByRole("gridcell", { name: /Nov 30, 2026/ });
  fireEvent.click(novemberDay);
  expect(novemberDay).toHaveAttribute("aria-selected", "true");
  expect(breakdown.getByText("Codex")).toBeInTheDocument();
  expect(breakdown.queryByText("Cursor")).not.toBeInTheDocument();
  expect(breakdown.queryByText("OpenCode")).not.toBeInTheDocument();

  fireEvent.click(breakdown.getByRole("button", { name: "Back to range" }));
  expect(novemberDay).toHaveAttribute("aria-selected", "false");
  expect(breakdown.getByText("OpenCode")).toBeInTheDocument();

  fireEvent.click(screen.getByRole("gridcell", { name: /Dec 1, 2026/ }));
  expect(breakdown.getByText("No agent data")).toBeInTheDocument();
  fireEvent.click(breakdown.getByRole("button", { name: "Last 3 months" }));
  expect(startDate).toHaveValue("2026-09-02");
  expect(endDate).toHaveValue("2026-12-02");
  expect(breakdown.getByText("Claude")).toBeInTheDocument();
});
