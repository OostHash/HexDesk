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
};

export type SyndicateStore = { name: string; items: SyndicateItem[] };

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
  tierOrder: readonly string[];
  /** Tiers the catalogue gets wrong, mapped to the real rank. */
  tierAliases?: Readonly<Record<string, string>>;
};

export const SYNDICATE_META: Readonly<Record<string, SyndicateMeta>> = {
  "Steel Meridian": {
    short: "Meridian",
    group: "main",
    tone: "syndicate-steel-meridian",
    tierOrder: ["Brave", "Valiant", "Defender", "Protector", "General"],
  },
  "Arbiters of Hexis": {
    short: "Arbiters",
    group: "main",
    tone: "syndicate-arbiters-of-hexis",
    tierOrder: ["Principled", "Authentic", "Lawful", "Crusader", "Maxim"],
  },
  "Cephalon Suda": {
    short: "Suda",
    group: "main",
    tone: "syndicate-cephalon-suda",
    tierOrder: ["Competent", "Intriguing", "Intelligent", "Wise", "Genius"],
  },
  "The Perrin Sequence": {
    short: "Perrin",
    group: "main",
    tone: "syndicate-the-perrin-sequence",
    tierOrder: ["Associate", "Senior Associate", "Executive", "Senior Executive", "Partner"],
  },
  "Red Veil": { short: "Red Veil", group: "main", tone: "syndicate-red-veil", tierOrder: ["Respected", "Honored", "Esteemed", "Revered", "Exalted"] },
  "New Loka": {
    short: "New Loka",
    group: "main",
    tone: "syndicate-new-loka",
    tierOrder: ["Humane", "Bountiful", "Benevolent", "Pure", "Flawless"],
    // Spellbound Harvest comes through as "Exalted" (Red Veil's rank 5 name).
    tierAliases: { Exalted: "Flawless" },
  },
  Ostron: {
    short: "Ostron",
    group: "openworld",
    tone: "syndicate-ostron",
    tierOrder: ["Neutral", "Offworlder", "Visitor", "Trusted", "Surah", "Kin"],
  },
  "Solaris United": {
    short: "Solaris",
    group: "openworld",
    tone: "syndicate-solaris-united",
    tierOrder: ["Neutral", "Outworlder", "Rapscallion", "Doer", "Cove", "Old Mate"],
  },
  Entrati: {
    short: "Entrati",
    group: "openworld",
    tone: "syndicate-entrati",
    tierOrder: ["Neutral", "Stranger", "Acquaintance", "Associate", "Friend", "Family"],
  },
  Necraloid: {
    short: "Necraloid",
    group: "openworld",
    tone: "syndicate-necraloid",
    tierOrder: ["Clearance Agnesis", "Clearance Modus", "Clearance Odima"],
  },
  "The Holdfasts": {
    short: "Holdfasts",
    group: "openworld",
    tone: "syndicate-the-holdfasts",
    tierOrder: ["Neutral", "Fallen", "Watcher", "Guardian", "Seraph", "Angel"],
  },
  "Kahl's Garrison": {
    short: "Garrison",
    group: "openworld",
    tone: "syndicate-kahl-s-garrison",
    tierOrder: ["Encampment", "Fort", "Settlement", "Home"],
  },
  Cavia: { short: "Cavia", group: "openworld", tone: "syndicate-cavia", tierOrder: [] },
  "Bio Lab": {
    short: "Bio",
    group: "lab",
    tone: "syndicate-bio-lab",
    tierOrder: ["Primary", "Secondary", "Melee", "Companions", "Resources", "Misc"],
  },
  "Chem Lab": { short: "Chem", group: "lab", tone: "syndicate-chem-lab", tierOrder: ["Primary", "Secondary", "Melee", "Resources", "Misc"] },
  "Energy Lab": {
    short: "Energy",
    group: "lab",
    tone: "syndicate-energy-lab",
    tierOrder: ["Primary", "Secondary", "Melee", "Companions", "Resources", "Misc"],
  },
  "Tenno Lab": {
    short: "Tenno",
    group: "lab",
    tone: "syndicate-tenno-lab",
    tierOrder: ["Warframes", "Archwing", "Parts", "Primary", "Secondary", "Melee", "Resources", "Misc", "Blueprints"],
  },
  "Orokin Lab": { short: "Orokin", group: "lab", tone: "syndicate-orokin-lab", tierOrder: ["Misc"] },
  "Ventkids Bash Lab": {
    short: "Ventkids",
    group: "lab",
    tone: "syndicate-ventkids-bash-lab",
    tierOrder: ["Warframes", "Parts", "Melee", "Blueprints", "Misc"],
  },
  "Dry Docks": { short: "Dry Dock", group: "lab", tone: "syndicate-dry-docks", tierOrder: ["Misc"] },
  "Dagath's Hollow": { short: "Dagath", group: "lab", tone: "syndicate-dagath-s-hollow", tierOrder: ["Warframes", "Parts", "Melee", "Blueprints"] },
  "The Quills": {
    short: "Quills",
    group: "other",
    tone: "syndicate-the-quills",
    tierOrder: ["Neutral", "Mote", "Observer", "Adherent", "Instrument", "Architect"],
  },
  "Vox Solaris": {
    short: "Vox Sol.",
    group: "other",
    tone: "syndicate-vox-solaris",
    tierOrder: ["Neutral", "Operative", "Agent", "Hand", "Instrument", "Shadow"],
  },
  Ventkids: {
    short: "Ventkids",
    group: "other",
    tone: "syndicate-ventkids",
    tierOrder: ["Neutral", "Glinty", "Whozit", "Proper Felon", "Primo", "Logical"],
  },
  "Cephalon Simaris": { short: "Simaris", group: "other", tone: "syndicate-cephalon-simaris", tierOrder: [] },
  Conclave: { short: "Conclave", group: "other", tone: "syndicate-conclave", tierOrder: ["Mistral", "Whirlwind", "Tempest", "Hurricane", "Typhoon"] },
  "Operational Supply": {
    short: "Op Supply",
    group: "other",
    tone: "syndicate-operational-supply",
    tierOrder: ["Neutral", "Collaborator", "Defender", "Champion"],
  },
};

