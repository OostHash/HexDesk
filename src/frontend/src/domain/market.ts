import { decodeFields, isBool, isString, listOf, oneOf, type PresetCodec } from "./filterPresets.ts";
import { matchesConcept, selectionFromBooleans } from "./filterVocabulary.ts";
import { byLatestChange, type ItemSummary, type ModRankFilter, type RecentChange } from "./inventory.ts";
import { matchMod } from "./modSearch.ts";
import { modDisplayName, type CardMeta } from "./items.ts";
import type { CatalogItem } from "./relics.ts";
import { matchSearch } from "./search.ts";

/**
 * Market logic (part 1: Prime Sets, Mods & Arcanes, item window).
 */

// ── warframe.market names ───────────────────────────────────────────────────

export type WfmItem = { id: string; item_name: string; url_name: string };

export const normalizeForWfm = (name: string) =>
  name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_|_$/g, "");

/** One warframe.market item, from get_market_items. */
export type MarketItem = { id: string; slug: string; name: string };
/** What warframe.market lists a catalogue item as: the item, and the set it builds. */
export type MarketEntry = { item: MarketItem | null; set: MarketItem | null };
/** Market entries by catalogue unique name. */
export type MarketMap = ReadonlyMap<string, MarketEntry>;

/**
 * The catalogue item that warframe.market lists as `slug`. A built item shares
 * the entry of its blueprint (Alternox Prime and Alternox Prime Blueprint), so
 * the item with the name of the entry wins, then one that builds no set.
 */
export function itemOfSlug(entries: MarketMap, catalog: readonly CatalogItem[], slug: string): CatalogItem | undefined {
  const matches = catalog.filter((i) => entries.get(i.unique_name)?.item?.slug === slug);
  return (
    matches.find((i) => i.name === entries.get(i.unique_name)?.item?.name) ??
    matches.find((i) => entries.get(i.unique_name)?.set === null) ??
    matches[0]
  );
}

export type LivePrice = { sell_median: number | null; tradeable?: boolean };
export type PriceMap = ReadonlyMap<string, LivePrice>;
export const priceOf = (prices: PriceMap, slug: string | null): number | null => (slug === null ? null : (prices.get(slug)?.sell_median ?? null));

// ── Prime sets ──────────────────────────────────────────────────────────────

export const partLabel = (itemName: string, set: string) => (itemName.startsWith(set) ? itemName.slice(set.length).trim() || itemName : itemName);

/** A prime part with what the player owns of it and the relics that drop it. */
export type SetPartItem = ItemSummary & {
  /** Every relic that drops the part. */
  relics: string[];
  /** The relics that drop the part that the player owns, in any refinement. */
  owned_relics: string[];
  /** Copies one set needs, through the whole recipe. */
  required: number;
  /** Owned copies that go into one set. */
  in_set: number;
  /** Owned copies above what one set needs. */
  spare: number;
};

/** One prime item and its relic parts with what the player owns, from get_prime_sets. */
export type PrimeSet = {
  name: string;
  parent: ItemSummary;
  parts: SetPartItem[];
  /** Null when warframe.market does not list the set. */
  set_market_slug: string | null;
  /** Parts with at least one copy owned. */
  owned_parts: number;
  /** Every part has at least one copy owned. */
  complete: boolean;
  /** Some part has more copies than one set needs. */
  has_spares: boolean;
  /** Ducats of every owned copy of the parts. */
  ducats: number;
  /** Ducats of the copies above what one set needs. */
  spare_ducats: number;
  /** Navigator entry: an id from SET_GROUPS, from the built item's category. */
  group: string;
};

/** Sets per Prime Sets navigator entry, and the ducats in owned parts (get_set_counts). */
export type SetCounts = {
  /** Sets with at least one part owned; a group without such sets is absent. */
  with_parts: Readonly<Record<string, number>>;
  total: Readonly<Record<string, number>>;
  /** Ducats of every owned part. */
  ducats: number;
  /** Ducats of copies above what one set needs. */
  spare_ducats: number;
};

