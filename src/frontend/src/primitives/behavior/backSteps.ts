import { useEffect, useRef } from "react";

/** What can be gone back from, the one opened last at the end. */
const steps: Array<{ readonly current: () => void }> = [];

/**
 * Makes something that is open a step to go back from: while `open`, the mouse
 * back button and Alt+Left call `goBack` when nothing was opened after it.
 */
export function useBackStep(open: boolean, goBack: () => void) {
  const latest = useRef(goBack);
  useEffect(() => {
    latest.current = goBack;
  });
  // Added once per opening, so a render in between does not change the order.
  useEffect(() => {
    if (!open) return;
    const step = latest;
    steps.push(step);
    return () => {
      steps.splice(steps.lastIndexOf(step), 1);
    };
  }, [open]);
}

/** The back button of a mouse in `MouseEvent.button`. */
const MOUSE_BACK = 3;

/** Listens for the mouse back button and Alt+Left in this window. Used once, by the window itself. */
export function useBackInput() {
  useEffect(() => {
    const goBack = () => {
      steps.at(-1)?.current();
    };
    // The webview would go back in its own history, also without a step.
    const onMouse = (event: MouseEvent) => {
      if (event.button !== MOUSE_BACK) return;
      event.preventDefault();
      if (event.type === "mouseup") goBack();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "ArrowLeft" || !event.altKey || event.ctrlKey || event.shiftKey || event.metaKey) return;
      event.preventDefault();
      event.stopPropagation();
      // Holding the keys goes back once.
      if (!event.repeat) goBack();
    };
    window.addEventListener("mousedown", onMouse);
    window.addEventListener("mouseup", onMouse);
    // Captured, so a control that uses the arrow keys, such as a tab bar, does not act on it too.
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("mousedown", onMouse);
      window.removeEventListener("mouseup", onMouse);
      window.removeEventListener("keydown", onKey, true);
    };
  }, []);
}
