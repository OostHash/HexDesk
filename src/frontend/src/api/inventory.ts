import { useQuery, type QueryClient } from "@tanstack/react-query";
import type { ItemUpgrades } from "../domain/foundry";
import type { ChangeEntry, RecentChange } from "../domain/inventory";
import type { InventoryUpdatePayload } from "./events";
import { invoke } from "./invoke";

export const quantitiesKeys = { all: ["inventory", "quantities"] as const };
export const upgradesKeys = { all: ["inventory", "upgrades"] as const };
/**
 * Mastery is pushed by the backend (inventory-update), never pulled: there is
 * no command for it. It lives outside the ["inventory"] prefix so an
 * invalidation of inventory queries can never wipe it.
 */
/** Pushed-only data (no command): kept outside ["inventory"] like mastery. */
export const liveKeys = {
  mods: ["live", "mods"] as const,
  crafting: ["live", "crafting"] as const,
};
export const changeKeys = { all: ["inventory", "changes"] as const };
export const recentKeys = { all: ["items", "recent-changes"] as const };
export const bulkPriceKeys = { all: ["prices", "bulk"] as const };

/**
 * Items that changed within the "Changed recently" window. Under ["items"],
 * so inventory and catalogue events refresh it; the window moves with time,
 * so it is asked for again every minute.
 */
export function useRecentChanges(): ReadonlyMap<string, RecentChange> {
  const { data } = useQuery({
    queryKey: recentKeys.all,
    queryFn: async () => new Map(Object.entries(await invoke("get_recent_changes"))),
    refetchInterval: 60_000,
  });
  return data ?? NO_RECENT;
}

const NO_RECENT: ReadonlyMap<string, RecentChange> = new Map();

/** Up to 200 recent quantity changes (newest first). */
export function useChangeLog() {
  return useQuery({ queryKey: changeKeys.all, queryFn: () => invoke("get_change_log", { limit: 200 }) });
}

const pushedOnly = <T>(key: readonly unknown[], empty: T) =>
  ({ queryKey: key, queryFn: () => empty, staleTime: Infinity, gcTime: Infinity }) as const;

/** Archon Shards and Forma per item: the backend's snapshot, replaced by every inventory-update. */
export function useItemUpgrades(): ItemUpgrades {
  return useQuery({ queryKey: upgradesKeys.all, queryFn: () => invoke("get_item_upgrades") }).data ?? NO_UPGRADES;
}

export function useCrafting() {
  return useQuery(pushedOnly<InventoryUpdateCrafting>(liveKeys.crafting, [])).data ?? EMPTY_CRAFTING;
}

/** Market prices by unique name, live and bulk; `null` while loading or when unavailable. */
export function useBulkPrices(): { prices: ReadonlyMap<string, number> | null; status: "loading" | "ready" | "unavailable" } {
  const query = useQuery({
    queryKey: bulkPriceKeys.all,
    queryFn: async () => new Map(Object.entries(await invoke("get_item_prices"))),
    staleTime: 10 * 60_000,
  });
  if (query.isPending) return { prices: null, status: "loading" };
  if (query.isError || query.data.size === 0) return { prices: null, status: "unavailable" };
  return { prices: query.data, status: "ready" };
}

export function useItemListStatus() {
  return useQuery({ queryKey: ["catalog", "status"] as const, queryFn: () => invoke("get_item_list_status") }).data;
}

type InventoryUpdateCrafting = InventoryUpdatePayload["crafting"];
const EMPTY_CRAFTING: InventoryUpdateCrafting = [];
const NO_UPGRADES: ItemUpgrades = { socketed_shards: {}, forma_counts: {} };

/** Owned quantity per uniqueName. */
export function useQuantities() {
  return useQuery({
    queryKey: quantitiesKeys.all,
    queryFn: () => invoke("get_current_quantities"),
  });
}

/**
 * Writes an inventory-update event into the cache: quantities are replaced
 * and the live crafting, shards and Forma are updated. Mastery
 * and subsumed warframes reach the screens through the backend's views.
 */
export function applyInventoryUpdate(queryClient: QueryClient, payload: InventoryUpdatePayload) {
  queryClient.setQueryData(quantitiesKeys.all, payload.quantities);
  queryClient.setQueryData(liveKeys.crafting, payload.crafting);
  queryClient.setQueryData<ItemUpgrades>(upgradesKeys.all, { socketed_shards: payload.socketed_shards, forma_counts: payload.forma_counts });
  if (payload.changes.length > 0) {
    queryClient.setQueryData<ChangeEntry[]>(changeKeys.all, (previous) => [...payload.changes, ...(previous ?? [])].slice(0, 200));
  }
}

/** Downloads the bulk prices again and refreshes every price query. */
export async function refreshBulkPrices(queryClient: QueryClient): Promise<void> {
  await invoke("refresh_bulk_prices");
  await queryClient.invalidateQueries({ queryKey: ["prices"] });
}

/**
 * Clears the scanned inventory in the backend, then empties what the app
 * holds of it: crafting is reset here because no command would refill it;
 * the rest, shards and Forma included, is fetched again.
 */
export async function clearInventoryCache(queryClient: QueryClient): Promise<void> {
  await invoke("clear_cache");
  queryClient.setQueryData(liveKeys.crafting, []);
  await queryClient.invalidateQueries({ queryKey: ["inventory"] });
  await queryClient.invalidateQueries({ queryKey: ["items"] });
}
