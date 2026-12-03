import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import type { Progress, Recipe } from "../domain/foundry";
import { invoke } from "./invoke";

/** Under ["items"]: they hold ownership, so catalogue and inventory events (TauriEventBridge) refresh them. */
export const foundryKeys = {
  craftable: ["items", "craftable"] as const,
  recipes: (ids: readonly string[]) => ["items", "recipes", ...ids] as const,
  progress: ["items", "foundry-progress"] as const,
  building: (jobs: readonly string[]) => ["items", "building", ...jobs] as const,
};

export function useCraftableItems() {
  return useQuery({ queryKey: foundryKeys.craftable, queryFn: () => invoke("get_craftable_items"), staleTime: Infinity });
}

/** Collected and total craftable items per category, and "All"; empty while loading. */
export function useFoundryProgress(): Readonly<Record<string, Progress>> {
  return useQuery({ queryKey: foundryKeys.progress, queryFn: () => invoke("get_foundry_progress"), staleTime: Infinity }).data ?? NO_PROGRESS;
}

/** The items the Foundry `jobs` (their unique names) are building; empty while loading. */
export function useBuildingItems(jobs: readonly string[]): ReadonlySet<string> {
  const sorted = useMemo(() => [...jobs].sort(), [jobs]);
  const query = useQuery({
    queryKey: foundryKeys.building(sorted),
    queryFn: async () => new Set(await invoke("get_building_items", { jobs: sorted })),
    enabled: sorted.length > 0,
    staleTime: Infinity,
  });
  return sorted.length === 0 ? NOT_BUILDING : (query.data ?? NOT_BUILDING);
}

const NO_PROGRESS: Readonly<Record<string, Progress>> = {};
const NOT_BUILDING: ReadonlySet<string> = new Set();

const EMPTY_RECIPES: ReadonlyMap<string, Recipe> = new Map();
const NO_RECIPE: Recipe = { components: [], ready: false, shopping: [], tracked: [], tracked_status: "none" };

/**
 * Recipes for the given items in one bulk call (the current page, the open
 * modal, or the Ready-filter candidates). `null` while loading; ids are
 * sorted so the same set shares one cache entry.
 */
export function useRecipes(ids: readonly string[], enabled = true): ReadonlyMap<string, Recipe> | null {
  const sorted = useMemo(() => [...ids].sort(), [ids]);
  const query = useQuery({
    queryKey: foundryKeys.recipes(sorted),
    queryFn: async () => {
      const result = await invoke("get_recipes_bulk", { uniqueNames: sorted });
      return new Map(sorted.map((id) => [id, result[id] ?? NO_RECIPE]));
    },
    enabled: enabled && sorted.length > 0,
    staleTime: Infinity,
  });
  if (sorted.length === 0) return EMPTY_RECIPES;
  return query.data ?? null;
}
