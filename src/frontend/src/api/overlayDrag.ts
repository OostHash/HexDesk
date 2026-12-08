import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect } from "react";
import { isTauri } from "./env";
import { invoke } from "./invoke";

/** How long the window must stand still after a drag before it counts as dropped. */
const SETTLE_MS = 300;

/** Controls keep their own click; anywhere else in the window drags the overlay. */
const CONTROLS = "button, a, input, select, textarea, summary, [role='slider']";

/**
 * Lets the player drag this overlay window by its frame, while `enabled`.
 * Once it stands still, the backend puts it on the grid of the game window and
 * saves where it went (`overlay_dropped` in src/backend/src/windows/overlays.rs).
 * Dragging is a mouse shortcut: Settings → Overlays keeps the offsets as
 * fields.
 */
export function useOverlayDrag(enabled = true): void {
  useEffect(() => {
    if (!enabled || !isTauri()) return;
    const win = getCurrentWindow();
    // Where the window was picked up, in physical pixels; null when no drag runs.
    let from: { x: number; y: number } | null = null;
    let timer: number | undefined;
    let disposed = false;
    let unlisten: (() => void) | undefined;

    // The window also moves when the backend places it or it resizes to its
    // content; only a move after a pick-up is a drag.
    void win
      .onMoved(() => {
        if (!from) return;
        window.clearTimeout(timer);
        timer = window.setTimeout(() => {
          const start = from;
          from = null;
          if (start) void invoke("overlay_dropped", { fromX: start.x, fromY: start.y }).catch(() => undefined);
        }, SETTLE_MS);
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });

    const onMouseDown = (event: MouseEvent) => {
      if (event.button !== 0) return;
      if (event.target instanceof Element && event.target.closest(CONTROLS)) return;
      event.preventDefault();
      void win
        .outerPosition()
        .then((position) => {
          from = { x: position.x, y: position.y };
          return win.startDragging();
        })
        .catch(() => {
          from = null;
        });
    };
    document.addEventListener("mousedown", onMouseDown);

    return () => {
      disposed = true;
      window.clearTimeout(timer);
      unlisten?.();
      document.removeEventListener("mousedown", onMouseDown);
    };
  }, [enabled]);
}
