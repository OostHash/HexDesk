import { decodeFields, isBool, isString, listOf, oneOf, type PresetCodec } from "./filterPresets.ts";
import type { RecipeComponent } from "./foundry.ts";
import { sellFromFor, type ItemSummary, type ModRankFilter, type SellFrom } from "./inventory.ts";
import { matchMod } from "./modSearch.ts";
import { inModGroup, isExilusMod, isIncomplete, modDisplayName, modGroups, type CardMeta } from "./items.ts";
import type { CatalogItem } from "./relics.ts";
import { matchesTerms, splitSearchTerms } from "./relics.ts";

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
};

/** One prime item and its relic parts with what the player owns, from get_prime_sets. */
export type PrimeSet = {
  name: string;
  parent: ItemSummary;
  parts: SetPartItem[];
  /** Null when warframe.market does not list the set. */
  set_market_slug: string | null;
};

/** Most of each component any recipe needs (Aksomati Prime: 2× Barrel). */
export function requiredCounts(recipes: Iterable<readonly RecipeComponent[]>): Map<string, number> {
  const out = new Map<string, number>();
  const walk = (comps: readonly RecipeComponent[], multiplier: number) => {
    for (const c of comps) {
      const total = multiplier * c.count;
      out.set(c.unique_name, Math.max(out.get(c.unique_name) ?? 0, total));
      if (c.components.length > 0) walk(c.components, total);
    }
  };
  for (const r of recipes) walk(r, 1);
  return out;
}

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

const NAMED_SET_GROUPS = new Set(SET_GROUPS.map((g) => g.id).filter((id) => id !== "all" && id !== "other"));

/** Navigator group of a set: its built item's category, else Other. */
export const setGroup = (set: PrimeSet): string => (NAMED_SET_GROUPS.has(set.parent.category) ? set.parent.category : "other");

export type SetFilters = {
  group: string;
  search: string;
  hasParts: boolean;
  complete: boolean;
  dupes: boolean;
  missingOne: boolean;
  /** Only sets with a spare part that is better traded for ducats than sold. */
  ducatSpares: boolean;
  /** Both or neither selected: no filter. */
  built: Array<"owned" | "notowned">;
  /** Both or neither selected: no filter. */
  vault: Array<"vaulted" | "unvaulted">;
  sort: "value" | "plat" | "ducats" | "az" | "za";
};

export const DEFAULT_SET_FILTERS: SetFilters = {
  group: "all",
  search: "",
  hasParts: false,
  complete: false,
  dupes: false,
  missingOne: false,
  ducatSpares: false,
  built: [],
  vault: [],
  sort: "value",
};

/** Filters in the Filters menu that are set; the toolbar chips are not counted. */
export const activeSetFilterCount = (f: SetFilters) => (f.missingOne ? 1 : 0) + (f.ducatSpares ? 1 : 0) + f.built.length + f.vault.length;

/** Prime Sets presets keep every filter and the sort. */
export const setPresetCodec: PresetCodec<SetFilters> = {
  module: "sets",
  decode: (v) =>
    decodeFields(v, DEFAULT_SET_FILTERS, {
      group: oneOf(SET_GROUPS.map((g) => g.id)),
      search: isString,
      hasParts: isBool,
      complete: isBool,
      dupes: isBool,
      missingOne: isBool,
      ducatSpares: isBool,
      built: listOf(oneOf(["owned", "notowned"])),
      vault: listOf(oneOf(["vaulted", "unvaulted"])),
      sort: oneOf(["value", "plat", "ducats", "az", "za"]),
    }),
  encode: (f) => f,
};

export const toggleIn = <T>(list: readonly T[], value: T): T[] => (list.includes(value) ? list.filter((v) => v !== value) : [...list, value]);

export type SetContext = {
  /** Per ducat value, the price from which a part is better sold (`sellFromSetting`). */
  sellFrom: SellFrom;
  required: ReadonlyMap<string, number>;
  prices: PriceMap;
  /** Slugs whose price lookup has not answered yet. */
  queued: ReadonlySet<string>;
};

