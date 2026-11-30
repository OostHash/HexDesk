import type { Ownership } from "./completionist.ts";
import { decodeFields, isBool, listOf, oneOf, type PresetCodec } from "./filterPresets.ts";

/**
 * Relic logic, including the "Avg Plat" sort.
 */

// ── Catalogue ───────────────────────────────────────────────────────────────

/** Item from get_all_items. Optional fields are null when the catalogue has no value. */
export type CatalogItem = {
  unique_name: string;
  name: string;
  category: string;
  image_name?: string | null;
  vaulted?: boolean | null;
  ducats?: number | null;
  mastery_req?: number | null;
  max_level_cap?: number | null;
  /** Whether levelling the item counts towards mastery. */
  masterable?: boolean | null;
};

export type CatalogIndex = {
  byName: ReadonlyMap<string, CatalogItem>;
  /** Relics per refinement, keyed "meso v13 intact". */
  relics: ReadonlyMap<string, CatalogItem>;
};

export function buildCatalogIndex(items: readonly CatalogItem[]): CatalogIndex {
  const byName = new Map<string, CatalogItem>();
  const relics = new Map<string, CatalogItem>();
  for (const item of items) {
    const key = item.name.toLowerCase();
    byName.set(key, item);
    if (item.category === "Relics") relics.set(key, item);
  }
  return { byName, relics };
}

// ── Drop data ───────────────────────────────────────────────────────────────

export const RARITIES = ["Common", "Uncommon", "Rare"] as const;
export type Rarity = (typeof RARITIES)[number];

export const REFINEMENTS = ["intact", "exceptional", "flawless", "radiant"] as const;
export type Refinement = (typeof REFINEMENTS)[number];

export const REFINEMENT_LABEL: Readonly<Record<Refinement, string>> = {
  intact: "Intact",
  exceptional: "Exceptional",
  flawless: "Flawless",
  radiant: "Radiant",
};

/** Chance per reward of a rarity, per refinement. */
export const DROP_RATES: Readonly<Record<Refinement, Readonly<Record<Rarity, number>>>> = {
  intact: { Common: 0.2533, Uncommon: 0.11, Rare: 0.02 },
  exceptional: { Common: 0.2333, Uncommon: 0.13, Rare: 0.04 },
  flawless: { Common: 0.2, Uncommon: 0.17, Rare: 0.06 },
  radiant: { Common: 0.1667, Uncommon: 0.2, Rare: 0.1 },
};

export const ERAS = ["Lith", "Meso", "Neo", "Axi", "Requiem"] as const;

/** One relic reward, resolved to its catalogue item by the backend. */
export type DropReward = {
  uniqueName: string;
  /** The name the relic gives the reward ("2X Forma Blueprint"). */
  itemName: string;
  rarity: Rarity;
  ducats: number | null;
  /** The item's image, else its prime parent's. */
  imageName: string | null;
  /** For a blueprint: the unique name of what it crafts. */
  builds: string | null;
  /** The prime item the reward is a part of. */
  parent: string | null;
};

/** One relic from get_relics, rewards sorted Common → Rare. */
export type RelicDrop = {
  /** The Intact relic's unique name. */
  uniqueName: string;
  tier: string;
  relicName: string;
  fullName: string;
  vaulted: boolean | null;
  imageName: string | null;
  /** Unique name per refinement, in REFINEMENTS order; null where unknown. */
  refinements: ReadonlyArray<string | null>;
  rewards: DropReward[];
};

// ── Ownership ───────────────────────────────────────────────────────────────

const qtyOf = (uniqueName: string | null | undefined, own: Ownership) => (uniqueName ? (own.quantities[uniqueName] ?? 0) : 0);

export function refinementCounts(drop: RelicDrop, own: Ownership): Record<Refinement, number> & { total: number } {
  const counts = Object.fromEntries(REFINEMENTS.map((r, i) => [r, qtyOf(drop.refinements[i], own)])) as Record<Refinement, number>;
  return { ...counts, total: REFINEMENTS.reduce((sum, r) => sum + counts[r], 0) };
}

