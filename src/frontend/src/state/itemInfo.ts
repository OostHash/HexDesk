import type { ReactNode } from "react";
import type { ComponentView, ItemDetails, UseView } from "../domain/items";
import type { RelicSource } from "../domain/relics";
import { closeItemWindow, showItem, type ItemWindowTab } from "./itemWindow";

/** A catalogue item to show in the item window (state/itemWindow.ts). */
export type ItemInfoTarget = {
  uniqueName: string;
  name: string;
  category: string;
  /** Set for a prime set: its name ("Ash Prime"), whose parts the window lists. */
  set?: string;
};

/** Opens the item window on a catalogue item or closes it with null. A relic opens on its rewards. */
export function openItemInfo(target: ItemInfoTarget | null, tab: ItemWindowTab | null = null) {
  showItem(target ? { item: target, market: null, tab: tab ?? (target.category === "Relics" ? "rewards" : null) } : null);
}

export const closeItemInfo = closeItemWindow;

/** What every section gets to work with. */
export type SectionContext = {
  target: ItemInfoTarget;
  /** Null for items of categories without details, such as glyphs. */
  details: ItemDetails | null;
  rank: number;
  setRank: (rank: number) => void;
  /** Copies per rank from the scanner; undefined when none are owned. */
  copies: Readonly<Record<string, number>> | undefined;
  /** Relics that drop the item; empty for items that do not drop from relics. */
  relics: readonly RelicSource[];
  /** What crafting the item takes, with how many of each are owned. */
  components: readonly ComponentView[];
  /** What the item is used to craft; empty for a set. */
  usedIn: readonly UseView[];
};

/**
 * One block of the item window. The window shows every section whose
 * `appliesTo` holds on its `tab`, in the order given, so adding information
 * for a kind of item is a new entry, not a change to the window.
 */
export type InfoSection = {
  id: string;
  title: string;
  /** Market sections sit above the order book; the other tabs hold only sections. */
  tab: Exclude<ItemWindowTab, "crafting">;
  /** Takes the full width where the window shows sections side by side (tables, long text). */
  wide?: boolean;
  appliesTo: (ctx: SectionContext) => boolean;
  render: (ctx: SectionContext) => ReactNode;
};
