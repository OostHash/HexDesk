import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import type { InventoryCounts, ItemSummary, ModGroupCounts } from "../domain/inventory";
import type { CardMeta } from "../domain/items";
import { useNameCredits } from "./credits";
import { invoke } from "./invoke";

/**
 * Card meta is under ["catalog"], so catalogue-updated (TauriEventBridge)
 * refreshes it. Views also hold ownership, so catalogue and inventory
 * events refresh ["items"].
 */
export const itemKeys = {
  cardMeta: ["catalog", "card-meta"] as const,
  view: (uniqueName: string) => ["items", "view", uniqueName] as const,
  summaries: ["items", "summaries"] as const,
  listed: ["items", "listed"] as const,
  counts: ["items", "counts"] as const,
  modCounts: ["items", "mod-counts"] as const,
  relicSources: (uniqueNames: readonly string[]) => ["items", "relic-sources", ...uniqueNames] as const,
};

/** Card facts of every mod and arcane, by uniqueName; empty while loading. */
export function useCardMeta(): Readonly<Record<string, CardMeta>> {
  return useQuery({ queryKey: itemKeys.cardMeta, queryFn: () => invoke("get_card_meta"), staleTime: Infinity }).data ?? EMPTY;
}

/** One item as the item window shows it; disabled for null. */
export function useItemView(uniqueName: string | null) {
  return useQuery({
    queryKey: itemKeys.view(uniqueName ?? ""),
    queryFn: () => invoke("get_item_view", { uniqueName: uniqueName ?? "" }),
    enabled: uniqueName !== null,
    staleTime: Infinity,
  });
}

/** Every item with what the player owns of it and its market slug. */
export function useItemSummaries() {
  const select = useNameCredits();
  return useQuery({ queryKey: itemKeys.summaries, queryFn: () => invoke("get_item_summaries"), select, staleTime: Infinity });
}

/** The Items tab's list: the summaries with only the first of an unowned display name. */
export function useListedItems() {
  const select = useNameCredits();
  return useQuery({ queryKey: itemKeys.listed, queryFn: () => invoke("get_listed_items"), select, staleTime: Infinity });
}

/** Owned and total items per category, and the ranks owned mods have, for the Items and Mods tabs. */
export function useInventoryCounts(): InventoryCounts {
  return useQuery({ queryKey: itemKeys.counts, queryFn: () => invoke("get_inventory_counts"), staleTime: Infinity }).data ?? EMPTY_COUNTS;
}

/** Owned and total items per Mods & Arcanes navigator entry, except Rivens (useOwnedRivens). */
export function useModGroupCounts(): ModGroupCounts {
  return useQuery({ queryKey: itemKeys.modCounts, queryFn: () => invoke("get_mod_group_counts"), staleTime: Infinity }).data ?? EMPTY_MOD_COUNTS;
}

/** The relics that drop each item, with the refinements owned; ids are sorted so the same set shares one entry. */
export function useRelicSources(uniqueNames: readonly string[]) {
  const sorted = useMemo(() => [...uniqueNames].sort(), [uniqueNames]);
  return useQuery({
    queryKey: itemKeys.relicSources(sorted),
    queryFn: () => invoke("get_relic_sources", { uniqueNames: sorted }),
    enabled: sorted.length > 0,
    staleTime: Infinity,
  });
}

/** The summaries of the query, or an empty list while it loads. */
export const summariesOf = (data: readonly ItemSummary[] | undefined): readonly ItemSummary[] => data ?? NO_SUMMARIES;

const NO_SUMMARIES: readonly ItemSummary[] = [];

const EMPTY_COUNTS: InventoryCounts = { owned: { all: 0 }, total: { all: 0 }, ranks: [] };

const EMPTY_MOD_COUNTS: ModGroupCounts = { owned: {}, total: {} };

const EMPTY: Readonly<Record<string, CardMeta>> = {};
