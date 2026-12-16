import { useEffect, useRef } from "react";
import { keepInHistory, useView, type ScreenViews } from "../../state/history";

type Details = Omit<ScreenViews["timers"], "tab">;

/**
 * The entry of a list whose details are open, a step in the history of the
 * window. `ids` are the entries there are now: details of one that is gone,
 * such as an expired fissure, close and are no step any more.
 *
 * The focus stays in place when the list makes way for the details and back,
 * since what had it disappears with its view. Coming from another tab leaves
 * it on the tab bar. The button that opens an entry needs `data-details` with
 * its id.
 */
export function useDetails<K extends keyof Details>(kind: K, ids: ReadonlyArray<NonNullable<Details[K]>>) {
  const listRef = useRef<HTMLDivElement>(null);
  const backRef = useRef<HTMLButtonElement>(null);
  const [chosen, choose] = useView("timers", kind);
  const open = ids.find((id) => id === chosen) ?? null;

  const known = ids.join("\n");
  useEffect(() => {
    keepInHistory("timers", kind, known.split("\n"));
  }, [kind, known]);

  const shown = useRef(open);
  useEffect(() => {
    const before = shown.current;
    shown.current = open;
    if (open === before) return;
    if (open !== null) backRef.current?.focus();
    else if (before !== null) listRef.current?.querySelector<HTMLButtonElement>(`[data-details="${CSS.escape(before)}"]`)?.focus();
  }, [open]);

  return {
    listRef,
    backRef,
    /** The id whose details are open; null for the list. */
    open,
    onOpen: (id: NonNullable<Details[K]>) => {
      choose(id);
    },
    onBack: () => {
      choose(null);
    },
  };
}