/** Navigator groups of Prime Sets, by the category of the built item. */
export const SET_GROUPS: ReadonlyArray<{ id: string; label: string }> = [
  { id: "all", label: "All" },
  { id: "Warframes", label: "Warframes" },
  { id: "Primary", label: "Primary" },
  { id: "Secondary", label: "Secondary" },
  { id: "Melee", label: "Melee" },
  { id: "Companions", label: "Companions" },
  { id: "Archwing", label: "Archwing" },
  { id: "other", label: "Other" },
];

export type SetFilters = {
  group: string;
  search: string;
  hasParts: boolean;
  complete: boolean;
  incomplete: boolean;
  dupes: boolean;
  missingOne: boolean;
  /** Only sets with a spare part that is better traded for ducats than sold. */
  ducatSpares: boolean;
  /** Both or neither selected: no filter. */
  built: Array<"owned" | "notowned">;
  /** Both or neither selected: no filter. */
  vault: Array<"vaulted" | "unvaulted">;
  /** Both or neither selected: no filter. */
  building: Array<"building" | "notbuilding">;
  sort: "value" | "plat" | "ducats" | "az" | "za";
};

export const DEFAULT_SET_FILTERS: SetFilters = {
  group: "all",
  search: "",
  hasParts: false,
  complete: false,
  incomplete: false,
  dupes: false,
  missingOne: false,
  ducatSpares: false,
  built: [],
  vault: [],
  building: [],
  sort: "value",
};

/** Filters in the Filters menu that are set; the toolbar chips are not counted. */
export const activeSetFilterCount = (f: SetFilters) =>
  (f.missingOne ? 1 : 0) + (f.ducatSpares ? 1 : 0) + (f.incomplete ? 1 : 0) + f.built.length + f.vault.length + f.building.length;

/** Prime Sets presets keep every filter and the sort. */
export const setPresetCodec: PresetCodec<SetFilters> = {
  module: "sets",
  decode: (v) =>
    decodeFields(v, DEFAULT_SET_FILTERS, {
      group: oneOf(SET_GROUPS.map((g) => g.id)),
      search: isString,
      hasParts: isBool,
      complete: isBool,
      incomplete: isBool,
      dupes: isBool,
      missingOne: isBool,
      ducatSpares: isBool,
      built: listOf(oneOf(["owned", "notowned"])),
      vault: listOf(oneOf(["vaulted", "unvaulted"])),
      building: listOf(oneOf(["building", "notbuilding"])),
      sort: oneOf(["value", "plat", "ducats", "az", "za"]),
    }),
  encode: (f) => f,
};

export const toggleIn = <T>(list: readonly T[], value: T): T[] => (list.includes(value) ? list.filter((v) => v !== value) : [...list, value]);

/** What one part of a set fetches (get_set_values). */
export type PartValue = {
  unique_name: string;
  price: number | null;
  /** The price from which the part is better sold; null without ducats. */
  sell_from: number | null;
  /** The better way to get rid of a copy; null when the price or ducats are unknown. */
  better: "plat" | "ducats" | null;
};

/**
 * What one set's worth of owned parts fetches (get_set_values): copies above
 * what one set needs are left out, so a complete set compares like for like
 * with the set price.
 */
export type SetValue = {
  /** Market price of the whole set. */
  set: number | null;
  /** The owned parts sold one by one; null when an owned part has no price. */
  parts: number | null;
  /** Ducats of the same parts. */
  ducats: number;
  /** The better way to sell; only for a complete set with both prices known. */
  best: "set" | "parts" | null;
  /** Most platinum the owned parts fetch, for sorting; null when unknown. */
  top: number | null;
  /** A copy above what one set needs is better traded for ducats. */
  ducat_spares: boolean;
  part_values: PartValue[];
};

const NO_VALUE: SetValue = { set: null, parts: null, ducats: 0, best: null, top: null, ducat_spares: false, part_values: [] };

export type SetContext = {
  /** What every set fetches, by set name. */
  values: ReadonlyMap<string, SetValue>;
  /** Prices known to the frontend, to tell a price still on its way from one that is not there. */
  prices: PriceMap;
  /** Slugs whose price lookup has not answered yet. */
  queued: ReadonlySet<string>;
};

