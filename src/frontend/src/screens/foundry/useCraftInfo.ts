import { useMemo } from "react";
import { useImageBaseUrl } from "../../api/catalog";
import { useCrafting, useFormaCounts, useShards } from "../../api/inventory";
import { useSaveSettings, useSettings } from "../../api/settings";
import { isBuilding, isMastered, isReady, parseShard, type FoundryItem, type RecipeComponent } from "../../domain/foundry";
import type { CraftContext, CraftInfo } from "./CraftCard";

const EMPTY_TRACKED: string[] = [];

/** Inventory state and tracking that every Foundry card, row and the recipe modal need. */
export function useCraftInfo(onOpen: (item: FoundryItem) => void) {
  const crafting = useCrafting();
  const rawShards = useShards();
  const forma = useFormaCounts();
  const baseUrl = useImageBaseUrl();
  const { data: settings } = useSettings();
  const saveSettings = useSaveSettings();

  const trackedList = Array.isArray(settings?.tracked) ? (settings.tracked as string[]) : EMPTY_TRACKED;
  const tracked = useMemo(() => new Set(trackedList), [trackedList]);

  const infoFor = (item: FoundryItem, recipe: RecipeComponent[] | null): CraftInfo => {
    const id = item.unique_name;
    return {
      item,
      recipe,
      owned: item.owned > 0,
      ready: isReady(item, recipe ?? undefined),
      mastered: isMastered(item),
      rank: item.mastery > 0 ? item.mastery : null,
      building: isBuilding(item, recipe ?? undefined, crafting),
      subsumed: item.category === "Warframes" && item.subsumed,
      forma: forma[id] ?? 0,
      shards: item.category === "Warframes" ? (rawShards[id] ?? []).map(parseShard) : [],
      tracked: tracked.has(id),
    };
  };

  const toggleTrack = (item: FoundryItem) => {
    const id = item.unique_name;
    saveSettings.mutate({ tracked: tracked.has(id) ? trackedList.filter((t) => t !== id) : [...trackedList, id] });
  };

  const ctx: CraftContext = { baseUrl, onOpen, onToggleTrack: toggleTrack };
  return { crafting, baseUrl, tracked, infoFor, toggleTrack, ctx };
}