/** One relic that drops an item, with how many of that relic you own. */
export type RelicSource = {
  relic: RelicDrop;
  /** The item's rarity in this relic. */
  rarity: Rarity;
  owned: Record<Refinement, number> & { total: number };
  /** Null when the catalogue does not know the relic's vault status. */
  vaulted: boolean | null;
};

/**
 * Every relic that drops the item `uniqueName`: relics you own first, then
 * unvaulted before vaulted, then by name.
 */
export function relicSources(uniqueName: string, drops: readonly RelicDrop[], own: Ownership): RelicSource[] {
  const sources: RelicSource[] = [];
  for (const relic of drops) {
    const reward = relic.rewards.find((r) => r.uniqueName === uniqueName);
    if (!reward) continue;
    sources.push({ relic, rarity: reward.rarity, owned: refinementCounts(relic, own), vaulted: relic.vaulted });
  }
  return sources.sort(
    (a, b) =>
      Number(b.owned.total > 0) - Number(a.owned.total > 0) ||
      Number(a.vaulted === true) - Number(b.vaulted === true) ||
      a.relic.fullName.localeCompare(b.relic.fullName),
  );
}

/** "Burston Prime Barrel" → "Burston Prime". */
export function primeParent(name: string): string | null {
  const i = name.indexOf(" Prime");
  return i >= 0 ? name.slice(0, i + " Prime".length) : null;
}

export const isFormaOrKuva = (name: string) => name.includes("Forma") || name === "Kuva";

export type RewardState = { owned: boolean; complete: boolean };

/**
 * owned: the item (or, for a blueprint, what it crafts) is in the inventory.
 * complete: the parent prime item is owned or mastered (rank 30); Forma and
 * Kuva count as complete when ignoreFormaKuva is set.
 */
export function rewardState(reward: DropReward, own: Ownership, ignoreFormaKuva: boolean): RewardState {
  const owned = qtyOf(reward.uniqueName, own) > 0 || qtyOf(reward.builds, own) > 0;
  if (ignoreFormaKuva && isFormaOrKuva(reward.itemName)) return { owned, complete: true };
  const parent = reward.parent;
  const complete = parent ? qtyOf(parent, own) > 0 || (own.mastery[parent] ?? 0) >= 30 : false;
  return { owned, complete };
}

export function relicComplete(drop: RelicDrop, own: Ownership, ignoreFormaKuva: boolean): boolean {
  return (
    drop.rewards.length > 0 &&
    drop.rewards.every((r) => {
      const s = rewardState(r, own, ignoreFormaKuva);
      return s.owned || s.complete;
    })
  );
}

// ── Search ──────────────────────────────────────────────────────────────────

/** Comma-separated terms, OR. */
export function splitSearchTerms(value: string): string[] {
  return value
    .split(",")
    .map((t) => t.trim().toLowerCase())
    .filter(Boolean);
}

export function matchesTerms(terms: readonly string[], ...values: readonly string[]): boolean {
  return terms.length === 0 || terms.some((t) => values.some((v) => v.toLowerCase().includes(t)));
}

/** Terms long enough to highlight rewards (more than one character). */
export const highlightTerms = (terms: readonly string[]) => terms.filter((t) => t.length > 1);

// ── Prices ──────────────────────────────────────────────────────────────────

export type Metric = "plat" | "ducat";

const wfmNorm = (name: string) =>
  name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_|_$/g, "");

/** Platinum price by normalised item name, from WFM items and cached prices. */
export function buildPriceIndex(
  items: ReadonlyArray<{ item_name: string; url_name: string }>,
  prices: Readonly<Record<string, number | null>>,
): Map<string, number> {
  const out = new Map<string, number>();
  for (const item of items) {
    const price = prices[item.url_name];
    if (price !== null && price !== undefined) out.set(wfmNorm(item.item_name), price);
  }
  return out;
}

export function rewardValue(reward: DropReward, metric: Metric, prices: ReadonlyMap<string, number>): number {
  if (metric === "ducat") return reward.ducats ?? 0;
  return prices.get(wfmNorm(reward.itemName)) ?? 0;
}

