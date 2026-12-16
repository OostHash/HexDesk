import type { CardMeta, CardRow } from "./items.ts";
import { modDisplayName } from "./items.ts";
import { byLatestChange, type ModInfo, type RecentChange } from "./inventory.ts";
import type { ModFilters } from "./market.ts";
import { matchesConcept, selectionFromBooleans } from "./filterVocabulary.ts";
import { matchMod } from "./modSearch.ts";
import type { CatalogItem } from "./relics.ts";
import type { OwnedRivens, VeiledRivens } from "./rivens.ts";

/**
 * The Rivens entry of Mods & Arcanes. Every riven you own is unique, so it is
 * not a catalogue item: these cards come from `get_rivens`. Veiled rivens only
 * carry their type, so they stay catalogue placeholders with how many you
 * have.
 */

/** One owned riven, unlocked (weapon and stats known) or with its challenge revealed. */
export type RivenCard = {
  /** The game's item id; opens the riven in the Rivens screen. */
  id: string;
  /** Catalogue uniqueName of the riven type, for its image and rarity. */
  itemType: string;
  name: string;
  subline: string;
  state: "unlocked" | "revealed";
  rank: number;
  maxRank: number;
  /** Below its max rank, from the backend. */
  incomplete: boolean;
  rerolls: number;
  /** Lower case, as the polarity filter writes it; null when unknown. */
  polarity: string | null;
};

export type RivenEntry = { kind: "riven"; riven: RivenCard } | ({ kind: "veiled"; item: RivenCatalogItem } & VeiledRivens);

/** A catalogue item with how Mods & Arcanes files it, as get_item_summaries gives it. */
export type RivenCatalogItem = CatalogItem & { mod_info?: ModInfo };

const isVeiledPlaceholder = (i: RivenCatalogItem) => i.mod_info?.veiled_riven === true;
const NOT_OWNED: VeiledRivens = { count: 0, rank: 0, incomplete: false };

/** Cards for the rivens you own, except veiled ones. */
export function ownRivenCards(owned: OwnedRivens): RivenCard[] {
  return owned.rivens.flatMap((r): RivenCard[] =>
    r.stage === "unrevealed"
      ? []
      : [
          {
            id: r.item_id,
            itemType: r.item_type,
            name: r.name,
            subline: [`${r.category} riven`, r.polarity].filter((p): p is string => !!p).join(" · "),
            state: r.stage,
            rank: r.rank,
            maxRank: r.max_rank,
            incomplete: r.incomplete,
            rerolls: r.rerolls,
            polarity: r.polarity ? r.wfm_polarity : null,
          },
        ],
  );
}

/** The small table of a riven card. */
export function rivenRows(r: RivenCard): CardRow[] {
  if (r.state === "revealed") return [{ label: "State", value: "Challenge to complete" }];
  return [
    { label: "Rank", value: `${String(r.rank)}/${String(r.maxRank)}` },
    { label: "Rerolls", value: String(r.rerolls) },
  ];
}

const nameOf = (e: RivenEntry) => (e.kind === "riven" ? e.riven.name : modDisplayName(e.item));
const typeOf = (e: RivenEntry) => (e.kind === "riven" ? e.riven.itemType : e.item.unique_name);
const countOf = (e: RivenEntry) => (e.kind === "riven" ? 1 : e.count);

/**
 * Your rivens and the veiled placeholders, with the Mods & Arcanes filters
 * applied where they mean something for a riven. `price` gives a placeholder's
 * platinum; your own rivens have no market price. `recent` is by riven type:
 * the change log counts rivens per type, so every riven of a changed type is
 * recent.
 */
export function visibleRivens(
  catalog: readonly RivenCatalogItem[],
  rivens: readonly RivenCard[],
  veiled: ReadonlyMap<string, VeiledRivens>,
  f: ModFilters,
  ctx: { meta: Readonly<Record<string, CardMeta>>; price: (item: CatalogItem) => number; recent?: ReadonlyMap<string, RecentChange> },
): RivenEntry[] {
  const entries: RivenEntry[] = [
    ...rivens.map((riven): RivenEntry => ({ kind: "riven", riven })),
    ...catalog.filter(isVeiledPlaceholder).map((item): RivenEntry => ({ kind: "veiled", item, ...(veiled.get(item.unique_name) ?? NOT_OWNED) })),
  ];
  const keep = (e: RivenEntry): boolean => {
    const meta = ctx.meta[typeOf(e)];
    const text = e.kind === "riven" ? `${e.riven.name} ${e.riven.subline}` : modDisplayName(e.item);
    if (f.search.trim() && !matchMod(f.search, text, e.kind === "riven" ? undefined : meta).matched) return false;
    if (f.rarity.length > 0 && !f.rarity.includes(meta?.rarity ?? "")) return false;
    // Rivens are neither augments nor exilus mods.
    if (f.traits.length > 0) return false;
    const facts = e.kind === "riven" ? { ...e.riven, count: 1 } : { ...e, polarity: null };
    if (!matchesConcept(selectionFromBooleans(f.owned, f.notOwned), facts.count > 0)) return false;
    if (f.polarity.length > 0 && !f.polarity.includes(facts.polarity ?? "")) return false;
    // A placeholder you do not own has no rank to match.
    if (f.ranks.length > 0 && (facts.count === 0 || !f.ranks.some((k) => (k === "unranked" ? facts.rank === 0 : k === facts.rank)))) return false;
    // A placeholder you do not own has nothing to be complete or incomplete about.
    if (!matchesConcept(selectionFromBooleans(f.complete, f.incomplete), facts.count === 0 ? null : !facts.incomplete)) return false;
    if (!matchesConcept(selectionFromBooleans(f.tradeable, f.notTradeable), true)) return false;
    if (f.recent && !ctx.recent?.has(typeOf(e))) return false;
    return true;
  };
  const price = (e: RivenEntry) => (e.kind === "veiled" ? ctx.price(e.item) : 0);
  const byName = (a: RivenEntry, b: RivenEntry) => nameOf(a).localeCompare(nameOf(b), "en");
  return entries.filter(keep).sort((a, b) => {
    if (f.sort === "qty") return countOf(b) - countOf(a) || byName(a, b);
    if (f.sort === "plat") return price(b) - price(a) || byName(a, b);
    if (f.sort === "recent") return byLatestChange(ctx.recent, typeOf(a), typeOf(b)) || byName(a, b);
    if (f.sort === "za") return byName(b, a);
    return byName(a, b);
  });
}