/** Whether a price is still on its way: its lookup is queued and no price is known. */
const priceLoading = (ctx: SetContext, slug: string | null): boolean => slug !== null && ctx.queued.has(slug) && !ctx.prices.has(slug);

/** What a set fetches; nothing known while the values load. */
export const setValue = (set: PrimeSet, ctx: SetContext): SetValue => ctx.values.get(set.name) ?? NO_VALUE;

export type SetSummary = {
  owned: number;
  complete: boolean;
  dupes: boolean;
  /** A copy above what the set needs is better traded for ducats than sold. */
  ducatSpares: boolean;
  itemOwned: boolean;
  vaulted: boolean;
  ducats: number;
  /** Null when the market does not list the set. */
  slug: string | null;
  price: number | null;
};

export function summarizeSet(set: PrimeSet, ctx: SetContext): SetSummary {
  const slug = set.set_market_slug;
  return {
    owned: set.owned_parts,
    complete: set.complete,
    dupes: set.has_spares,
    ducatSpares: setValue(set, ctx).ducat_spares,
    itemOwned: set.parent.owned > 0,
    vaulted: set.parent.vaulted === true,
    ducats: set.ducats,
    slug,
    price: setValue(set, ctx).set,
  };
}

/** Which of a set's values wait for a price. The parts wait only when every owned part without a price is still loading. */
export function setValueLoading(set: PrimeSet, summary: SetSummary, ctx: SetContext): { set: boolean; parts: boolean } {
  const unpriced = set.parts.filter((p) => p.in_set > 0 && priceOf(ctx.prices, p.market_slug) === null);
  return {
    set: priceLoading(ctx, summary.slug),
    parts: unpriced.length > 0 && unpriced.every((p) => priceLoading(ctx, p.market_slug)),
  };
}

export type SetRow = {
  set: PrimeSet;
  summary: SetSummary;
  value: SetValue;
  /** Why the set matched the search when its name does not say. */
  reason: string | null;
};

/**
 * Whether a set matches the search terms (any of them): by name, a part name,
 * "vaulted" for a vaulted set, or its navigator category. `reason` says what
 * matched when the name did not.
 */
export function matchSet(set: PrimeSet, vaulted: boolean, search: string): { match: boolean; reason: string | null } {
  const group = SET_GROUPS.find((g) => g.id === set.group)?.label;
  const result = matchSearch(search, [
    { label: "Name", values: [set.name], primary: true },
    { label: "Part", values: set.parts.map((part) => partLabel(part.name, set.name)) },
    { label: "Status", values: vaulted ? ["Vaulted"] : ["Unvaulted"], exact: true },
    { label: "Category", values: group ? [group] : [] },
  ]);
  return { match: result.matched, reason: result.reason };
}

export function visibleSets(sets: readonly PrimeSet[], f: SetFilters, ctx: SetContext, building: ReadonlySet<string> = new Set()): SetRow[] {
  const rows = sets
    .filter((s) => f.group === "all" || s.group === f.group)
    .flatMap((set) => {
      const summary = summarizeSet(set, ctx);
      const { match, reason } = matchSet(set, summary.vaulted, f.search);
      return match ? [{ set, summary, value: setValue(set, ctx), reason }] : [];
    })
    .filter(({ set, summary: s }) => {
      if (f.hasParts && s.owned === 0) return false;
      if (!matchesConcept(selectionFromBooleans(f.complete, f.incomplete), s.complete)) return false;
      if (f.dupes && !s.dupes) return false;
      if (f.missingOne && s.owned !== set.parts.length - 1) return false;
      if (f.ducatSpares && !s.ducatSpares) return false;
      if (f.built.length === 1 && (f.built[0] === "owned") !== s.itemOwned) return false;
      if (f.vault.length === 1 && (f.vault[0] === "vaulted") !== s.vaulted) return false;
      const isBuilding = building.has(set.parent.unique_name) || set.parts.some((part) => building.has(part.unique_name));
      if (f.building.length === 1 && (f.building[0] === "building") !== isBuilding) return false;
      return true;
    });
  const byName = (a: SetRow, b: SetRow) => a.set.name.localeCompare(b.set.name);
  return rows.sort((a, b) => {
    switch (f.sort) {
      case "value":
        return (b.value.top ?? -1) - (a.value.top ?? -1) || byName(a, b);
      case "ducats":
        return b.summary.ducats - a.summary.ducats || byName(a, b);
      case "plat":
        return (b.summary.price ?? 0) - (a.summary.price ?? 0) || byName(a, b);
      case "za":
        return byName(b, a);
      default:
        return byName(a, b);
    }
  });
}

