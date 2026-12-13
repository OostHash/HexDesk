/**
 * Completionist logic: syndicate/lab item status.
 * Pure functions.
 */

import { decodeFields, isBool, isString, isStringOrNull, oneOf, type PresetCodec, type PresetSettings } from "./filterPresets.ts";
import { matchesConcept, selectionFromBooleans } from "./filterVocabulary.ts";
import type { CardRow } from "./items.ts";
import { matchSearch } from "./search.ts";

export type ShopAvailability = "permanent" | "rotating" | "event_only" | "unavailable" | "unknown";

export const SHOP_AVAILABILITY_LABEL: Readonly<Record<ShopAvailability, string>> = {
  permanent: "Permanent shop",
  rotating: "Rotating shop",
  event_only: "Event only",
  unavailable: "Unavailable",
  unknown: "Availability unverified",
};

export type SyndicateItem = {
  unique_name: string;
  name: string;
  category: string;
  tier: string;
  ducats?: number;
  owned: number;
  result_unique?: string;
  result_owned: number;
  /** Whether the player has it, from the backend's counts. */
  status: ItemStatus;
  /** The open-world merchant that sells it; null for other stores. */
  merchant: string | null;
  /** The standing rank or, in a research lab, the category: the tier without its merchant. */
  rank: string;
  /** Where the rank comes in the store's ranks, lowest first; null for an unknown rank. */
  rank_order: number | null;
  /** The in-game standing rank it needs; null in a research lab and for an unknown rank. */
  rank_number: number | null;
  /** The standing one purchase costs; null in a research lab and without a valid price. */
  standing: number | null;
  credits?: number | null;
  /** How many one purchase gives, such as 5 specters; 1 in a research lab. */
  quantity: number;
  /**
   * Whether your rank and standing allow buying it now; null when that is not
   * known: no standing for the store, no price, or an unknown rank.
   */
  can_buy: boolean | null;
};

export type SyndicateStore = {
  name: string;
  npc?: string | null;
  location?: string | null;
  availability?: ShopAvailability;
  items: SyndicateItem[];
  /** Items with the "complete" status. */
  complete: number;
  total: number;
  /** Progress per open-world merchant, in store order; empty for other stores. */
  merchants: Progress[];
  /**
   * Progress per rank, lowest first: entries without a merchant count the
   * whole store, an open-world store also has entries per merchant.
   */
  ranks: RankProgress[];
  /** Your standing with the syndicate; null for a research lab and before a scan read it. */
  standing: StoreStanding | null;
};

/** Your standing with the syndicate of a store, from the last memory scan that read it. */
export type StoreStanding = {
  /** Negative with a syndicate that opposes you. */
  standing: number;
  /** Negative below neutral. */
  rank: number;
  /** The rank's name, such as "Kin"; null below neutral and for a store without rank names. */
  rank_title: string | null;
  /** Standing you can still earn today; null without a daily limit or when no scan read it today. */
  daily_left: number | null;
  /** When the scan that read it was taken, in milliseconds since the Unix epoch. */
  read_at: number | null;
};

/** The rank as the sidebar shows it: "R3", or "-R2" below neutral, where the sign stands out more than in "R-2". */
export const rankLabel = (standing: Pick<StoreStanding, "rank">): string =>
  standing.rank < 0 ? `-R${String(-standing.rank)}` : `R${String(standing.rank)}`;

/** "Rank 3 · Trusted · 12,000 standing · 8,000 left today" for the line above a store's cards. */
export function standingSummary(standing: StoreStanding): string {
  const parts = [`Rank ${String(standing.rank)}`];
  if (standing.rank_title) parts.push(standing.rank_title);
  parts.push(`${standing.standing.toLocaleString("en-US")} standing`);
  if (standing.daily_left !== null) parts.push(`${standing.daily_left.toLocaleString("en-US")} left today`);
  return parts.join(" · ");
}

/** Complete and total items under one merchant. */
export type Progress = { key: string; complete: number; total: number };

/** Complete and total items of one rank, for one merchant or (null) the whole store. */
export type RankProgress = {
  merchant: string | null;
  rank: string;
  /** The in-game standing rank it needs; null in a research lab and for an unknown rank. */
  rank_number: number | null;
  complete: number;
  total: number;
};

