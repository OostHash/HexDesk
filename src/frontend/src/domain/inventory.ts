import { CREDITS, CREDITS_NAMES } from "./credits.ts";
import type { PresetCodec } from "./filterPresets.ts";
import { matchesConcept, selectionFromBooleans } from "./filterVocabulary.ts";
import type { CatalogItem } from "./relics.ts";
import { matchSearch } from "./search.ts";

/**
 * Inventory logic.
 * Filters keep a stable shape, so saved presets stay compatible.
 */

export const CATEGORIES: ReadonlyArray<{ id: string; label: string }> = [
  { id: "all", label: "All" },
  { id: "Resources", label: "Resources" },
  { id: "Mods", label: "Mods" },
  { id: "Relics", label: "Relics" },
  { id: "Arcanes", label: "Arcanes" },
  { id: "Warframes", label: "Warframes" },
  { id: "Primary", label: "Primary" },
  { id: "Secondary", label: "Secondary" },
  { id: "Melee", label: "Melee" },
  { id: "Companions", label: "Companions" },
  { id: "Archwing", label: "Archwing" },
  { id: "Operator Weapons", label: "Operator Weapons" },
  { id: "Parts", label: "Parts" },
  { id: "Blueprints", label: "Blueprints" },
  { id: "Miscellaneous", label: "Miscellaneous" },
  { id: "Sigils", label: "Sigils" },
  { id: "Glyphs", label: "Glyphs" },
  { id: "Honoria", label: "Honoria" },
  { id: "Skins", label: "Skins" },
  { id: "Railjack", label: "Railjack" },
];

export const SORT_MODES = [
  "qty-desc",
  "qty-asc",
  "name-asc",
  "name-desc",
  "plat-desc",
  "plat-asc",
  "ducat-desc",
  "ducat-asc",
  "ducat-ratio-desc",
  "ducat-ratio-asc",
  "recent",
] as const;
export type SortMode = (typeof SORT_MODES)[number];

export type InventoryFilters = {
  category: string;
  search: string;
  filterOwned: boolean;
  filterUnowned: boolean;
  filterComplete: boolean;
  filterIncomplete: boolean;
  filterRecent: boolean;
  filterPrime: boolean;
  filterNonPrime: boolean;
  filterVaulted: boolean;
  filterUnvaulted: boolean;
  filterTradeable: boolean;
  filterUntradeable: boolean;
  filterMastered: boolean;
  filterUnmastered: boolean;
  filterBuilding: boolean;
  filterNotBuilding: boolean;
  /** Syndicate stores to include; empty includes every store. */
  filterSyndicates: readonly string[];
  /** Mod ranks to show (any of them); empty shows every rank. */
  filterRank: readonly ModRankFilter[];
  sortMode: SortMode;
};

export type ModRankFilter = number | "unranked";

/** Rank filter with `rank` switched on or off, kept in a stable order (Unranked, then ascending). */
export function toggleRank(current: readonly number[], rank: number): number[];
export function toggleRank(current: readonly ModRankFilter[], rank: ModRankFilter): ModRankFilter[];
export function toggleRank(current: readonly ModRankFilter[], rank: ModRankFilter): ModRankFilter[] {
  const next = current.includes(rank) ? current.filter((r) => r !== rank) : [...current, rank];
  return next.sort((a, b) => (a === "unranked" ? -1 : b === "unranked" ? 1 : a - b));
}

export const DEFAULT_INVENTORY_FILTERS: InventoryFilters = {
  category: "all",
  search: "",
  filterOwned: false,
  filterUnowned: false,
  filterComplete: false,
  filterIncomplete: false,
  filterRecent: false,
  filterPrime: false,
  filterNonPrime: false,
  filterVaulted: false,
  filterUnvaulted: false,
  filterTradeable: false,
  filterUntradeable: false,
  filterMastered: false,
  filterUnmastered: false,
  filterBuilding: false,
  filterNotBuilding: false,
  filterSyndicates: [],
  filterRank: [],
  sortMode: "qty-desc",
};

/** Per ducat value, the price from which a part is better sold than traded for ducats (get_sell_from). */
export type SellFromTable = {
  /** Ducat value → platinum. */
  table: Readonly<Record<string, number>>;
  /** The ducat values prime parts have, low to high. */
  tiers: readonly number[];
  /** The lowest and highest price the player can set. */
  min: number;
  max: number;
};

