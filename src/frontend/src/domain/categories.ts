/**
 * Collection progress per item category, for the category navigation of the store
 * and vendor tabs. Pure functions.
 */

import type { ItemStatus } from "./completionist.ts";

export type CategoryProgress = { key: string; complete: number; total: number };

/** Categories of the given items with how many of them are complete, in name order. */
export function categoryProgress(items: ReadonlyArray<{ category: string; status: ItemStatus }>): CategoryProgress[] {
  const byCategory = new Map<string, CategoryProgress>();
  for (const item of items) {
    const entry = byCategory.get(item.category) ?? { key: item.category, complete: 0, total: 0 };
    entry.total += 1;
    if (item.status === "complete") entry.complete += 1;
    byCategory.set(item.category, entry);
  }
  return [...byCategory.values()].sort((a, b) => a.key.localeCompare(b.key));
}