/**
 * Expected value of one run. Solo: Σ chance × value. Squad of N: every
 * player draws; you pick the best of the N rewards (all nᴺ combinations).
 */
export function expectedValue(rewards: readonly DropReward[], refinement: Refinement, values: readonly number[], squad: number): number {
  const rates = DROP_RATES[refinement];
  const probs = rewards.map((r) => rates[r.rarity]);
  if (rewards.length === 0) return 0;
  if (squad <= 1) return probs.reduce((sum, p, i) => sum + p * (values[i] ?? 0), 0);
  let ev = 0;
  const walk = (player: number, prob: number, best: number) => {
    if (player === squad) {
      ev += prob * best;
      return;
    }
    probs.forEach((p, i) => {
      walk(player + 1, prob * p, Math.max(best, values[i] ?? 0));
    });
  };
  walk(0, 1, 0);
  return ev;
}

// ── Relics list ─────────────────────────────────────────────────────────────

export type RelicFilters = {
  search: string;
  eras: readonly string[];
  ownership: ReadonlyArray<"owned" | "notowned">;
  vault: ReadonlyArray<"vaulted" | "unvaulted">;
  completion: ReadonlyArray<"complete" | "incomplete">;
  ignoreFormaKuva: boolean;
  sort: "count" | "plat" | "ducats" | "az" | "za";
};

export const DEFAULT_RELIC_FILTERS: RelicFilters = {
  search: "",
  eras: [],
  ownership: [],
  vault: [],
  completion: [],
  ignoreFormaKuva: false,
  sort: "count",
};

export type RelicContext = { own: Ownership; prices: ReadonlyMap<string, number> };

/** One-or-none of a pair filters; both selected means no filter. */
const pick = <T>(selected: readonly T[], yes: T, matches: boolean) => selected.length !== 1 || (selected[0] === yes ? matches : !matches);

const avgIntact = (drop: RelicDrop, metric: Metric, ctx: RelicContext) =>
  drop.rewards.reduce((sum, r) => sum + rewardValue(r, metric, ctx.prices) * DROP_RATES.intact[r.rarity], 0);

export function filterRelics(drops: readonly RelicDrop[], f: RelicFilters, ctx: RelicContext): RelicDrop[] {
  const terms = splitSearchTerms(f.search);
  const total = (d: RelicDrop) => refinementCounts(d, ctx.own).total;
  const list = drops.filter(
    (d) =>
      d.relicName !== "" &&
      matchesTerms(terms, d.fullName, d.relicName, ...d.rewards.map((r) => r.itemName)) &&
      (f.eras.length === 0 || f.eras.includes(d.tier.toLowerCase())) &&
      pick(f.ownership, "owned", total(d) > 0) &&
      pick(f.vault, "vaulted", d.vaulted === true) &&
      pick(f.completion, "complete", relicComplete(d, ctx.own, f.ignoreFormaKuva)),
  );
  const byName = (a: RelicDrop, b: RelicDrop) => a.fullName.localeCompare(b.fullName);
  switch (f.sort) {
    case "count":
      return list.sort((a, b) => total(b) - total(a) || byName(a, b));
    case "ducats":
      return list.sort((a, b) => avgIntact(b, "ducat", ctx) - avgIntact(a, "ducat", ctx) || byName(a, b));
    case "plat":
      return list.sort((a, b) => avgIntact(b, "plat", ctx) - avgIntact(a, "plat", ctx) || byName(a, b));
    case "za":
      return list.sort((a, b) => byName(b, a));
    case "az":
      return list.sort(byName);
  }
}

// ── Planner ─────────────────────────────────────────────────────────────────

export type PlannerOptions = {
  metric: Metric;
  squad: 1 | 2 | 3 | 4;
  eras: readonly string[];
  vault: "all" | "vaulted" | "unvaulted";
  ownedOnly: boolean;
};

/** The planner's options with its table sort: what a Planner preset keeps. */
export type PlannerFilters = PlannerOptions & {
  /** The sorted column and its direction; null leaves the table unsorted. */
  sort: { id: string; desc: boolean } | null;
};