export const needsPrices = (s: SortMode) => s.startsWith("plat") || s.startsWith("ducat-ratio");

/** Catalogue item with the fields only Inventory reads. */
export type InventoryCatalogItem = CatalogItem & { tradeable_wfm?: boolean | null };

/** Scanner mod counts: uniqueName → { total, by_rank }. */
export type ModCounts = Readonly<Record<string, { total: number; by_rank: Readonly<Record<string, number>> }>>;

/** One catalogue item with what the player owns of it, composed by the backend (get_item_summaries). */
export type ItemSummary = InventoryCatalogItem & {
  /** Copies owned; 0 for a subsumed warframe. */
  owned: number;
  /** Item rank reached for mastery. */
  mastery: number;
  subsumed: boolean;
  /** Copies by rank of an owned mod, arcane or riven. */
  copies: { total: number; by_rank: Readonly<Record<string, number>> } | null;
  /** Null when warframe.market does not list the item. */
  market_slug: string | null;
  /** A prime item or part. */
  prime: boolean;
  /** Players can trade it. */
  tradeable: boolean;
  /** Reached its mastery cap. */
  mastered: boolean;
  /** Done for the collection: mastered for masterable items, owned for the rest. */
  collected: boolean;
  /** Syndicate stores that sell the item or its blueprint. */
  syndicates: readonly string[];
  /** Relics that drop the item. */
  relics: readonly string[];
  /** How Mods & Arcanes files and filters a mod or arcane; absent for other items. */
  mod_info?: ModInfo;
  /** The current market price in platinum; null without one. */
  plat: number | null;
  /** Ducats per platinum, worked out by the backend; null unless both are known and above zero. */
  ducats_per_plat: number | null;
};

/** How Mods & Arcanes files and filters one mod or arcane (`hexdesk-data`). */
export type ModInfo = {
  /** Every navigator entry it is in: ids from MOD_GROUPS (src/frontend/src/domain/items.ts). */
  groups: readonly string[];
  /** Fits an exilus slot. */
  exilus: boolean;
  /** Owned, with no copy at the max rank yet. */
  incomplete: boolean;
  /** A veiled riven placeholder. */
  veiled_riven: boolean;
};

/** Owned and total listed items per category, and the ranks owned mods have (get_inventory_counts). */
export type InventoryCounts = {
  owned: Readonly<Record<string, number>>;
  total: Readonly<Record<string, number>>;
  /** Ranks above 0 that an owned mod has, low to high. */
  ranks: readonly number[];
};

/** Owned and total items per Mods & Arcanes navigator entry (get_mod_group_counts); an entry without items is absent. */
export type ModGroupCounts = {
  owned: Readonly<Record<string, number>>;
  total: Readonly<Record<string, number>>;
};

/** How an item changed within the "Changed recently" window (get_recent_changes). */
export type RecentChange = { delta: number; last_changed: number };

/**
 * Compares two items by when they last changed, latest first; items without a
 * change come last. Order ties by name, as the changelog does within a scan.
 */
export const byLatestChange = (recent: ReadonlyMap<string, RecentChange> | undefined, a: string, b: string): number =>
  (recent?.get(b)?.last_changed ?? 0) - (recent?.get(a)?.last_changed ?? 0);

export type InventoryRow = {
  item: ItemSummary;
  qty: number;
  plat: number | null;
  ducats: number | null;
  mastery: number;
  /** Why the search matched when the item name did not. */
  reason: string | null;
};

export type InventoryContext = {
  items: readonly ItemSummary[];
  /** Whether the items carry prices yet; price sorts fall back until they do. */
  pricesReady: boolean;
  /** Items that changed recently, by uniqueName. */
  recent: ReadonlyMap<string, RecentChange>;
  building?: ReadonlySet<string>;
};

/** Sort used now: price sorts fall back to `fallback` until prices are ready. */
export function effectiveSort(f: InventoryFilters, pricesReady: boolean, fallback: SortMode): SortMode {
  return needsPrices(f.sortMode) && !pricesReady ? fallback : f.sortMode;
}