/**
 * Part names in the order the game lists them: the main blueprint, then
 * warframe, weapon, companion and archwing parts.
 */
const PART_ORDER = [
  "Blueprint",
  "Neuroptics",
  "Chassis",
  "Barrel",
  "Receiver",
  "Stock",
  "Upper Limb",
  "Lower Limb",
  "String",
  "Grip",
  "Blade",
  "Handle",
  "Hilt",
  "Head",
  "Guard",
  "Link",
  "Chain",
  "Disc",
  "Boot",
  "Gauntlet",
  "Pouch",
  "Stars",
  "Ornament",
  "Carapace",
  "Cerebrum",
  // Last, so warframes read Neuroptics, Chassis, Systems and sentinels Carapace, Cerebrum, Systems.
  "Systems",
  "Harness",
  "Wings",
];

const partRank = (label: string) => {
  const base = label === "Blueprint" ? label : label.replace(/ Blueprint$/, "");
  const i = PART_ORDER.indexOf(base);
  return i < 0 ? PART_ORDER.length : i;
};

/** Parts in the game's order, with what the card shows. */
export function setParts(set: PrimeSet, ctx: SetContext) {
  const values = new Map(setValue(set, ctx).part_values.map((v) => [v.unique_name, v]));
  return set.parts
    .map((item) => {
      const slug = item.market_slug;
      const value = values.get(item.unique_name);
      const price = value?.price ?? null;
      return {
        item,
        label: partLabel(item.name, set.name),
        qty: item.owned,
        required: item.required,
        slug,
        price,
        /** The price is still on its way. */
        priceLoading: priceLoading(ctx, slug),
        /** Price from which this part is better sold; null without ducats. */
        sellFrom: value?.sell_from ?? null,
        /** The better way to get rid of a copy; null when the price or ducats are unknown. */
        better: value?.better ?? null,
      };
    })
    .sort((a, b) => partRank(a.label) - partRank(b.label) || a.label.localeCompare(b.label));
}

// ── Mods & Arcanes ──────────────────────────────────────────────────────────

export type ModFilters = {
  search: string;
  /** Navigator entry: an id from MOD_GROUPS (domain/items.ts). */
  group: string;
  /** Only what you own. */
  owned: boolean;
  /** Only what you do not own. */
  notOwned: boolean;
  /** Only mods with a copy at max rank. */
  complete: boolean;
  /** Only mods you own with no copy at the max rank yet. */
  incomplete: boolean;
  tradeable: boolean;
  notTradeable: boolean;
  recent: boolean;
  sort: "qty" | "plat" | "recent" | "az" | "za";
  /** Rarities to show (any of them); empty shows every rarity. */
  rarity: readonly string[];
  /** Polarities to show, lower case as WFCD writes them; empty shows all. */
  polarity: readonly string[];
  /** Augment and exilus mods only (any of them); empty shows every mod. */
  traits: readonly ModTrait[];
  /** Owned ranks to show (any of them); empty shows every rank. */
  ranks: readonly ModRankFilter[];
};

export type ModTrait = "augment" | "exilus";

export const DEFAULT_MOD_FILTERS: ModFilters = {
  search: "",
  group: "all",
  owned: false,
  notOwned: false,
  complete: false,
  incomplete: false,
  tradeable: false,
  notTradeable: false,
  recent: false,
  sort: "qty",
  rarity: [],
  polarity: [],
  traits: [],
  ranks: [],
};

