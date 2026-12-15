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

/** The side buttons of a mouse in `MouseEvent.button`. */
const MOUSE_BACK = 3;
const MOUSE_FORWARD = 4;

type Places = {
  /** Goes to the place before this one. Called when nothing is open to go back from. */
  onBack: () => void;
  /** Goes to the place after this one. Not called while something is open. */
  onForward: () => void;
};

/**
 * Listens for the back and forward buttons of the mouse, Alt+Left and
 * Alt+Right in this window. Used once, by the window itself.
 */
export function useBackInput({ onBack, onForward }: Places) {
  const latest = useRef({ onBack, onForward });
  useEffect(() => {
    latest.current = { onBack, onForward };
  });
  useEffect(() => {
    const go = (forward: boolean) => {
      const open = steps.at(-1);
      if (forward) {
        if (!open) latest.current.onForward();
      } else if (open) open.current();
      else latest.current.onBack();
    };
    // The webview would move in its own history, also without a step.
    const onMouse = (event: MouseEvent) => {
      if (event.button !== MOUSE_BACK && event.button !== MOUSE_FORWARD) return;
      event.preventDefault();
      if (event.type === "mouseup") go(event.button === MOUSE_FORWARD);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      if (!event.altKey || event.ctrlKey || event.shiftKey || event.metaKey) return;
      event.preventDefault();
      event.stopPropagation();
      // Holding the keys moves once.
      if (!event.repeat) go(event.key === "ArrowRight");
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