/** Whether a price is still on its way: its lookup is queued and no price is known. */
const priceLoading = (ctx: SetContext, slug: string | null): boolean => slug !== null && ctx.queued.has(slug) && !ctx.prices.has(slug);

const need = (ctx: SetContext, id: string) => ctx.required.get(id) ?? 1;

/**
 * Whether a copy of a part is better sold or traded for ducats: sold once its
 * price reaches the sell-from price for its ducat value. `better` is null when
 * the price or ducats are unknown.
 */
function betterDeal(item: PrimeSet["parts"][number], price: number | null, ctx: SetContext) {
  const sellFrom = item.ducats != null && item.ducats > 0 ? sellFromFor(item.ducats, ctx.sellFrom) : null;
  const better = price === null || sellFrom === null ? null : price >= sellFrom ? ("plat" as const) : ("ducats" as const);
  return { sellFrom, better };
}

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
  const owned = set.parts.filter((p) => p.owned > 0).length;
  const slug = set.set_market_slug;
  return {
    owned,
    complete: owned === set.parts.length,
    dupes: set.parts.some((p) => p.owned > need(ctx, p.unique_name)),
    ducatSpares: set.parts.some(
      (p) => p.owned > need(ctx, p.unique_name) && betterDeal(p, priceOf(ctx.prices, p.market_slug), ctx).better === "ducats",
    ),
    itemOwned: set.parent.owned > 0,
    vaulted: set.parent.vaulted === true,
    ducats: set.parts.reduce((s, p) => s + (p.ducats ?? 0) * p.owned, 0),
    slug,
    price: priceOf(ctx.prices, slug),
  };
}