// ── Syndicates ──────────────────────────────────────────────────────────────

export type ItemStatus = "complete" | "blueprint" | "subsumed" | "none";

export const ITEM_STATUS_LABEL: Readonly<Record<ItemStatus, string>> = {
  complete: "Complete",
  blueprint: "Blueprint",
  subsumed: "Helminth",
  none: "Missing",
};

/**
 * Blueprints count as complete when the crafted result is owned (or was
 * consumed by the Helminth); anything else when it is owned itself. The
 * backend works it out (`src/backend/crates/data/src/holdings.rs`).
 */
export const itemStatus = (item: SyndicateItem): ItemStatus => item.status;

export type SyndicateGroup = "main" | "openworld" | "other" | "lab";

export const SYNDICATE_GROUPS: ReadonlyArray<{ id: SyndicateGroup; label: string }> = [
  { id: "main", label: "Main Syndicates" },
  { id: "openworld", label: "Open World" },
  { id: "other", label: "Other" },
  { id: "lab", label: "Research Labs" },
];

/** The Inventory tabs with stores: syndicates sell for standing, dojo research labs for clan research. */
export type StoreTab = "syndicates" | "labs";

/** The groups each store tab shows, in sidebar order. */
export const STORE_TAB_GROUPS: Readonly<Record<StoreTab, readonly SyndicateGroup[]>> = {
  syndicates: ["main", "openworld", "other"],
  labs: ["lab"],
};

export type SyndicateMeta = {
  group: SyndicateGroup;
  /** Domain colour name (theme/domain.ts), used as --hex-tone. */
  tone: string;
};

export const SYNDICATE_META: Readonly<Record<string, SyndicateMeta>> = {
  "Steel Meridian": {
    group: "main",
    tone: "syndicate-steel-meridian",
  },
  "Arbiters of Hexis": {
    group: "main",
    tone: "syndicate-arbiters-of-hexis",
  },
  "Cephalon Suda": {
    group: "main",
    tone: "syndicate-cephalon-suda",
  },
  "The Perrin Sequence": {
    group: "main",
    tone: "syndicate-the-perrin-sequence",
  },
  "Red Veil": { group: "main", tone: "syndicate-red-veil" },
  "New Loka": {
    group: "main",
    tone: "syndicate-new-loka",
  },
  Ostron: {
    group: "openworld",
    tone: "syndicate-ostron",
  },
  "Solaris United": {
    group: "openworld",
    tone: "syndicate-solaris-united",
  },
  Entrati: {
    group: "openworld",
    tone: "syndicate-entrati",
  },
  Necraloid: {
    group: "openworld",
    tone: "syndicate-necraloid",
  },
  "The Holdfasts": {
    group: "openworld",
    tone: "syndicate-the-holdfasts",
  },
  "Kahl's Garrison": {
    group: "openworld",
    tone: "syndicate-kahl-s-garrison",
  },
  Cavia: { group: "openworld", tone: "syndicate-cavia" },
  "The Hex": { group: "openworld", tone: "syndicate-ventkids" },
  "Bio Lab": {
    group: "lab",
    tone: "syndicate-bio-lab",
  },
  "Chem Lab": { group: "lab", tone: "syndicate-chem-lab" },
  "Energy Lab": {
    group: "lab",
    tone: "syndicate-energy-lab",
  },
  "Tenno Lab": {
    group: "lab",
    tone: "syndicate-tenno-lab",
  },
  "Orokin Lab": { group: "lab", tone: "syndicate-orokin-lab" },
  "Ventkids Bash Lab": {
    group: "lab",
    tone: "syndicate-ventkids-bash-lab",
  },
  "Dry Docks": { group: "lab", tone: "syndicate-dry-docks" },
  "Dagath's Hollow": { group: "lab", tone: "syndicate-dagath-s-hollow" },
  "The Quills": {
    group: "other",
    tone: "syndicate-the-quills",
  },
  "Vox Solaris": {
    group: "other",
    tone: "syndicate-vox-solaris",
  },
  Ventkids: {
    group: "other",
    tone: "syndicate-ventkids",
  },
  "Cephalon Simaris": { group: "other", tone: "syndicate-cephalon-simaris" },
  Conclave: { group: "other", tone: "syndicate-conclave" },
  "Operational Supply": {
    group: "other",
    tone: "syndicate-operational-supply",
  },
};

