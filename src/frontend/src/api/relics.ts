import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import type { CatalogItem } from "../domain/relics";
import { invoke } from "./invoke";

/**
 * Catalogue data lives under ["catalog"], so catalogue-updated (TauriEventBridge) refreshes it. The relics hold
 * ownership, so they are under ["items"], which inventory events refresh too.
 */
export const relicKeys = {
  drops: ["items", "relics"] as const,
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

/** The catalogue by uniqueName (changelog rows). */
export function useCatalogByUniqueName(): ReadonlyMap<string, CatalogItem> {
  const { data } = useQuery({ queryKey: relicKeys.catalog, queryFn: () => invoke("get_all_items"), staleTime: Infinity });
  return useMemo(() => new Map((data ?? []).map((item) => [item.unique_name, item])), [data]);
}

/**
 * Market prices by unique name, live and bulk. Missing prices count as 0;
 * the screen keeps working without them.
 */
export function usePlatPrices(): ReadonlyMap<string, number> {
  const query = useQuery({
    queryKey: relicKeys.prices,
    queryFn: async () => new Map(Object.entries(await invoke("get_item_prices"))),
    staleTime: 5 * 60_000,
  });
  return query.data ?? EMPTY_PRICES;
}

const EMPTY_PRICES: ReadonlyMap<string, number> = new Map();
