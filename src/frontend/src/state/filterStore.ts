import { useSyncExternalStore } from "react";

type Update<F> = F | ((previous: F) => F);

const resets: Array<() => void> = [];

/**
 * The filters of one page, for the whole window: they outlive the page, so
 * they are still there when you come back, until HexDesk closes.
 */
export function createFilterStore<F extends object>(defaults: F) {
  let current = defaults;
  const listeners = new Set<() => void>();
  const get = () => current;
  const set = (next: Update<F>) => {
    current = typeof next === "function" ? next(current) : next;
    for (const listener of listeners) listener();
  };
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };
  resets.push(() => {
    set(defaults);
  });
  return {
    get,
    set,
    useFilters: (): [F, typeof set] => [useSyncExternalStore(subscribe, get), set],
  };
}

/** For tests: every page back to its default filters. */
export const resetFilterStores = () => {
  for (const reset of resets) reset();
};
