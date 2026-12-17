import { useEffect, useState } from "react";

export type Update<F> = F | ((previous: F) => F);

const resets: Array<() => void> = [];

/**
 * The filters of one page, for the whole window: they outlive the page, so
 * they are still there when you come back, until HexDesk closes.
 */
export function createFilterStore<F extends object>(defaults: F) {
  let current = defaults;
  const listeners = new Set<(next: F) => void>();
  const get = () => current;
  const set = (next: Update<F>) => {
    current = typeof next === "function" ? next(current) : next;
    for (const listener of listeners) listener(current);
  };
  // State of the component rather than useSyncExternalStore, which cannot take
  // part in a transition: a search field hands its text over in one, so typing
  // does not wait until the list is drawn (src/frontend/src/primitives/forms/SearchInput.tsx).
  const useFilters = (): [F, typeof set] => {
    const [filters, setFilters] = useState(current);
    useEffect(() => {
      // The filters can have changed between the first render and this effect.
      setFilters(current);
      listeners.add(setFilters);
      return () => {
        listeners.delete(setFilters);
      };
    }, []);
    return [filters, set];
  };
  resets.push(() => {
    set(defaults);
  });
  return {
    get,
    set,
    useFilters,
  };
}

/** For tests: every page back to its default filters. */
export const resetFilterStores = () => {
  for (const reset of resets) reset();
};