/**
 * What one set's worth of owned parts fetches: copies above what the recipe
 * needs are dupes and are left out, so a complete set compares like for like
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
};

export function setValue(set: PrimeSet, summary: SetSummary, ctx: SetContext): SetValue {
  let parts: number | null = 0;
  let ducats = 0;
  for (const p of set.parts) {
    const copies = Math.min(p.owned, need(ctx, p.unique_name));
    if (copies === 0) continue;
    ducats += (p.ducats ?? 0) * copies;
    const price = priceOf(ctx.prices, p.market_slug);
    parts = price === null || parts === null ? null : parts + price * copies;
  }
  const whole = summary.price;
  const best = summary.complete && whole !== null && parts !== null ? (whole >= parts ? "set" : "parts") : null;
  const top = summary.complete ? (best === "set" ? whole : best === "parts" ? parts : (whole ?? parts)) : parts;
  return { set: whole, parts, ducats, best, top };
}

/** Which of a set's values wait for a price. The parts wait only when every owned part without a price is still loading. */
export function setValueLoading(set: PrimeSet, summary: SetSummary, ctx: SetContext): { set: boolean; parts: boolean } {
  const unpriced = set.parts.filter((p) => Math.min(p.owned, need(ctx, p.unique_name)) > 0 && priceOf(ctx.prices, p.market_slug) === null);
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
export function matchSet(set: PrimeSet, vaulted: boolean, terms: readonly string[]): { match: boolean; reason: string | null } {
  if (terms.length === 0 || matchesTerms(terms, set.name)) return { match: true, reason: null };
  const part = set.parts.map((p) => partLabel(p.name, set.name)).find((label) => matchesTerms(terms, label));
  if (part) return { match: true, reason: `Part: ${part}` };
  if (vaulted && matchesTerms(terms, "vaulted")) return { match: true, reason: "Vaulted" };
  const group = SET_GROUPS.find((g) => g.id === setGroup(set))?.label;
  if (group && matchesTerms(terms, group)) return { match: true, reason: group };
  return { match: false, reason: null };
}

export function visibleSets(sets: readonly PrimeSet[], f: SetFilters, ctx: SetContext): SetRow[] {
  const terms = splitSearchTerms(f.search);
  const rows = sets
    .filter((s) => f.group === "all" || setGroup(s) === f.group)
    .flatMap((set) => {
      const summary = summarizeSet(set, ctx);
      const { match, reason } = matchSet(set, summary.vaulted, terms);
      return match ? [{ set, summary, value: setValue(set, summary, ctx), reason }] : [];
    })
    .filter(({ set, summary: s }) => {
      if (f.hasParts && s.owned === 0) return false;
      if (f.complete && !s.complete) return false;
      if (f.dupes && !s.dupes) return false;
      if (f.missingOne && s.owned !== set.parts.length - 1) return false;
      if (f.ducatSpares && !s.ducatSpares) return false;
      if (f.built.length === 1 && (f.built[0] === "owned") !== s.itemOwned) return false;
      if (f.vault.length === 1 && (f.vault[0] === "vaulted") !== s.vaulted) return false;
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

/** Per navigator group: sets with at least one owned part, and all sets. */
export function setGroupCounts(sets: readonly PrimeSet[]): { withParts: Record<string, number>; total: Record<string, number> } {
  const withParts: Record<string, number> = {};
  const total: Record<string, number> = {};
  for (const s of sets) {
    const has = s.parts.some((p) => p.owned > 0);
    for (const g of ["all", setGroup(s)]) {
      total[g] = (total[g] ?? 0) + 1;
      if (has) withParts[g] = (withParts[g] ?? 0) + 1;
    }
  }
  return { withParts, total };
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
  return set.parts
    .map((item) => {
      const slug = item.market_slug;
      const price = priceOf(ctx.prices, slug);
      const { sellFrom, better } = betterDeal(item, price, ctx);
      return {
        item,
        label: partLabel(item.name, set.name),
        qty: item.owned,
        required: need(ctx, item.unique_name),
        slug,
        price,
        /** The price is still on its way. */
        priceLoading: priceLoading(ctx, slug),
        /** Price from which this part is better sold; null without ducats. */
        sellFrom,
        /** The better way to get rid of a copy; null when the price or ducats are unknown. */
        better,
      };
    })
    .sort((a, b) => partRank(a.label) - partRank(b.label) || a.label.localeCompare(b.label));
}

/** Ducats of every owned part, and of copies above what the recipes need. */
export function ducatTotals(sets: readonly PrimeSet[], ctx: SetContext): { total: number; dupes: number } {
  let total = 0;
  let dupes = 0;
  for (const s of sets) {
    for (const p of s.parts) {
      const q = p.owned;
      total += (p.ducats ?? 0) * q;
      dupes += (p.ducats ?? 0) * Math.max(0, q - need(ctx, p.unique_name));
    }
  }
  return { total, dupes };
}

/** Slugs to queue: owned sets first, each set's slug before its parts. */
export function queueOrder(sets: readonly PrimeSet[]): string[] {
  const owned: string[] = [];
  const unowned: string[] = [];
  const seen = new Set<string>();
  for (const s of sets) {
    const target = s.parts.some((p) => p.owned > 0) ? owned : unowned;
    for (const slug of [s.set_market_slug, ...s.parts.map((p) => p.market_slug)]) {
      if (slug === null || seen.has(slug)) continue;
      seen.add(slug);
      target.push(slug);
    }
  }
  return [...owned, ...unowned];
}

// ── Mods & Arcanes ──────────────────────────────────────────────────────────

export type ModFilters = {
  search: string;
  /** Navigator entry: an id from MOD_GROUPS (domain/items.ts). */
  group: string;
  /** Only what you own. */
  owned: boolean;
  /** Only mods you own with no copy at the max rank yet. */
  incomplete: boolean;
  sort: "qty" | "plat" | "az" | "za";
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
  incomplete: false,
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
      incomplete: isBool,
      sort: oneOf(["qty", "plat", "az", "za"]),
      rarity: listOf(isString),
      polarity: listOf(isString),
      traits: listOf(oneOf(["augment", "exilus"])),
      ranks: listOf((r) => r === "unranked" || (typeof r === "number" && Number.isInteger(r) && r >= 0)),
    }),
  encode: (f) => f,
};

/** How many of the popover filters (rarity, polarity, traits, ranks) are set. */
export const activeModFilterCount = (f: ModFilters) => f.rarity.length + f.polarity.length + f.traits.length + f.ranks.length;

/** A mod or arcane the Mods & Arcanes screen lists. */
export const isModOrArcane = (i: CatalogItem) => i.category === "Mods" || i.category === "Arcanes";

/** Owned and total items per navigator entry of Mods & Arcanes. */
export function modGroupCounts(
  catalog: readonly ItemSummary[],
  meta: Readonly<Record<string, CardMeta>>,
): { owned: Record<string, number>; total: Record<string, number> } {
  const owned: Record<string, number> = {};
  const total: Record<string, number> = {};
  for (const i of catalog) {
    if (!isModOrArcane(i)) continue;
    const has = i.owned > 0;
    for (const key of modGroups(i, meta[i.unique_name])) {
      total[key] = (total[key] ?? 0) + 1;
      if (has) owned[key] = (owned[key] ?? 0) + 1;
    }
  }
  return { owned, total };
}

export function visibleMods(
  catalog: readonly ItemSummary[],
  f: ModFilters,
  ctx: { prices: PriceMap; meta: Readonly<Record<string, CardMeta>> },
): ItemSummary[] {
  const q = f.search.trim().toLowerCase();
  const price = (i: ItemSummary) => priceOf(ctx.prices, i.market_slug) ?? 0;
  const count = (i: ItemSummary) => i.owned;
  return catalog
    .filter((i) => {
      if (!isModOrArcane(i)) return false;
      const meta = ctx.meta[i.unique_name];
      if (!inModGroup(f.group, i, meta)) return false;
      if (q && !matchMod(q, modDisplayName(i), meta).matched) return false;
      if (f.rarity.length > 0 && !f.rarity.includes(meta?.rarity ?? "")) return false;
      if (f.polarity.length > 0 && !f.polarity.includes(meta?.polarity ?? "")) return false;
      if (f.traits.length > 0 && !f.traits.some((t) => (t === "exilus" ? isExilusMod(meta) : meta?.augment === true))) return false;
      if (f.ranks.length > 0) {
        const byRank = i.copies?.by_rank ?? {};
        if (!f.ranks.some((r) => (byRank[r === "unranked" ? "0" : String(r)] ?? 0) > 0)) return false;
      }
      if (f.owned && count(i) === 0) return false;
      if (f.incomplete && !isIncomplete(i.copies?.by_rank, meta?.max_rank)) return false;
      return true;
    })
    .sort((a, b) => {
      if (f.sort === "qty") return count(b) - count(a) || a.name.localeCompare(b.name);
      if (f.sort === "plat") return price(b) - price(a) || a.name.localeCompare(b.name);
      if (f.sort === "za") return b.name.localeCompare(a.name);
      return a.name.localeCompare(b.name);
    });
}

// ── Item window ─────────────────────────────────────────────────────────────

export type WfmStatPoint = { datetime: string; median: number; volume: number };
export type WfmPublicOrder = {
  id?: string;
  platinum: number;
  quantity: number;
  user: { ingameName: string; reputation: number; status: string };
  mod_rank?: number;
};
export type WfmItemOrders = { sell: WfmPublicOrder[]; buy: WfmPublicOrder[] };
export type WfmItemInfo = { id: string; modMaxRank?: number };

/** The "48h median" is the second-to-last statistics point. */
export const median48h = (stats: readonly WfmStatPoint[]): number | null => stats.slice(-2)[0]?.median ?? null;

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

/** Price the order form starts with: best order on that side, else the 48h median; whole platinum. */
export function prefillPrice(side: "sell" | "buy", orders: WfmItemOrders | undefined, median: number | null): number {
  const best = side === "sell" ? orders?.sell[0]?.platinum : orders?.buy[0]?.platinum;
  return Math.round(best ?? median ?? 0);
}

/** What opens the item window: a set, a part, or a mod (optionally at a rank). */
export type MarketTarget = {
  slug: string;
  name: string;
  imageName: string | null;
  rank: number | null;
  /** Set when editing one of my listings (Trading): the window saves instead of posting. */
  edit?: { orderId: string; platinum: number; quantity: number; visible: boolean };
};
