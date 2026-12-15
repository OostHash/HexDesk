import { useEffect, useRef } from "react";
import { useBackInput } from "../primitives/behavior";
import { goBack, goForward, useHistoryMoves } from "../state/history";

/**
 * Lets the mouse and the keyboard go back and forward in the main window, and
 * keeps the focus in it. Returns the ref for the element that holds the screen.
 */
export function useWindowHistory() {
  const main = useRef<HTMLElement>(null);
  const moves = useHistoryMoves();
  useBackInput({ onBack: goBack, onForward: goForward });

  // What had the focus may have left with its screen or tab, or is the tab that was left.
  useEffect(() => {
    if (moves === 0) return;
    // A frame later: the tabs of a screen that just opened are drawn in a second pass.
    const frame = requestAnimationFrame(() => {
      if (!main.current) return;
      const focused = document.activeElement;
      const lost = focused === null || focused === document.body;
      const onOtherTab = main.current.contains(focused) && focused?.matches("[role=tab][aria-selected=false]");
      if (!lost && !onOtherTab) return;
      const shown = main.current.querySelector<HTMLElement>("[role=tab][aria-selected=true], [aria-current=page]");
      (shown ?? main.current).focus({ preventScroll: true });
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [moves]);

  return main;
}
