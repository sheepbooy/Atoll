import { render, screen, fireEvent } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TurnSummaryToast } from "./TurnSummaryToast";

describe("TurnSummaryToast", () => {
  it("renders status, duration, token delta, and cost, and fires callbacks", () => {
    const onOpen = vi.fn();
    const onDismiss = vi.fn();
    const event = {
      sessionId: "sess-1",
      agent: "claude",
      cwd: "/repo",
      status: "completed" as const,
      durationSecs: 95,
      deltaTokens: 12_400,
      deltaCostUsd: 0.042,
    };

    render(
      <TurnSummaryToast
        event={event}
        onOpen={onOpen}
        onDismiss={onDismiss}
      />,
    );

    expect(screen.getByText(/Claude/)).toBeInTheDocument();
    expect(screen.getByText("1m 35s · 12.4k tok · $0.042")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Claude/ }));
    expect(onOpen).toHaveBeenCalledWith(event);

    fireEvent.click(screen.getByRole("button", { name: /dismiss/i }));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it("renders stalled status tone", () => {
    render(
      <TurnSummaryToast
        event={{
          sessionId: "sess-2",
          agent: "codex",
          cwd: "/repo",
          status: "stalled",
          durationSecs: 18,
          deltaTokens: 0,
          deltaCostUsd: 0,
        }}
        onOpen={vi.fn()}
        onDismiss={vi.fn()}
      />,
    );
    expect(screen.getByRole("status")).toHaveClass("is-stalled");
    expect(screen.getByText("18s")).toBeInTheDocument();
  });
});
