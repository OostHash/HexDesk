/**
 * Completionist logic: syndicate/lab item status.
 * Pure functions.
 */

import { decodeFields, isBool, isString, isStringOrNull, type PresetCodec } from "./filterPresets.ts";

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
};

export type SyndicateStore = {
  name: string;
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
};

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

export type SyndicateMeta = {
  short: string;
  group: SyndicateGroup;
  /** Domain colour name (theme/domain.ts), used as --hex-tone. */
  tone: string;
};

export const SYNDICATE_META: Readonly<Record<string, SyndicateMeta>> = {
  "Steel Meridian": {
    short: "Meridian",
    group: "main",
    tone: "syndicate-steel-meridian",
  },
  "Arbiters of Hexis": {
    short: "Arbiters",
    group: "main",
    tone: "syndicate-arbiters-of-hexis",
  },
  "Cephalon Suda": {
    short: "Suda",
    group: "main",
    tone: "syndicate-cephalon-suda",
  },
  "The Perrin Sequence": {
    short: "Perrin",
    group: "main",
    tone: "syndicate-the-perrin-sequence",
  },
  "Red Veil": { short: "Red Veil", group: "main", tone: "syndicate-red-veil" },
  "New Loka": {
    short: "New Loka",
    group: "main",
    tone: "syndicate-new-loka",
  },
  Ostron: {
    short: "Ostron",
    group: "openworld",
    tone: "syndicate-ostron",
  },
  "Solaris United": {
    short: "Solaris",
    group: "openworld",
    tone: "syndicate-solaris-united",
  },
  Entrati: {
    short: "Entrati",
    group: "openworld",
    tone: "syndicate-entrati",
  },
  Necraloid: {
    short: "Necraloid",
    group: "openworld",
    tone: "syndicate-necraloid",
  },
  "The Holdfasts": {
    short: "Holdfasts",
    group: "openworld",
    tone: "syndicate-the-holdfasts",
  },
  "Kahl's Garrison": {
    short: "Garrison",
    group: "openworld",
    tone: "syndicate-kahl-s-garrison",
  },
  Cavia: { short: "Cavia", group: "openworld", tone: "syndicate-cavia" },
  "Bio Lab": {
    short: "Bio",
    group: "lab",
    tone: "syndicate-bio-lab",
  },
  "Chem Lab": { short: "Chem", group: "lab", tone: "syndicate-chem-lab" },
  "Energy Lab": {
    short: "Energy",
    group: "lab",
    tone: "syndicate-energy-lab",
  },
  "Tenno Lab": {
    short: "Tenno",
    group: "lab",
    tone: "syndicate-tenno-lab",
  },
  "Orokin Lab": { short: "Orokin", group: "lab", tone: "syndicate-orokin-lab" },
  "Ventkids Bash Lab": {
    short: "Ventkids",
    group: "lab",
    tone: "syndicate-ventkids-bash-lab",
  },
  "Dry Docks": { short: "Dry Dock", group: "lab", tone: "syndicate-dry-docks" },
  "Dagath's Hollow": { short: "Dagath", group: "lab", tone: "syndicate-dagath-s-hollow" },
  "The Quills": {
    short: "Quills",
    group: "other",
    tone: "syndicate-the-quills",
  },
  "Vox Solaris": {
    short: "Vox Sol.",
    group: "other",
    tone: "syndicate-vox-solaris",
  },
  Ventkids: {
    short: "Ventkids",
    group: "other",
    tone: "syndicate-ventkids",
  },
  "Cephalon Simaris": { short: "Simaris", group: "other", tone: "syndicate-cephalon-simaris" },
  Conclave: { short: "Conclave", group: "other", tone: "syndicate-conclave" },
  "Operational Supply": {
    short: "Op Supply",
    group: "other",
    tone: "syndicate-operational-supply",
  },
};

export const syndicateGroup = (name: string): SyndicateGroup => SYNDICATE_META[name]?.group ?? "other";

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

/** What Foundry → Syndicates filters on: the open syndicate and its pills, search and Missing only. */
export type SyndicateFilters = {
  /** The syndicate tab; null opens the group's first. */
  syndicate: string | null;
  merchant: string | null;
  rank: string | null;
  search: string;
  missingOnly: boolean;
};

export const DEFAULT_SYNDICATE_FILTERS: SyndicateFilters = { syndicate: null, merchant: null, rank: null, search: "", missingOnly: false };

export const syndicatePresetCodec: PresetCodec<SyndicateFilters> = {
  module: "syndicates",
  decode: (v) =>
    decodeFields(v, DEFAULT_SYNDICATE_FILTERS, {
      syndicate: isStringOrNull,
      merchant: isStringOrNull,
      rank: isStringOrNull,
      search: isString,
      missingOnly: isBool,
    }),
  encode: (f) => f,
};

/**
 * Items of one store grouped by tier: merchants in store order, ranks in the
 * store's order as the backend gives it (unknown ranks after), sorted by
 * name, filtered by search (name or category) and optionally to items that
 * are not complete.
 */
export function groupByTier(store: Pick<SyndicateStore, "name" | "items">, filter: { search: string; missingOnly: boolean }): TierGroup[] {
  const q = filter.search.trim().toLowerCase();
  const groups = new Map<string, SyndicateItem[]>();
  for (const item of store.items) {
    if (filter.missingOnly && itemStatus(item) === "complete") continue;
    if (q && !item.name.toLowerCase().includes(q) && !item.category.toLowerCase().includes(q)) continue;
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
