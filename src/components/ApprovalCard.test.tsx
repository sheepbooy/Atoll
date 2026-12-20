import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ApprovalCard } from "./ApprovalCard";
import type { PermissionRequest } from "../tauri";

function makeRequest(overrides: Partial<PermissionRequest> = {}): PermissionRequest {
  return {
    id: "req-1",
    agent: "claude",
    session: "session-1",
    command: "Bash: npm test",
    detail: "",
    cwd: "/work/atoll",
    requestedAt: "2026-09-21T00:00:00Z",
    status: "pending",
    supportsAlways: true,
    ...overrides,
  };
}

function renderCard(props: { onCreateRule?: (scope: string) => void } = {}) {
  return render(
    <ApprovalCard
      request={makeRequest()}
      busyDecision={null}
      sessions={[]}
      onApprove={vi.fn()}
      onDeny={vi.fn()}
      onAlwaysApprove={vi.fn()}
      onCreateRule={props.onCreateRule}
      onViewSession={vi.fn()}
    />,
  );
}

describe("ApprovalCard rule scope menu", () => {
  it("keeps the always button a direct session-level action", () => {
    const onAlwaysApprove = vi.fn();
    render(
      <ApprovalCard
        request={makeRequest()}
        busyDecision={null}
        sessions={[]}
        onApprove={vi.fn()}
        onDeny={vi.fn()}
        onAlwaysApprove={onAlwaysApprove}
        onViewSession={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: /Always/ }));
    expect(onAlwaysApprove).toHaveBeenCalledTimes(1);
  });

  it("opens the scope menu from the chevron and creates a rule for the chosen scope", () => {
    const onCreateRule = vi.fn();
    renderCard({ onCreateRule });

    fireEvent.click(screen.getByRole("button", { name: "Always allow with a rule" }));
    expect(screen.getByText("This command · this project")).toBeInTheDocument();
    expect(screen.getByText("Everything in this project")).toBeInTheDocument();

    fireEvent.click(screen.getByText("This command · this project"));
    expect(onCreateRule).toHaveBeenCalledWith("command_project");
    // The menu closes after picking a scope.
    expect(screen.queryByText("This command · anywhere")).not.toBeInTheDocument();
  });

  it("falls back to session scope from the menu", () => {
    const onAlwaysApprove = vi.fn();
    render(
      <ApprovalCard
        request={makeRequest()}
        busyDecision={null}
        sessions={[]}
        onApprove={vi.fn()}
        onDeny={vi.fn()}
        onAlwaysApprove={onAlwaysApprove}
        onCreateRule={vi.fn()}
        onViewSession={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Always allow with a rule" }));
    fireEvent.click(screen.getByText("This session"));
    expect(onAlwaysApprove).toHaveBeenCalledTimes(1);
  });

  it("hides the scope chevron when rule creation is unavailable", () => {
    renderCard();

    expect(
      screen.queryByRole("button", { name: "Always allow with a rule" }),
    ).not.toBeInTheDocument();
  });
});

describe("ApprovalCard agent identity", () => {
  it("renders DeepSeek Harness approvals with the DSH label and mascot", () => {
    const { container } = render(
      <ApprovalCard
        request={makeRequest({
          agent: "dsh",
          command: "Bash: npm test",
          detail: "Run tests",
        })}
        busyDecision={null}
        sessions={[]}
        onApprove={vi.fn()}
        onDeny={vi.fn()}
        onAlwaysApprove={vi.fn()}
        onViewSession={vi.fn()}
      />,
    );

    expect(screen.getByText("DSH")).toBeInTheDocument();
    expect(container.querySelector(".dsh")).not.toBeNull();
  });
});

describe("ApprovalCard Phase 3 UX upgrades", () => {
  it("submits deny with reason via inline note input or quick chip", () => {
    const onDeny = vi.fn();
    render(
      <ApprovalCard
        request={makeRequest()}
        busyDecision={null}
        sessions={[]}
        onApprove={vi.fn()}
        onDeny={onDeny}
        onAlwaysApprove={vi.fn()}
        onViewSession={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Deny with reason" }));
    fireEvent.change(screen.getByPlaceholderText(/Tell the agent why/i), {
      target: { value: "Use read-only command" },
    });
    fireEvent.keyDown(screen.getByPlaceholderText(/Tell the agent why/i), { key: "Enter" });
    expect(onDeny).toHaveBeenCalledWith("Use read-only command");
  });

  it("requires double confirmation before approving high-risk requests", () => {
    const onApprove = vi.fn();
    render(
      <ApprovalCard
        request={makeRequest({ command: "Bash: rm -rf /tmp/x", riskLevel: "danger" })}
        busyDecision={null}
        sessions={[]}
        onApprove={onApprove}
        onDeny={vi.fn()}
        onAlwaysApprove={vi.fn()}
        onViewSession={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: /Approve/ }));
    expect(onApprove).not.toHaveBeenCalled();
    expect(screen.getByText("Confirm high-risk")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Confirm high-risk/ }));
    expect(onApprove).toHaveBeenCalledTimes(1);
  });

  it("allows editing command and approving with updatedInput", () => {
    const onApproveWithInput = vi.fn();
    render(
      <ApprovalCard
        request={makeRequest({
          toolName: "Bash",
          toolInput: { command: "npm test -- --watch" },
        })}
        busyDecision={null}
        sessions={[]}
        onApprove={vi.fn()}
        onApproveWithInput={onApproveWithInput}
        onDeny={vi.fn()}
        onAlwaysApprove={vi.fn()}
        onViewSession={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Edit command" }));
    fireEvent.change(screen.getByDisplayValue("npm test -- --watch"), {
      target: { value: "npm test -- --run" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Approve edited/ }));
    expect(onApproveWithInput).toHaveBeenCalledWith({ command: "npm test -- --run" });
  });

  it("renders queue navigator and approve-all-safe button when multiple pending", () => {
    const onSelectNext = vi.fn();
    const onApproveAllSafe = vi.fn();
    render(
      <ApprovalCard
        request={makeRequest()}
        busyDecision={null}
        sessions={[]}
        onApprove={vi.fn()}
        onDeny={vi.fn()}
        onAlwaysApprove={vi.fn()}
        onViewSession={vi.fn()}
        queueIndex={0}
        queueLength={3}
        safeQueueCount={2}
        onSelectPrev={vi.fn()}
        onSelectNext={onSelectNext}
        onApproveAllSafe={onApproveAllSafe}
      />,
    );

    expect(screen.getByText("1 / 3")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Next request" }));
    expect(onSelectNext).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Approve safe (2)" }));
    expect(onApproveAllSafe).toHaveBeenCalledTimes(1);
  });
});