export const syndicateGroup = (name: string): SyndicateGroup => SYNDICATE_META[name]?.group ?? "other";

/**
 * The price rows of a store card: "25,000", or "2,500 for 5" for a bundle; none without a price. `creditsName` is
 * the name Credits are shown under.
 */
export function standingRows(item: Pick<SyndicateItem, "standing" | "credits" | "quantity">, creditsName: string): CardRow[] {
  const bundle = item.quantity > 1 ? ` for ${String(item.quantity)}` : "";
  const rows: CardRow[] = [];
  if (item.standing !== null) rows.push({ label: "Standing", value: item.standing.toLocaleString("en-US") + bundle });
  if (item.credits != null) rows.push({ label: creditsName, value: item.credits.toLocaleString("en-US") + bundle });
  return rows;
}

/** The items of one tier (merchant and rank) that the current search and Missing only leave. */
export type TierGroup = {
  tier: string;
  merchant: string | null;
  rank: string;
  /** Where the rank comes in the store's ranks; null for an unknown rank. */
  rankOrder: number | null;
  /** The standing rank it needs, for the R badge; null when there is none. */
  rankNumber: number | null;
  items: SyndicateItem[];
};

/** What the Syndicates and Labs tabs filter on. */
export type SyndicateFilters = {
  /** The open store; null opens the tab's first. */
  syndicate: string | null;
  merchant: string | null;
  rank: string | null;
  /** The item category, such as "Mods" or "Primary"; null for every category. */
  category: string | null;
  search: string;
  /** The card order; "default" keeps the store's merchant and rank order. */
  sort: SyndicateSort;
  owned: boolean;
  notOwned: boolean;
  complete: boolean;
  incomplete: boolean;
  tradeable: boolean;
  notTradeable: boolean;
  /** Only items your rank and standing allow buying now. */
  canBuyOnly: boolean;
};

export const SYNDICATE_SORTS = ["default", "name", "owned", "standing"] as const;
export type SyndicateSort = (typeof SYNDICATE_SORTS)[number];

export const DEFAULT_SYNDICATE_FILTERS: SyndicateFilters = {
  syndicate: null,
  merchant: null,
  rank: null,
  category: null,
  search: "",
  sort: "default",
  owned: false,
  notOwned: false,
  complete: false,
  incomplete: false,
  tradeable: false,
  notTradeable: false,
  canBuyOnly: false,
};

/** Syndicates and Labs filters as stored in a preset; null when they do not fit. */
export const decodeStoreFilters = (v: unknown) => {
  const decoded = decodeFields(v, DEFAULT_SYNDICATE_FILTERS, {
    syndicate: isStringOrNull,
    merchant: isStringOrNull,
    rank: isStringOrNull,
    category: isStringOrNull,
    search: isString,
    sort: oneOf(SYNDICATE_SORTS),
    owned: isBool,
    notOwned: isBool,
    complete: isBool,
    incomplete: isBool,
    tradeable: isBool,
    notTradeable: isBool,
    canBuyOnly: isBool,
  });
  if (!decoded) return null;
  if (typeof v === "object" && v !== null && (v as Record<string, unknown>).missingOnly === true) decoded.incomplete = true;
  return decoded;
};

export const syndicatePresetCodec: PresetCodec<SyndicateFilters> = { module: "syndicates", decode: decodeStoreFilters, encode: (f) => f };

/** Labs presets store the lab's research category in the tier's rank field. */
export const labPresetCodec: PresetCodec<SyndicateFilters> = { module: "labs", decode: decodeStoreFilters, encode: (f) => f };

/**
 * Presets whose store is a research lab belong to Labs, also when they are
 * stored under `syndicates`: Syndicates and Labs share one filter format.
 */