/** Mods & Arcanes presets keep every filter and the sort. */
export const modPresetCodec: PresetCodec<ModFilters> = {
  module: "mods",
  decode: (v) =>
    decodeFields(v, DEFAULT_MOD_FILTERS, {
      search: isString,
      group: isString,
      owned: isBool,
      notOwned: isBool,
      complete: isBool,
      incomplete: isBool,
      tradeable: isBool,
      notTradeable: isBool,
      recent: isBool,
      sort: oneOf(["qty", "plat", "recent", "az", "za"]),
      rarity: listOf(isString),
      polarity: listOf(isString),
      traits: listOf(oneOf(["augment", "exilus"])),
      ranks: listOf((r) => r === "unranked" || (typeof r === "number" && Number.isInteger(r) && r >= 0)),
    }),
  encode: (f) => f,
};

/** How many filters in the Mods & Arcanes popover are set. */
export const activeModFilterCount = (f: ModFilters) =>
  f.rarity.length +
  f.polarity.length +
  f.traits.length +
  Number(f.owned) +
  Number(f.notOwned) +
  Number(f.complete) +
  Number(f.incomplete) +
  Number(f.tradeable) +
  Number(f.notTradeable) +
  Number(f.recent);

/** A mod or arcane the Mods & Arcanes screen lists. */
export const isModOrArcane = (i: CatalogItem) => i.category === "Mods" || i.category === "Arcanes";

export function visibleMods(
  catalog: readonly ItemSummary[],
  f: ModFilters,
  ctx: { prices: PriceMap; meta: Readonly<Record<string, CardMeta>>; recent?: ReadonlyMap<string, RecentChange> },
): ItemSummary[] {
  const q = f.search.trim().toLowerCase();
  const price = (i: ItemSummary) => priceOf(ctx.prices, i.market_slug) ?? 0;
  const count = (i: ItemSummary) => i.owned;
  return catalog
    .filter((i) => {
      if (!isModOrArcane(i)) return false;
      const meta = ctx.meta[i.unique_name];
      if (!i.mod_info?.groups.includes(f.group)) return false;
      if (q && !matchMod(q, modDisplayName(i), meta).matched) return false;
      if (f.rarity.length > 0 && !f.rarity.includes(meta?.rarity ?? "")) return false;
      if (f.polarity.length > 0 && !f.polarity.includes(meta?.polarity ?? "")) return false;
      if (f.traits.length > 0 && !f.traits.some((t) => (t === "exilus" ? i.mod_info?.exilus === true : meta?.augment === true))) return false;
      if (f.ranks.length > 0) {
        const byRank = i.copies?.by_rank ?? {};
        if (!f.ranks.some((r) => (byRank[r === "unranked" ? "0" : String(r)] ?? 0) > 0)) return false;
      }
      if (!matchesConcept(selectionFromBooleans(f.owned, f.notOwned), count(i) > 0)) return false;
      const complete = count(i) > 0 && !i.mod_info.incomplete;
      if (!matchesConcept(selectionFromBooleans(f.complete, f.incomplete), complete)) return false;
      if (!matchesConcept(selectionFromBooleans(f.tradeable, f.notTradeable), i.tradeable)) return false;
      if (f.recent && !ctx.recent?.has(i.unique_name)) return false;
      return true;
    })
    .sort((a, b) => {
      if (f.sort === "qty") return count(b) - count(a) || a.name.localeCompare(b.name);
      if (f.sort === "plat") return price(b) - price(a) || a.name.localeCompare(b.name);
      if (f.sort === "recent") return byLatestChange(ctx.recent, a.unique_name, b.unique_name) || a.name.localeCompare(b.name);
      if (f.sort === "za") return b.name.localeCompare(a.name);
      return a.name.localeCompare(b.name);
    });
}

// ── Item window ─────────────────────────────────────────────────────────────

export type WfmStatPoint = { datetime: string; median: number; volume: number };
export type WfmPublicOrder = {
  platinum: number;
  quantity: number;
  rank: number | null;
  user: { ingameName: string; reputation: number; status: "ingame" | "online" | "offline" };
};

