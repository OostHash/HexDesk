import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import type { FissureRelics } from "../domain/fissures";
import type { CatalogItem, DropRates, RelicValue } from "../domain/relics";
import { useNameCredits } from "./credits";
import { invoke } from "./invoke";

/**
 * Catalogue data lives under ["catalog"], so catalogue-updated (TauriEventBridge) refreshes it. The relics hold
 * ownership, so they are under ["items"], which inventory events refresh too.
 */
export const relicKeys = {
  drops: ["items", "relics"] as const,
  counts: ["items", "relic-counts"] as const,
  fissures: ["items", "fissure-relics"] as const,
  catalog: ["catalog", "items"] as const,
  /** Under ["prices"], so bulk price events refresh it. */
  values: ["prices", "relic-values"] as const,
  dropRates: ["catalog", "drop-rates"] as const,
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

/** How many relics there are and how many the player owns. */
export function useRelicCounts(): { owned: number; total: number } {
  return useQuery({ queryKey: relicKeys.counts, queryFn: () => invoke("get_relic_counts"), staleTime: Infinity }).data ?? NO_RELIC_COUNTS;
}

/** The player's relics by fissure tier; empty without inventory data. */
export function useFissureRelics(): ReadonlyMap<string, FissureRelics> {
  const { data } = useQuery({ queryKey: relicKeys.fissures, queryFn: () => invoke("get_fissure_relics"), staleTime: Infinity });
  return useMemo(() => new Map((data ?? []).map((relics) => [relics.tier, relics])), [data]);
}

const NO_RELIC_COUNTS = { owned: 0, total: 0 };

/** The catalogue by uniqueName (changelog rows). */
export function useCatalogByUniqueName(): ReadonlyMap<string, CatalogItem> {
  const select = useNameCredits();
  const { data } = useQuery({ queryKey: relicKeys.catalog, queryFn: () => invoke("get_all_items"), select, staleTime: Infinity });
  return useMemo(() => new Map((data ?? []).map((item) => [item.unique_name, item])), [data]);
}

/** What running every relic is worth, by the Intact relic's unique name; refreshed with the bulk prices and the catalogue. */
export function useRelicValues(): ReadonlyMap<string, RelicValue> {
  const query = useQuery({
    queryKey: relicKeys.values,
    queryFn: async () => new Map(Object.entries(await invoke("get_relic_values"))),
    staleTime: 5 * 60_000,
  });
  return query.data ?? NO_VALUES;
}

const NO_VALUES: ReadonlyMap<string, RelicValue> = new Map();

/** The chance of each reward rarity per refinement; null until it loads. */
export function useDropRates(): DropRates | null {
  return useQuery({ queryKey: relicKeys.dropRates, queryFn: () => invoke("get_drop_rates"), staleTime: Infinity }).data ?? null;
}
