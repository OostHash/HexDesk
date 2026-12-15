import { useEffect, useRef } from "react";

/**
 * Keeps the focus in place when a list makes way for the details of one entry
 * and back, since the button that was used disappears with its view. Only a
 * click moves the focus: coming back from another tab must leave it on the tab
 * bar, unless `focusOnMount` says the details were opened from there. The
 * button that opens an entry needs `data-details` with its key.
 */
export function useDetailsFocus(open: string | null, focusOnMount = false) {
  const listRef = useRef<HTMLDivElement>(null);
  const backRef = useRef<HTMLButtonElement>(null);
  const used = useRef<string | null>(focusOnMount ? open : null);
  useEffect(() => {
    const key = used.current;
    if (key === null) return;
    used.current = null;
    if (open !== null) backRef.current?.focus();
    else listRef.current?.querySelector<HTMLButtonElement>(`[data-details="${CSS.escape(key)}"]`)?.focus();
  }, [open]);
  return {
    listRef,
    backRef,
    /** Call before opening or closing the details of `key`. */
    onUse: (key: string) => {
      used.current = key;
    },
  };
}
