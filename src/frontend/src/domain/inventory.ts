import type { PresetCodec } from "./filterPresets.ts";
import type { CatalogItem } from "./relics.ts";
import { matchesTerms, splitSearchTerms } from "./relics.ts";

/**
 * Inventory logic.
 * Filters keep a stable shape, so saved presets stay compatible.
 */

export const CATEGORIES: ReadonlyArray<{ id: string; label: string }> = [
  { id: "all", label: "All Owned" },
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
] as const;
export type SortMode = (typeof SORT_MODES)[number];

export type InventoryFilters = {
  category: string;
  search: string;
  filterOwned: boolean;
  filterRecent: boolean;
  filterPrime: boolean;
  filterVaulted: boolean;
  filterUnvaulted: boolean;
  filterTradeable: boolean;
  /** Mod ranks to show (any of them); empty shows every rank. */
  filterRank: readonly ModRankFilter[];
  sortMode: SortMode;
};

export type ModRankFilter = number | "unranked";

/** Rank filter with `rank` switched on or off, kept in a stable order (Unranked, then ascending). */
export const toggleRank = (current: readonly ModRankFilter[], rank: ModRankFilter): ModRankFilter[] => {
  const next = current.includes(rank) ? current.filter((r) => r !== rank) : [...current, rank];
  return next.sort((a, b) => (a === "unranked" ? -1 : b === "unranked" ? 1 : a - b));
};

export const DEFAULT_INVENTORY_FILTERS: InventoryFilters = {
  category: "all",
  search: "",
  filterOwned: false,
  filterRecent: false,
  filterPrime: false,
  filterVaulted: false,
  filterUnvaulted: false,
  filterTradeable: false,
  filterRank: [],
  sortMode: "qty-desc",
};

/** Ducats per platinum; null unless both are known and above zero. */
export const ducatsPerPlat = (ducats: number | null | undefined, plat: number | null | undefined): number | null =>
  ducats != null && plat != null && ducats > 0 && plat > 0 ? ducats / plat : null;

/** The ducat values prime parts have: common 15 and 25, uncommon 45 and 65, rare 100. */
export const DUCAT_TIERS = [15, 25, 45, 65, 100] as const;
export type DucatTier = (typeof DUCAT_TIERS)[number];

/** Per ducat value, the price from which a part is better sold than traded for ducats. */
export type SellFrom = Readonly<Record<DucatTier, number>>;

/**
 * Ten ducats per platinum, rounded up: a common rule of thumb among traders
 * for when Baro Ki'Teer beats warframe.market.
 */
export const DEFAULT_SELL_FROM: SellFrom = { 15: 2, 25: 3, 45: 5, 65: 7, 100: 10 };

export const SELL_FROM_RANGE = { min: 1, max: 999 } as const;

/** A price typed or stored for one ducat value: a whole number in range, else `fallback`. */
export function sellFromPrice(v: unknown, fallback: number): number {
  const n = typeof v === "number" ? v : typeof v === "string" && v.trim() !== "" ? Number(v) : NaN;
  if (!Number.isFinite(n)) return fallback;
  return Math.min(SELL_FROM_RANGE.max, Math.max(SELL_FROM_RANGE.min, Math.round(n)));
}

/** The stored `sellFrom` setting (ducat value → platinum), with defaults for what is missing or invalid. */
export function sellFromSetting(v: unknown): SellFrom {
  const stored = typeof v === "object" && v !== null && !Array.isArray(v) ? (v as Record<string, unknown>) : {};
  return Object.fromEntries(DUCAT_TIERS.map((t) => [t, sellFromPrice(stored[String(t)], DEFAULT_SELL_FROM[t])])) as Record<DucatTier, number>;
}

/** The price from which a part of this ducat value is better sold; the nearest tier for other values. */
export function sellFromFor(ducats: number, table: SellFrom): number {
  const tier = DUCAT_TIERS.reduce((best, t) => (Math.abs(t - ducats) < Math.abs(best - ducats) ? t : best));
  return table[tier];
}

export const needsPrices = (s: SortMode) => s.startsWith("plat") || s.startsWith("ducat-ratio");

/** Catalogue item with the fields only Inventory reads. */
export type InventoryCatalogItem = CatalogItem & { tradeable_wfm?: boolean | null };

