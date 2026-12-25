import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useWindowsPetDrag } from "./useWindowsPetDrag";

const bridge = vi.hoisted(() => ({
  getWindowsPetDragOrigin: vi.fn(),
  moveWindowsPetWindow: vi.fn(),
  setWindowsPetDragging: vi.fn(),
}));
vi.mock("../tauri", () => bridge);

const clicked = vi.fn();
const origin = { windowX: 1000, windowY: 800, cursorX: 1048, cursorY: 848, expanded: false };

function Harness({ enabled = true }: { enabled?: boolean }) {
  const { isDragging, handlers } = useWindowsPetDrag(enabled);
  return (
    <div
      {...handlers}
      onClick={() => clicked()}
      data-testid="handle"
      data-dragging={isDragging ? "true" : "false"}
    >
      Pet
      <button data-no-drag>Action</button>
    </div>
  );
}

class TestPointerEvent extends MouseEvent {
  pointerId: number;
  constructor(type: string, init: PointerEventInit = {}) {
    super(type, init);
    this.pointerId = init.pointerId ?? 1;
  }
}

function pointer(element: HTMLElement, type: string, x: number, y: number) {
  fireEvent(
    element,
    new TestPointerEvent(type, {
      bubbles: true,
      cancelable: true,
      button: 0,
      pointerId: 1,
      screenX: x,
      screenY: y,
    }),
  );
}

describe("Windows pet 2D drag", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.stubGlobal("PointerEvent", TestPointerEvent);
    bridge.getWindowsPetDragOrigin.mockResolvedValue(origin);
    bridge.moveWindowsPetWindow.mockResolvedValue({ x: 0.5, y: 0.5 });
    bridge.setWindowsPetDragging.mockResolvedValue(undefined);
  });
  afterEach(() => vi.unstubAllGlobals());

  it("keeps a click and movement up to six pixels as a click", async () => {
    const { getByTestId } = render(<Harness />);
    const handle = getByTestId("handle");
    pointer(handle, "pointerdown", 100, 100);
    pointer(handle, "pointermove", 106, 100);
    pointer(handle, "pointerup", 106, 100);
    fireEvent.click(handle);
    await act(async () => {});
    expect(clicked).toHaveBeenCalledOnce();
    expect(bridge.moveWindowsPetWindow).not.toHaveBeenCalled();
    expect(bridge.setWindowsPetDragging).toHaveBeenCalledWith(true);
    expect(bridge.setWindowsPetDragging).toHaveBeenLastCalledWith(false);
  });

  it("moves in 2D and persists at release without opening the panel", async () => {
    const { getByTestId } = render(<Harness />);
    const handle = getByTestId("handle");
    pointer(handle, "pointerdown", 100, 100);
    await act(async () => {
      pointer(handle, "pointermove", 110, 108);
    });
    expect(handle.dataset.dragging).toBe("true");
    expect(bridge.moveWindowsPetWindow).toHaveBeenCalledWith(origin, false);
    await act(async () => {
      pointer(handle, "pointerup", 110, 108);
    });
    fireEvent.click(handle);
    expect(handle.dataset.dragging).toBe("false");
    expect(bridge.moveWindowsPetWindow).toHaveBeenLastCalledWith(origin, true);
    expect(bridge.setWindowsPetDragging).toHaveBeenLastCalledWith(false);
    expect(clicked).not.toHaveBeenCalled();
  });

  it("serializes a delayed origin read and move before the final save", async () => {
    let resolveOrigin!: (value: typeof origin) => void;
    bridge.getWindowsPetDragOrigin.mockReturnValue(
      new Promise((resolve) => {
        resolveOrigin = resolve;
      }),
    );
    const { getByTestId } = render(<Harness />);
    const handle = getByTestId("handle");
    pointer(handle, "pointerdown", 100, 100);
    pointer(handle, "pointermove", 120, 120);
    pointer(handle, "pointerup", 120, 120);
    fireEvent.click(handle);
    await act(async () => {
      resolveOrigin(origin);
    });
    expect(bridge.moveWindowsPetWindow).toHaveBeenCalledOnce();
    expect(bridge.moveWindowsPetWindow).toHaveBeenCalledWith(origin, true);
    expect(clicked).not.toHaveBeenCalled();
  });

  it("saves on lost pointer capture and ignores action buttons", async () => {
    const { getByTestId, getByRole } = render(<Harness />);
    const handle = getByTestId("handle");
    pointer(getByRole("button"), "pointerdown", 100, 100);
    expect(bridge.getWindowsPetDragOrigin).not.toHaveBeenCalled();
    pointer(handle, "pointerdown", 100, 100);
    await act(async () => {
      pointer(handle, "pointermove", 120, 130);
    });
    await act(async () => {
      pointer(handle, "lostpointercapture", 120, 130);
    });
    expect(bridge.moveWindowsPetWindow).toHaveBeenLastCalledWith(origin, true);
  });

  it("does not move when disabled or when the backend read fails", async () => {
    const { getByTestId, rerender } = render(<Harness enabled={false} />);
    const handle = getByTestId("handle");
    pointer(handle, "pointerdown", 100, 100);
    pointer(handle, "pointermove", 120, 120);
    expect(bridge.getWindowsPetDragOrigin).not.toHaveBeenCalled();
    rerender(<Harness />);
    bridge.getWindowsPetDragOrigin.mockRejectedValue(new Error("unavailable"));
    await act(async () => {
      pointer(handle, "pointerdown", 100, 100);
      pointer(handle, "pointermove", 120, 120);
      pointer(handle, "pointerup", 120, 120);
    });
    expect(bridge.moveWindowsPetWindow).not.toHaveBeenCalled();
  });
});