export function withLabPresets(settings: PresetSettings): PresetSettings {
  const isLab = (filters: unknown) => {
    const store = decodeStoreFilters(filters)?.syndicate;
    return typeof store === "string" && syndicateGroup(store) === "lab";
  };
  return {
    ...settings,
    presets: settings.presets.map((p) => (p.module === "syndicates" && isLab(p.filters) ? { ...p, module: "labs" } : p)),
  };
}

/**
 * Items of one store grouped by tier: merchants in store order, ranks in the
 * store's order as the backend gives it (unknown ranks after), sorted by
 * name, filtered by category, search (name or category) and optionally to
 * items that are not complete or that can be bought now.
 */
export function groupByTier(
  store: Pick<SyndicateStore, "name" | "items">,
  filter: Pick<SyndicateFilters, "category" | "search" | "owned" | "notOwned" | "complete" | "incomplete" | "tradeable" | "notTradeable"> & {
    canBuyOnly?: boolean;
    tradeableOf?: (item: SyndicateItem) => boolean | null;
  },
): TierGroup[] {
  const groups = new Map<string, SyndicateItem[]>();
  for (const item of store.items) {
    if (filter.category !== null && item.category !== filter.category) continue;
    if (!matchesConcept(selectionFromBooleans(filter.owned, filter.notOwned), item.owned > 0)) continue;
    if (!matchesConcept(selectionFromBooleans(filter.complete, filter.incomplete), itemStatus(item) === "complete")) continue;
    if (!matchesConcept(selectionFromBooleans(filter.tradeable, filter.notTradeable), filter.tradeableOf?.(item) ?? null)) continue;
    if (filter.canBuyOnly && item.can_buy !== true) continue;
    if (!storeItemSearchMatch(store.name, item, filter.search).matched) continue;
    const list = groups.get(item.tier) ?? [];
    list.push(item);
    groups.set(item.tier, list);
  }
  const merchants: Array<string | null> = [];
  for (const item of store.items) if (!merchants.includes(item.merchant)) merchants.push(item.merchant);
  const orderOf = (order: number | null) => order ?? Number.MAX_SAFE_INTEGER;
  return [...groups.entries()]
    .map(([tier, items], seen) => {
      const [first] = items;
      return {
        tier,
        seen,
        items,
        merchant: first?.merchant ?? null,
        rank: first?.rank ?? tier,
        rankOrder: first?.rank_order ?? null,
        rankNumber: first?.rank_number ?? null,
      };
    })
    .sort((a, b) => merchants.indexOf(a.merchant) - merchants.indexOf(b.merchant) || orderOf(a.rankOrder) - orderOf(b.rankOrder) || a.seen - b.seen)
    .map(({ tier, items, merchant, rank, rankOrder, rankNumber }) => {
      const sorted = items.sort((a, b) => a.name.localeCompare(b.name));
      return { tier, merchant, rank, rankOrder, rankNumber, items: sorted };
    });
}

export const storeItemSearchMatch = (store: string, item: SyndicateItem, search: string) =>
  matchSearch(search, [
    { label: "Name", values: [item.name], primary: true },
    { label: "Category", values: [item.category] },
    { label: "Syndicate", values: [store] },
    { label: "Merchant", values: item.merchant ? [item.merchant] : [] },
    { label: "Standing rank", values: item.rank ? [item.rank] : [] },
  ]);

/**
 * Orders store offers the way the Sort select asks. "default" keeps the order
 * the caller built (merchant, rank and name); the other sorts compare the
 * cards and fall back to the name so equal values stay in a stable order.
 */
export function sortStoreOffers<T extends { item: SyndicateItem; tier: TierGroup }>(
  entries: readonly T[],
  sort: SyndicateSort,
  ownedOf: (item: SyndicateItem) => number = (item) => item.owned,
): T[] {
  if (sort === "default") return [...entries];
  const byName = (a: T, b: T) => a.item.name.localeCompare(b.item.name);
  return [...entries].sort((a, b) => {
    if (sort === "name") return byName(a, b);
    if (sort === "owned") return ownedOf(b.item) - ownedOf(a.item) || byName(a, b);
    return (a.item.standing ?? Number.MAX_SAFE_INTEGER) - (b.item.standing ?? Number.MAX_SAFE_INTEGER) || byName(a, b);
  });
}