/** Scanner mod counts: uniqueName → { total, by_rank }. */
export type ModCounts = Readonly<Record<string, { total: number; by_rank: Readonly<Record<string, number>> }>>;

/** One listed item with what the player owns of it, composed by the backend (get_item_summaries). */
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
};

export type InventoryRow = {
  item: ItemSummary;
  qty: number;
  plat: number | null;
  ducats: number | null;
  mastery: number;
};

export type InventoryContext = {
  items: readonly ItemSummary[];
  /** Market prices by unique name; null while loading or unavailable. */
  prices: ReadonlyMap<string, number> | null;
  /** uniqueName → last change (seconds). */
  lastChanged: Readonly<Record<string, number>>;
};

const isModLike = (category: string) => category === "Mods" || category === "Arcanes";

function tradeable(item: InventoryCatalogItem, plat: number | null): boolean {
  return item.tradeable_wfm ?? (plat !== null || (item.ducats ?? 0) > 0 || isModLike(item.category));
}

/** Sort used now: price sorts fall back to `fallback` until prices are ready. */
export function effectiveSort(f: InventoryFilters, pricesReady: boolean, fallback: SortMode): SortMode {
  return needsPrices(f.sortMode) && !pricesReady ? fallback : f.sortMode;
}

/**
 * The catalogue items the Items tab lists. Several items can share a display
 * name (a companion and the resource it is caught as, skin variants): every
 * one you own is listed, and of a name you own none of, only the first.
 */
export function listedItems(items: readonly ItemSummary[]): ItemSummary[] {
  const owned = (item: ItemSummary) => item.owned > 0;
  const ownedNames = new Set(items.filter(owned).map((i) => i.name.toLowerCase()));
  const seen = new Set<string>();
  return items.filter((item) => {
    const name = item.name.toLowerCase();
    if (ownedNames.has(name)) return owned(item);
    if (seen.has(name)) return false;
    seen.add(name);
    return true;
  });
}

