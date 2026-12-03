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

/** Chance per reward of a rarity, per refinement (get_drop_rates). */
export type DropRates = Readonly<Record<Refinement, Readonly<Record<Rarity, number>>>>;

export const ERAS = ["Lith", "Meso", "Neo", "Axi", "Requiem"] as const;

/** One relic reward, resolved to its catalogue item by the backend. */
export type DropReward = {
  uniqueName: string;
  /** The name the relic gives the reward ("2X Forma Blueprint"). */
  itemName: string;
  rarity: Rarity;
  ducats: number | null;
  /** For a blueprint: the unique name of what it crafts. */
  builds: string | null;
  /** The prime item the reward is a part of. */
  parent: string | null;
  /** The reward, or what it builds, is owned. */
  owned: boolean;
  /** The prime it is a part of is owned or mastered. */
  parentComplete: boolean;
  /** The prime is done, or the reward is Forma or Kuva. */
  completeIgnoringFormaKuva: boolean;
};

/** One relic from get_relics, rewards sorted Common → Rare. */
export type RelicDrop = {
  /** The Intact relic's unique name. */
  uniqueName: string;
  tier: string;
  relicName: string;
  fullName: string;
  vaulted: boolean | null;
  /** Unique name per refinement, in REFINEMENTS order; null where unknown. */
  refinements: ReadonlyArray<string | null>;
  rewards: DropReward[];
  /** Relics owned per refinement. */
  owned: RelicOwned;
  /** Every reward is owned or its prime is done. */
  complete: boolean;
  /** The same, with Forma and Kuva counted as done. */
  completeIgnoringFormaKuva: boolean;
};

/** Relics owned per refinement, and in all. */
export type RelicOwned = Record<Refinement, number> & { total: number };

// ── Ownership ───────────────────────────────────────────────────────────────

/** One relic that drops an item, with how many of that relic you own. */
export type RelicSource = {
  relic: RelicDrop;
  /** The item's rarity in this relic. */
  rarity: Rarity;
  owned: RelicOwned;
  /** Null when the catalogue does not know the relic's vault status. */
  vaulted: boolean | null;
};

/**
 * Every relic that drops the item `uniqueName`: relics you own first, then
 * unvaulted before vaulted, then by name.
 */
export function relicSources(uniqueName: string, drops: readonly RelicDrop[]): RelicSource[] {
  const sources: RelicSource[] = [];
  for (const relic of drops) {
    const reward = relic.rewards.find((r) => r.uniqueName === uniqueName);
    if (!reward) continue;
    sources.push({ relic, rarity: reward.rarity, owned: relic.owned, vaulted: relic.vaulted });
  }
  return sources.sort(
    (a, b) =>
      Number(b.owned.total > 0) - Number(a.owned.total > 0) ||
      Number(a.vaulted === true) - Number(b.vaulted === true) ||
      a.relic.fullName.localeCompare(b.relic.fullName),
  );
}

/** Whether a reward counts as done: its prime is done, or with `ignoreFormaKuva` it is Forma or Kuva. */
export const rewardDone = (reward: DropReward, ignoreFormaKuva: boolean) =>
  ignoreFormaKuva ? reward.completeIgnoringFormaKuva : reward.parentComplete;

/** Whether every reward of a relic is owned or done. */
export const relicDone = (drop: RelicDrop, ignoreFormaKuva: boolean) => (ignoreFormaKuva ? drop.completeIgnoringFormaKuva : drop.complete);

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

/** A value per refinement. */
export type Refined = Record<Refinement, number>;

/** What one run is worth with a squad of a given size. */
export type SquadValue = { ev: Refined; best: Refinement; gain: number };

/** A relic's value in one currency (get_relic_values). */
export type MetricValue = {
  /** What each reward is worth, in the relic's reward order. */
  rewards: number[];
  /** Expected value of one Intact run alone. */
  intact_average: number;
  /** Per squad size, 1 to 4. */
  squads: [SquadValue, SquadValue, SquadValue, SquadValue];
};

export type RelicValue = Record<Metric, MetricValue>;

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

/** What every relic is worth, by the Intact relic's unique name. */
export type RelicContext = { values: ReadonlyMap<string, RelicValue> };

/** One-or-none of a pair filters; both selected means no filter. */
const pick = <T>(selected: readonly T[], yes: T, matches: boolean) => selected.length !== 1 || (selected[0] === yes ? matches : !matches);

const avgIntact = (drop: RelicDrop, metric: Metric, ctx: RelicContext) => ctx.values.get(drop.uniqueName)?.[metric].intact_average ?? 0;

export function filterRelics(drops: readonly RelicDrop[], f: RelicFilters, ctx: RelicContext): RelicDrop[] {
  const terms = splitSearchTerms(f.search);
  const total = (d: RelicDrop) => d.owned.total;
  const list = drops.filter(
    (d) =>
      d.relicName !== "" &&
      matchesTerms(terms, d.fullName, d.relicName, ...d.rewards.map((r) => r.itemName)) &&
      (f.eras.length === 0 || f.eras.includes(d.tier.toLowerCase())) &&
      pick(f.ownership, "owned", total(d) > 0) &&
      pick(f.vault, "vaulted", d.vaulted === true) &&
      pick(f.completion, "complete", relicDone(d, f.ignoreFormaKuva)),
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

const NO_SQUAD_VALUE: SquadValue = { ev: { intact: 0, exceptional: 0, flawless: 0, radiant: 0 }, best: "intact", gain: 0 };

export function plannerRows(drops: readonly RelicDrop[], o: PlannerOptions, ctx: RelicContext): PlannerRow[] {
  return drops
    .filter((d) => {
      if (!d.relicName) return false;
      const vaulted = d.vaulted === true;
      if (o.ownedOnly && d.owned.total === 0) return false;
      if (o.eras.length > 0 && !o.eras.includes(d.tier.toLowerCase())) return false;
      if (o.vault === "vaulted" && !vaulted) return false;
      if (o.vault === "unvaulted" && vaulted) return false;
      return true;
    })
    .map((drop) => {
      const value = ctx.values.get(drop.uniqueName)?.[o.metric];
      const squad = value?.squads[o.squad - 1] ?? NO_SQUAD_VALUE;
      return {
        drop,
        values: value?.rewards ?? drop.rewards.map(() => 0),
        ev: squad.ev,
        best: squad.best,
        owned: drop.owned.total,
        vaulted: drop.vaulted === true,
        gain: squad.gain,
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
