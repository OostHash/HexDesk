import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { buildCatalogIndex, buildPriceIndex, type CatalogIndex, type CatalogItem } from "../domain/relics";
import { invoke } from "./invoke";

/** Catalogue data lives under ["catalog"], so catalogue-updated (TauriEventBridge) refreshes it. */
export const relicKeys = {
  drops: ["catalog", "relics"] as const,
  catalog: ["catalog", "items"] as const,
  prices: ["prices", "wfm"] as const,
};

/** Every relic with its rewards, from the catalogue. `refresh()` asks for them again. */
export function useDropData() {
  const query = useQuery({ queryKey: relicKeys.drops, queryFn: () => invoke("get_relics"), staleTime: Infinity });
  return {
    ...query,
    refresh: async () => {
      await query.refetch({ throwOnError: true });
    },
  };
}

/** The full item catalogue, indexed by name and relic refinement. */
export function useCatalogIndex(): { index: CatalogIndex; isPending: boolean } {
  const query = useQuery({
    queryKey: relicKeys.catalog,
    queryFn: () => invoke("get_all_items"),
    staleTime: Infinity,
  });
  const index = useMemo(() => buildCatalogIndex(query.data ?? []), [query.data]);
  return { index, isPending: query.isPending };
}

/** The catalogue by uniqueName (changelog rows). */
export function useCatalogByUniqueName(): ReadonlyMap<string, CatalogItem> {
  const { data } = useQuery({ queryKey: relicKeys.catalog, queryFn: () => invoke("get_all_items"), staleTime: Infinity });
  return useMemo(() => new Map((data ?? []).map((item) => [item.unique_name, item])), [data]);
}

/**
 * Platinum prices by item name (warframe.market cache). Missing prices count
 * as 0; the screen keeps working without them.
 */
export function usePlatPrices(): ReadonlyMap<string, number> {
  const query = useQuery({
    queryKey: relicKeys.prices,
    queryFn: async () => {
      const items = await invoke("fetch_wfm_items");
      const prices = await invoke("wfm_get_cached_prices");
      return buildPriceIndex(items, prices);
    },
    staleTime: 5 * 60_000,
  });
  return query.data ?? EMPTY_PRICES;
}

const EMPTY_PRICES: ReadonlyMap<string, number> = new Map();
