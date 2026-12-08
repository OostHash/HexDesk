import { useImageBaseUrl } from "../../api/catalog";
import { useItemUpgrades } from "../../api/inventory";
import { useFoundryBuilding, useFoundryTracking } from "../../api/foundry";
import type { FoundryItem, Recipe } from "../../domain/foundry";
import type { CraftContext, CraftInfo } from "./CraftCard";

/** Inventory and tracking state shown on Foundry cards and rows. */
export function useCraftInfo(onOpen: (item: FoundryItem) => void) {
  const building = useFoundryBuilding();
  const { socketed_shards: shards, forma_counts: forma } = useItemUpgrades();
  const baseUrl = useImageBaseUrl();
  const { tracked, toggleTrack } = useFoundryTracking();

  const infoFor = (item: FoundryItem, recipe: Recipe | null): CraftInfo => {
    const id = item.unique_name;
    return {
      item,
      recipe,
      owned: item.owned > 0,
      ready: recipe?.ready ?? false,
      mastered: item.mastered,
      rank: item.mastery > 0 ? item.mastery : null,
      building: building.has(id),
      subsumed: item.category === "Warframes" && item.subsumed,
      forma: forma[id] ?? 0,
      shards: item.category === "Warframes" ? (shards[id] ?? []) : [],
      tracked: tracked.has(id),
      reason: null,
    };
  };

  const onToggleTrack = (item: FoundryItem) => {
    toggleTrack(item.unique_name);
  };

  const ctx: CraftContext = { baseUrl, onOpen, onToggleTrack };
  return { building, baseUrl, infoFor, toggleTrack: onToggleTrack, ctx };
}