export function visibleItems(f: InventoryFilters, ctx: InventoryContext, fallbackSort: SortMode = "qty-desc"): { rows: InventoryRow[] } {
  const terms = splitSearchTerms(f.search);
  const ready = ctx.prices !== null;
  const sort = effectiveSort(f, ready, fallbackSort);
  const rows: InventoryRow[] = [];
  for (const item of ctx.items) {
    if (item.name === "Blueprint") continue;
    if (f.category !== "all" && item.category !== f.category) continue;
    if (!matchesTerms(terms, item.name)) continue;
    const qty = item.owned;
    if (f.filterOwned && qty === 0) continue;
    if (f.filterRecent && ctx.lastChanged[item.unique_name] === undefined) continue;
    if (f.filterPrime && !item.name.includes("Prime") && (item.vaulted ?? null) === null) continue;
    if (f.filterVaulted && item.vaulted !== true) continue;
    if (f.filterUnvaulted && item.vaulted !== false) continue;
    const plat = ctx.prices?.get(item.unique_name) ?? null;
    const ducats = item.ducats ?? null;
    if (f.filterTradeable && !tradeable(item, plat)) continue;
    if (sort.startsWith("ducat-ratio")) {
      if (!(plat !== null && plat > 0 && ducats !== null && ducats > 0)) continue;
    } else if (sort.startsWith("plat")) {
      if (!(plat !== null && plat > 0)) continue;
    } else if (sort.startsWith("ducat") && !(ducats !== null && ducats > 0)) {
      continue;
    }
    if (f.filterRank.length > 0 && isModLike(item.category)) {
      const counts = item.copies;
      if (!counts) continue;
      if (!f.filterRank.some((r) => (counts.by_rank[r === "unranked" ? "0" : String(r)] ?? 0) > 0)) continue;
    }
    rows.push({ item, qty, plat, ducats, mastery: item.mastery });
  }
  const byName = (a: InventoryRow, b: InventoryRow) => a.item.name.localeCompare(b.item.name);
  const ratio = (r: InventoryRow) => ducatsPerPlat(r.ducats, r.plat) ?? 0;
  rows.sort((a, b) => {
    switch (sort) {
      case "plat-asc":
        return (a.plat ?? 0) - (b.plat ?? 0) || byName(a, b);
      case "plat-desc":
        return (b.plat ?? 0) - (a.plat ?? 0) || byName(a, b);
      case "ducat-asc":
        return (a.ducats ?? 0) - (b.ducats ?? 0) || byName(a, b);
      case "ducat-desc":
        return (b.ducats ?? 0) - (a.ducats ?? 0) || byName(a, b);
      case "ducat-ratio-asc":
        return ratio(a) - ratio(b) || byName(a, b);
      case "ducat-ratio-desc":
        return ratio(b) - ratio(a) || byName(a, b);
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

/** Owned and total per category; "all" counts everything. */
export function categoryCounts(items: readonly ItemSummary[]): { owned: Record<string, number>; total: Record<string, number> } {
  const owned: Record<string, number> = { all: 0 };
  const total: Record<string, number> = { all: items.length };
  for (const item of items) {
    total[item.category] = (total[item.category] ?? 0) + 1;
    if (item.owned > 0) {
      owned.all = (owned.all ?? 0) + 1;
      owned[item.category] = (owned[item.category] ?? 0) + 1;
    }
  }
  return { owned, total };
}

/** Ranks above 0 that any owned mod has, for the rank filter. */
export function availableRanks(items: readonly ItemSummary[]): number[] {
  const set = new Set<number>();
  for (const item of items)
    for (const [rank, count] of Object.entries(item.copies?.by_rank ?? {})) if (Number(rank) > 0 && count > 0) set.add(Number(rank));
  return [...set].sort((a, b) => a - b);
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

const WINDOW_SECONDS: Readonly<Record<"hour" | "day" | "week", number>> = { hour: 3600, day: 86_400, week: 604_800 };

/** Start of the window in unix seconds: changes at or after it count as recent. */
export function recentSince(window: RecentWindow, nowSec: number, appStartedAt: number): number {
  switch (window) {
    case "session":
      return appStartedAt;
    case "all":
      return 0;
    default:
      return nowSec - WINDOW_SECONDS[window];
  }
}

/**
 * Latest change time per item, counting only changes at or after `since`
 * (unix seconds). Items without such a change are not in the map, so the
 * "Changed recently" filter leaves them out.
 */
export function lastChangedMap(changes: readonly ChangeEntry[], since: number): Record<string, number> {
  const out: Record<string, number> = {};
  for (const c of changes) {
    if (c.timestamp >= since) out[c.unique_name] = Math.max(out[c.unique_name] ?? 0, c.timestamp);
  }
  return out;
}

/** Net change of one item since `since` (unix seconds), and how long ago it last changed; null without changes. */
export function recentDelta(
  changes: readonly ChangeEntry[],
  uniqueName: string,
  since: number,
  nowSec: number,
): { delta: number; minutesAgo: number } | null {
  const recent = changes.filter((c) => c.unique_name === uniqueName && c.timestamp >= since);
  const first = recent[0];
  if (!first) return null;
  // Whole-item entries carry the quantity change; per-rank entries (mods) only count when there are none.
  const whole = recent.filter((c) => c.rank === undefined || c.rank === null);
  const delta = (whole.length > 0 ? whole : recent).reduce((s, c) => s + c.delta, 0);
  const latest = Math.max(...recent.map((c) => c.timestamp));
  return { delta, minutesAgo: Math.max(0, Math.floor((nowSec - latest) / 60)) };
}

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
    if (typeof stored !== "string" || !([...SORT_MODES, "recent"] as readonly string[]).includes(stored)) return null;
    const sortMode: SortMode =
      v.filterPlat === true
        ? stored === "plat-asc"
          ? "plat-asc"
          : "plat-desc"
        : v.filterDucats === true
          ? stored === "ducat-asc"
            ? "ducat-asc"
            : "ducat-desc"
          : stored === "recent"
            ? "qty-desc"
            : (stored as SortMode);
    return {
      category: v.category,
      search: v.search,
      filterOwned: v.filterOwned === true,
      filterRecent: v.filterRecent === true,
      filterPrime: v.filterPrime === true,
      filterVaulted: v.filterVaulted === true,
      filterUnvaulted: v.filterUnvaulted === true,
      filterTradeable: v.filterTradeable === true,
      filterRank,
      sortMode,
    };
  },
  encode: (f) => f,
};