export function visibleItems(f: InventoryFilters, ctx: InventoryContext, fallbackSort: SortMode = "qty-desc"): { rows: InventoryRow[] } {
  const sort = effectiveSort(f, ctx.pricesReady, fallbackSort);
  const rows: InventoryRow[] = [];
  for (const item of ctx.items) {
    if (f.category !== "all" && item.category !== f.category) continue;
    const search = matchSearch(f.search, [
      { label: "Name", values: [item.name], primary: true },
      { label: "Also called", values: item.unique_name === CREDITS ? CREDITS_NAMES : [] },
      { label: "Category", values: [item.category] },
      { label: "Syndicate", values: item.syndicates },
      { label: "Relic", values: item.relics },
    ]);
    if (!search.matched) continue;
    const qty = item.owned;
    if (!matchesConcept(selectionFromBooleans(f.filterOwned, f.filterUnowned), qty > 0)) continue;
    if (!matchesConcept(selectionFromBooleans(f.filterComplete, f.filterIncomplete), item.collected)) continue;
    if (f.filterRecent && !ctx.recent.has(item.unique_name)) continue;
    if (!matchesConcept(selectionFromBooleans(f.filterPrime, f.filterNonPrime), item.prime)) continue;
    if (!matchesConcept(selectionFromBooleans(f.filterVaulted, f.filterUnvaulted), item.vaulted)) continue;
    const plat = item.plat;
    const ducats = item.ducats ?? null;
    if (!matchesConcept(selectionFromBooleans(f.filterTradeable, f.filterUntradeable), item.tradeable)) continue;
    const mastered = item.masterable === true ? item.mastered : null;
    if (!matchesConcept(selectionFromBooleans(f.filterMastered, f.filterUnmastered), mastered)) continue;
    if (!matchesConcept(selectionFromBooleans(f.filterBuilding, f.filterNotBuilding), ctx.building?.has(item.unique_name) ?? false)) continue;
    if (f.filterSyndicates.length > 0 && !f.filterSyndicates.some((store) => item.syndicates.includes(store))) continue;
    if (f.filterRank.length > 0 && item.mod_info !== undefined) {
      const counts = item.copies;
      if (!counts) continue;
      if (!f.filterRank.some((r) => (counts.by_rank[r === "unranked" ? "0" : String(r)] ?? 0) > 0)) continue;
    }
    rows.push({ item, qty, plat, ducats, mastery: item.mastery, reason: search.reason });
  }
  const byName = (a: InventoryRow, b: InventoryRow) => a.item.name.localeCompare(b.item.name);
  /** By value, with the rows that have none last in either direction. */
  const byValue = (value: (r: InventoryRow) => number | null, direction: 1 | -1) => (a: InventoryRow, b: InventoryRow) => {
    const [x, y] = [value(a) ?? 0, value(b) ?? 0];
    return Number(y > 0) - Number(x > 0) || (x - y) * direction || byName(a, b);
  };
  const ratio = (r: InventoryRow) => r.item.ducats_per_plat;
  rows.sort((a, b) => {
    switch (sort) {
      case "plat-asc":
        return byValue((r) => r.plat, 1)(a, b);
      case "plat-desc":
        return byValue((r) => r.plat, -1)(a, b);
      case "ducat-asc":
        return byValue((r) => r.ducats, 1)(a, b);
      case "ducat-desc":
        return byValue((r) => r.ducats, -1)(a, b);
      case "ducat-ratio-asc":
        return byValue(ratio, 1)(a, b);
      case "ducat-ratio-desc":
        return byValue(ratio, -1)(a, b);
      case "recent":
        return byLatestChange(ctx.recent, a.item.unique_name, b.item.unique_name) || byName(a, b);
      default: {
        // Quantity and name sorts list owned items first.
        const owned = Number(b.qty > 0) - Number(a.qty > 0);
        if (owned !== 0) return owned;
        if (sort === "name-asc") return byName(a, b);
        if (sort === "name-desc") return byName(b, a);
        if (sort === "qty-asc") return a.qty - b.qty || byName(a, b);
        return b.qty - a.qty || byName(a, b);
      }
    }
  });
  return { rows };
}

// ── Changes ─────────────────────────────────────────────────────────────────

