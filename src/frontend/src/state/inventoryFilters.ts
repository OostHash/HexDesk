import { DEFAULT_INVENTORY_FILTERS, type InventoryFilters, type SortMode } from "../domain/inventory";
import { createFilterStore } from "./filterStore";
import { createRecentSort } from "./recentSort";

/** The filters of Inventory → Items. The changelog sets them when it opens Inventory on recent changes. */
const store = createFilterStore<InventoryFilters>(DEFAULT_INVENTORY_FILTERS);
const recentSort = createRecentSort<SortMode>();

export const getInventoryFilters = store.get;
export const setInventoryFilters = store.set;
export const useInventoryFilters = store.useFilters;

/** The change that switches "Changed recently", with the sort that goes with it. */
export const recentPatch = (filters: InventoryFilters, on: boolean): Pick<InventoryFilters, "filterRecent" | "sortMode"> => ({
  filterRecent: on,
  sortMode: on ? recentSort.on(filters.sortMode) : recentSort.off(filters.sortMode),
});

/** Only "Changed recently", optionally in one category, in the order of the changelog. */
export const showRecent = (category?: string) => {
  setInventoryFilters((previous) => ({ ...DEFAULT_INVENTORY_FILTERS, category: category ?? "all", ...recentPatch(previous, true) }));
};
