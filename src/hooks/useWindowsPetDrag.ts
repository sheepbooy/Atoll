import { useEffect, useRef, useState, type MouseEvent, type PointerEvent } from "react";
import {
  getWindowsPetDragOrigin,
  moveWindowsPetWindow,
  setWindowsPetDragging,
} from "../tauri";

const DRAG_THRESHOLD = 6;

/** Coalesced 2D native drag hook for Windows desktop pet and expanded header.
 * Samples physical cursor coordinates on the Rust side so mixed-DPI displays
 * stay exact, and locks click-through off during the gesture. */
export function useWindowsPetDrag(
  enabled: boolean,
  onDraggingChange?: (active: boolean) => void,
) {
  const [dragging, setDragging] = useState(false);
  const onDraggingChangeRef = useRef(onDraggingChange);
  onDraggingChangeRef.current = onDraggingChange;
  const gestureRef = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    dragged: boolean;
    finished: boolean;
    pending: boolean;
    origin: ReturnType<typeof getWindowsPetDragOrigin>;
    worker: Promise<void> | null;
  } | null>(null);
  const suppressClickRef = useRef(false);

  useEffect(() => () => {
    const gesture = gestureRef.current;
    if (gesture?.dragged) {
      gesture.finished = true;
      gesture.pending = true;
      pump(gesture);
    }
    if (gesture) {
      void setWindowsPetDragging(false).catch(() => undefined);
      onDraggingChangeRef.current?.(false);
    }
  }, []);

  function pump(gesture: NonNullable<typeof gestureRef.current>) {
    if (gesture.worker) return;
    gesture.worker = (async () => {
      const origin = await gesture.origin;
      while (gesture.pending) {
        gesture.pending = false;
        const finished = gesture.finished;
        await moveWindowsPetWindow(origin, finished);
        if (finished) break;
      }
    })().catch(() => {
      gesture.pending = false;
      gesture.finished = true;
    }).finally(() => {
      gesture.worker = null;
      if (gesture.pending) pump(gesture);
    });
  }

  function finish(event: PointerEvent<HTMLElement>) {
    const gesture = gestureRef.current;
    if (!gesture || gesture.pointerId !== event.pointerId) return;
    gesture.finished = true;
    if (gesture.dragged) {
      gesture.pending = true;
      suppressClickRef.current = true;
      pump(gesture);
    }
    gestureRef.current = null;
    setDragging(false);
    void setWindowsPetDragging(false).catch(() => undefined);
    onDraggingChangeRef.current?.(false);
    if (event.currentTarget.hasPointerCapture?.(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  }

  return {
    isDragging: dragging,
    handlers: {
      onPointerDown(event: PointerEvent<HTMLElement>) {
        if (!enabled || event.button !== 0 || gestureRef.current) return;
        suppressClickRef.current = false;
        if (
          (event.target as HTMLElement).closest(
            "[data-no-drag], button, input, textarea, [contenteditable='true']",
          )
        ) {
          return;
        }
        // Prevent focus-triggered expansion before distinguishing click vs drag.
        event.preventDefault();
        event.currentTarget.setPointerCapture?.(event.pointerId);
        void setWindowsPetDragging(true).catch(() => undefined);
        const origin = getWindowsPetDragOrigin();
        // Swallow rejected reads immediately even when the gesture ends as a click.
        void origin.catch(() => undefined);
        onDraggingChangeRef.current?.(true);
        gestureRef.current = {
          pointerId: event.pointerId,
          startX: event.screenX,
          startY: event.screenY,
          dragged: false,
          finished: false,
          pending: false,
          origin,
          worker: null,
        };
      },
      onPointerMove(event: PointerEvent<HTMLElement>) {
        const gesture = gestureRef.current;
        if (!gesture || gesture.pointerId !== event.pointerId || gesture.finished) return;
        if (
          Math.hypot(event.screenX - gesture.startX, event.screenY - gesture.startY) >
          DRAG_THRESHOLD
        ) {
          if (!gesture.dragged) {
            gesture.dragged = true;
            setDragging(true);
          }
        }
        if (!gesture.dragged) return;
        gesture.pending = true;
        pump(gesture);
      },
      onPointerUp: finish,
      onPointerCancel: finish,
      onLostPointerCapture: finish,
      onClickCapture(event: MouseEvent<HTMLElement>) {
        if (!suppressClickRef.current) return;
        suppressClickRef.current = false;
        event.preventDefault();
        event.stopPropagation();
      },
    },
  };
}