/** One quantity change (backend db.rs QuantityChange); timestamp in unix seconds. */
export type ChangeEntry = {
  /** Database row id; 0 for changes not stored yet. */
  id?: number;
  unique_name: string;
  item_name: string;
  old_qty?: number;
  new_qty?: number;
  delta: number;
  timestamp: number;
  rank?: number | null;
};

/** What "Changed recently" covers; chosen in Settings → Filters. */
export const RECENT_WINDOWS = ["session", "hour", "day", "week", "all"] as const;
export type RecentWindow = (typeof RECENT_WINDOWS)[number];

export const RECENT_WINDOW_LABEL: Readonly<Record<RecentWindow, string>> = {
  session: "Since HexDesk started",
  hour: "Last hour",
  day: "Last 24 hours",
  week: "Last 7 days",
  all: "Everything in the changelog",
};

/** The stored setting, or "since HexDesk started" when it is missing or unknown. */
export const recentWindowFrom = (v: unknown): RecentWindow =>
  typeof v === "string" && (RECENT_WINDOWS as readonly string[]).includes(v) ? (v as RecentWindow) : "session";

/** Short age for a change badge: now, 12m, 3h, 2d. */
export function formatAge(minutes: number): string {
  if (minutes < 1) return "now";
  if (minutes < 60) return `${String(minutes)}m`;
  if (minutes < 24 * 60) return `${String(Math.floor(minutes / 60))}h`;
  return `${String(Math.floor(minutes / (24 * 60)))}d`;
}

// ── Presets ─────────────────────────────────────────────────────────────────

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);

/** Reads a stored Inventory preset, older shapes included; null when it is not valid. */
export const inventoryPresetCodec: PresetCodec<InventoryFilters> = {
  module: "inventory",
  decode: (v) => {
    if (!isRecord(v)) return null;
    const bools = ["filterOwned", "filterRecent", "filterPrime", "filterVaulted", "filterUnvaulted"] as const;
    if (typeof v.category !== "string" || typeof v.search !== "string" || bools.some((k) => typeof v[k] !== "boolean")) return null;
    // Older presets stored one rank (or null); newer ones a list.
    const isRank = (r: unknown): r is ModRankFilter => typeof r === "number" || r === "unranked";
    const rawRank: unknown = v.filterRank;
    let filterRank: ModRankFilter[];
    if (rawRank === null || rawRank === undefined) filterRank = [];
    else if (isRank(rawRank)) filterRank = [rawRank];
    else if (Array.isArray(rawRank) && rawRank.every(isRank))
      filterRank = rawRank.reduce<ModRankFilter[]>((acc, r) => (acc.includes(r) ? acc : toggleRank(acc, r)), []);
    else return null;
    const stored = v.sortMode;
    if (typeof stored !== "string" || !(SORT_MODES as readonly string[]).includes(stored)) return null;
    const sortMode: SortMode =
      v.filterPlat === true
        ? stored === "plat-asc"
          ? "plat-asc"
          : "plat-desc"
        : v.filterDucats === true
          ? stored === "ducat-asc"
            ? "ducat-asc"
            : "ducat-desc"
          : (stored as SortMode);
    return {
      category: v.category,
      search: v.search,
      filterOwned: v.filterOwned === true,
      filterUnowned: v.filterUnowned === true,
      filterComplete: v.filterComplete === true,
      filterIncomplete: v.filterIncomplete === true,
      filterRecent: v.filterRecent === true,
      filterPrime: v.filterPrime === true,
      filterNonPrime: v.filterNonPrime === true,
      filterVaulted: v.filterVaulted === true,
      filterUnvaulted: v.filterUnvaulted === true,
      filterTradeable: v.filterTradeable === true,
      filterUntradeable: v.filterUntradeable === true,
      filterMastered: v.filterMastered === true,
      filterUnmastered: v.filterUnmastered === true,
      filterBuilding: v.filterBuilding === true,
      filterNotBuilding: v.filterNotBuilding === true,
      filterSyndicates: Array.isArray(v.filterSyndicates) && v.filterSyndicates.every((store) => typeof store === "string") ? v.filterSyndicates : [],
      filterRank,
      sortMode,
    };
  },
  encode: (f) => f,
};