export const DEFAULT_PLANNER_FILTERS: PlannerFilters = {
  metric: "plat",
  squad: 1,
  eras: [],
  vault: "all",
  ownedOnly: true,
  sort: { id: "radiant", desc: true },
};

export const plannerPresetCodec: PresetCodec<PlannerFilters> = {
  module: "planner",
  decode: (v) =>
    decodeFields(v, DEFAULT_PLANNER_FILTERS, {
      metric: oneOf(["plat", "ducat"]),
      squad: oneOf([1, 2, 3, 4]),
      // The planner keeps eras in lower case.
      eras: listOf(oneOf(ERAS.map((era) => era.toLowerCase()))),
      vault: oneOf(["all", "vaulted", "unvaulted"]),
      ownedOnly: isBool,
      sort: (s) =>
        s === null ||
        (typeof s === "object" && typeof (s as { id?: unknown }).id === "string" && typeof (s as { desc?: unknown }).desc === "boolean"),
    }),
  encode: (f) => f,
};

export type PlannerRow = {
  drop: RelicDrop;
  values: number[];
  ev: Record<Refinement, number>;
  best: Refinement;
  owned: number;
  vaulted: boolean;
  /** Radiant minus Intact. */
  gain: number;
};

export function plannerRows(drops: readonly RelicDrop[], o: PlannerOptions, ctx: RelicContext): PlannerRow[] {
  return drops
    .filter((d) => {
      if (!d.relicName) return false;
      const vaulted = d.vaulted === true;
      if (o.ownedOnly && refinementCounts(d, ctx.own).total === 0) return false;
      if (o.eras.length > 0 && !o.eras.includes(d.tier.toLowerCase())) return false;
      if (o.vault === "vaulted" && !vaulted) return false;
      if (o.vault === "unvaulted" && vaulted) return false;
      return true;
    })
    .map((drop) => {
      const values = drop.rewards.map((r) => rewardValue(r, o.metric, ctx.prices));
      const ev = Object.fromEntries(REFINEMENTS.map((r) => [r, expectedValue(drop.rewards, r, values, o.squad)])) as Record<Refinement, number>;
      const best = REFINEMENTS.reduce<Refinement>((b, r) => (ev[r] > ev[b] ? r : b), "intact");
      return {
        drop,
        values,
        ev,
        best,
        owned: refinementCounts(drop, ctx.own).total,
        vaulted: drop.vaulted === true,
        gain: ev.radiant - ev.intact,
      };
    });
}

// ── Presets ─────────────────────────────────────────────────────────────────

const isStringList = (v: unknown, allowed: readonly string[]): v is string[] =>
  Array.isArray(v) && v.every((x) => typeof x === "string" && allowed.includes(x));

/** Stored with stable field names (tiers, sortMode) so saved presets keep working. */
export const relicPresetCodec: PresetCodec<RelicFilters> = {
  module: "relics",
  decode: (v) => {
    if (typeof v !== "object" || v === null) return null;
    const r = v as Record<string, unknown>;
    if (typeof r.search !== "string" || typeof r.ignoreFormaKuva !== "boolean") return null;
    if (!isStringList(r.tiers, ["lith", "meso", "neo", "axi", "requiem"])) return null;
    if (!isStringList(r.ownership, ["owned", "notowned"]) || !isStringList(r.vault, ["vaulted", "unvaulted"])) return null;
    if (!isStringList(r.completion, ["complete", "incomplete"])) return null;
    if (typeof r.sortMode !== "string" || !["count", "plat", "ducats", "az", "za"].includes(r.sortMode)) return null;
    return {
      search: r.search,
      eras: r.tiers,
      ownership: r.ownership as RelicFilters["ownership"],
      vault: r.vault as RelicFilters["vault"],
      completion: r.completion as RelicFilters["completion"],
      ignoreFormaKuva: r.ignoreFormaKuva,
      sort: r.sortMode as RelicFilters["sort"],
    };
  },
  encode: (f) => ({
    search: f.search,
    tiers: f.eras,
    ownership: f.ownership,
    vault: f.vault,
    completion: f.completion,
    sortMode: f.sort,
    ignoreFormaKuva: f.ignoreFormaKuva,
  }),
};