/** An item's market as the backend sends it (wfm_get_item_market), typed by `src/backend/crates/market/src/book.rs`. */
export type ItemMarket = {
  /** Best first, at most 15 a side. */
  sell: WfmPublicOrder[];
  buy: WfmPublicOrder[];
  /** Daily points of the last 90 days; empty when the history could not be read. */
  history: WfmStatPoint[];
  median48h: number | null;
  /** The price the order form starts at: the best order on that side, else the 48h median. */
  prefill: { sell: number; buy: number };
};

/** A warframe.market item and what an order for it has to name (`ItemOptions` in src/backend/crates/market/src/item.rs). */
export type WfmItemInfo = {
  id: string;
  maxRank: number | null;
  /** Such as a relic's refinements; the usual one first. */
  subtypes: string[];
  /** One trade can hold several, so an order says how many. */
  bulkTradable: boolean;
  maxAmberStars: number | null;
  maxCyanStars: number | null;
};

/** What an order says about its item besides price and quantity; null for what the item does not have. */
export type OrderDetails = {
  rank: number | null;
  subtype: string | null;
  perTrade: number | null;
  amberStars: number | null;
  cyanStars: number | null;
};

/** The details of an item that needs none. */
export const NO_DETAILS: OrderDetails = { rank: null, subtype: null, perTrade: null, amberStars: null, cyanStars: null };

/** The most copies of an item one trade can hold. */
export const MAX_PER_TRADE = 6;

/** The details a new order for `item` starts with: the usual subtype, one copy per trade and an empty sculpture. */
export const defaultDetails = (item: WfmItemInfo, rank = 0): OrderDetails => ({
  rank: item.maxRank === null ? null : Math.min(rank, item.maxRank),
  subtype: item.subtypes[0] ?? null,
  perTrade: item.bulkTradable ? 1 : null,
  amberStars: item.maxAmberStars === null ? null : 0,
  cyanStars: item.maxCyanStars === null ? null : 0,
});

/** warframe.market only takes a quantity that whole trades can hand over. */
export const fillsTrades = (quantity: number, perTrade: number | null) => perTrade === null || quantity % perTrade === 0;

/** What the forms say about a quantity that does not. */
export const wholeTrades = (perTrade: number | null) => `The quantity must be a multiple of ${String(perTrade)}, the number per trade.`;

export type Sparkline = { points: string; area: string; low: number; high: number; last: number };

/** Last 21 points (three weeks) as SVG coordinates in a 320×56 box. */
export function sparkline(stats: readonly WfmStatPoint[], width = 320, height = 56): Sparkline | null {
  const pts = stats.slice(-21).map((s) => s.median);
  if (pts.length < 2) return null;
  const min = Math.min(...pts) * 0.97;
  const max = Math.max(...pts) * 1.03;
  const range = max - min || 1;
  const x = (i: number) => (i / (pts.length - 1)) * width;
  const y = (p: number) => height - ((p - min) / range) * height;
  const points = pts.map((p, i) => `${x(i).toFixed(1)},${y(p).toFixed(1)}`).join(" ");
  return {
    points,
    area: `0,${String(height)} ${points} ${String(width)},${String(height)}`,
    low: Math.min(...pts),
    high: Math.max(...pts),
    last: pts[pts.length - 1] ?? 0,
  };
}

export const statusLabel = (status: string) => (status === "ingame" ? "In game" : status === "online" ? "Online" : "Offline");

/** Seller rows → you buy; buyer rows → you sell. */
export function whisper(order: WfmPublicOrder, side: "sell" | "buy", itemName: string): string {
  const action = side === "sell" ? "buy" : "sell";
  return `/w ${order.user.ingameName} Hi! I want to ${action}: "${itemName}" for ${String(order.platinum)} platinum. (warframe.market)`;
}

/** The page of an item or set on warframe.market. */
export const marketUrl = (slug: string) => `https://warframe.market/items/${encodeURIComponent(slug)}`;

/** What opens the item window: a set, a part, or a mod (optionally at a rank). */
export type MarketTarget = {
  slug: string;
  name: string;
  rank: number | null;
  /** The id of one of my listings to open the form of (Trading). */
  edit?: string;
};
