import { useQuery } from "@tanstack/react-query";
import type { CardMeta } from "../domain/items";
import { invoke } from "./invoke";

/**
 * Card meta is under ["catalog"], so catalogue-updated (TauriEventBridge)
 * refreshes it. Views also hold ownership, so catalogue and inventory
 * events refresh ["items"].
 */
export const itemKeys = {
  cardMeta: ["catalog", "card-meta"] as const,
  view: (uniqueName: string) => ["items", "view", uniqueName] as const,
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

const EMPTY: Readonly<Record<string, CardMeta>> = {};
