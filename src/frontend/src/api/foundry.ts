import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import type { Recipe } from "../domain/foundry";
import { invoke } from "./invoke";

/** Under ["items"]: they hold ownership, so catalogue and inventory events (TauriEventBridge) refresh them. */
export const foundryKeys = {
  craftable: ["items", "craftable"] as const,
  recipes: (ids: readonly string[]) => ["items", "recipes", ...ids] as const,
};

export function useCraftableItems() {
  return useQuery({ queryKey: foundryKeys.craftable, queryFn: () => invoke("get_craftable_items"), staleTime: Infinity });
}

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