export const syndicateGroup = (name: string): SyndicateGroup => SYNDICATE_META[name]?.group ?? "other";

export type TierGroup = { tier: string; merchant: string | null; rank: string; items: SyndicateItem[]; complete: number };

/**
 * Open-world stores sell per merchant: the tier reads "(Hok), Neutral".
 * Split into merchant and rank; other tiers have no merchant.
 */
export function splitTier(tier: string): { merchant: string | null; rank: string } {
  const m = /^\((.+?)\),\s*(.+)$/.exec(tier);
  return m ? { merchant: m[1] ?? null, rank: m[2] ?? tier } : { merchant: null, rank: tier };
}

/**
 * Items of one store grouped by tier in the syndicate's tier order (unknown
 * tiers after), sorted by name, filtered by search (name or category) and
 * optionally to items that are not complete.
 */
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

export function groupByTier(store: SyndicateStore, filter: { search: string; missingOnly: boolean }): TierGroup[] {
  const q = filter.search.trim().toLowerCase();
  const order = SYNDICATE_META[store.name]?.tierOrder ?? [];
  const aliases = SYNDICATE_META[store.name]?.tierAliases ?? {};
  const tierOf = (item: SyndicateItem) => aliases[item.tier] ?? item.tier;
  const groups = new Map<string, SyndicateItem[]>();
  for (const item of store.items) {
    if (filter.missingOnly && itemStatus(item) === "complete") continue;
    if (q && !item.name.toLowerCase().includes(q) && !item.category.toLowerCase().includes(q)) continue;
    const tier = tierOf(item);
    const list = groups.get(tier) ?? [];
    list.push(item);
    groups.set(tier, list);
  }
  // Merchants in store order; within a merchant, ranks in the syndicate's tier order (unknown ranks after).
  const merchants: Array<string | null> = [];
  for (const item of store.items) {
    const { merchant } = splitTier(tierOf(item));
    if (!merchants.includes(merchant)) merchants.push(merchant);
  }
  const rankIndex = (rank: string) => {
    const i = order.indexOf(rank);
    return i === -1 ? order.length : i;
  };
  const tiers = [...groups.keys()]
    .map((tier, seen) => ({ tier, seen, ...splitTier(tier) }))
    .sort((a, b) => merchants.indexOf(a.merchant) - merchants.indexOf(b.merchant) || rankIndex(a.rank) - rankIndex(b.rank) || a.seen - b.seen);
  return tiers.map(({ tier, merchant, rank }) => {
    const items = (groups.get(tier) ?? []).sort((a, b) => a.name.localeCompare(b.name));
    return { tier, merchant, rank, items, complete: items.filter((i) => itemStatus(i) === "complete").length };
  });
}

/**
 * In-game standing rank needed for a tier, for the R badge. Ranks lists that
 * start at Neutral count from 0; the main syndicates' lists start at rank 1.
 * Research labs sell by category, not rank: null, like unknown tiers.
 */
export function rankNumber(storeName: string, rank: string): number | null {
  const meta = SYNDICATE_META[storeName];
  if (!meta || meta.group === "lab") return null;
  const i = meta.tierOrder.indexOf(rank);
  if (i === -1) return null;
  return meta.tierOrder[0] === "Neutral" ? i : i + 1;
}

export function storeProgress(store: SyndicateStore): { complete: number; total: number } {
  return { complete: store.items.filter((i) => itemStatus(i) === "complete").length, total: store.items.length };
}
