import { describe, expect, it } from "vitest";
import {
  DEFAULT_RELIC_FILTERS,
  filterRelics,
  plannerRows,
  relicDone,
  relicSources,
  rewardDone,
  splitSearchTerms,
  type DropReward,
  type MetricValue,
  type Rarity,
  type RelicContext,
  type RelicDrop,
  type RelicOwned,
  type RelicValue,
} from "../../src/domain/relics.ts";

const reward = (uniqueName: string, itemName: string, rarity: Rarity, extra: Partial<DropReward> = {}): DropReward => ({
  uniqueName,
  itemName,
  rarity,
  ducats: null,

  builds: null,
  parent: null,
  owned: false,
  parentComplete: false,
  completeIgnoringFormaKuva: false,
  ...extra,
});

const NONE: RelicOwned = { intact: 0, exceptional: 0, flawless: 0, radiant: 0, total: 0 };
/** The relic with the refinements the player owns, as get_relics gives it. */
const owning = (drop: RelicDrop, counts: Partial<RelicOwned>): RelicDrop => {
  const owned = { ...NONE, ...counts };
  return { ...drop, owned: { ...owned, total: owned.intact + owned.exceptional + owned.flawless + owned.radiant } };
};

const relicOf = (tier: string, relicName: string, vaulted: boolean, rewards: DropReward[]): RelicDrop => ({
  uniqueName: `/r/${tier}${relicName}i`,
  tier,
  relicName,
  fullName: `${tier} ${relicName}`,
  vaulted,

  refinements: [`/r/${tier}${relicName}i`, null, null, `/r/${tier}${relicName}r`],
  rewards,
  owned: NONE,
  complete: false,
  completeIgnoringFormaKuva: false,
});

/** A relic's value as get_relic_values gives it, with the same numbers for every squad size. */
const metric = (
  intactAverage: number,
  ev: Partial<MetricValue["squads"][number]["ev"]> = {},
  best: MetricValue["squads"][number]["best"] = "intact",
): MetricValue => {
  const squad = { ev: { intact: 0, exceptional: 0, flawless: 0, radiant: 0, ...ev }, best, gain: (ev.radiant ?? 0) - (ev.intact ?? 0) };
  return { rewards: [], intact_average: intactAverage, squads: [squad, squad, squad, squad] };
};
const valued = (values: Record<string, RelicValue>): RelicContext => ({ values: new Map(Object.entries(values)) });

const lith = relicOf("Lith", "A1", true, [
  reward("/w/forma", "Forma Blueprint", "Common", { builds: "/w/formaBuilt" }),
  reward("/w/stock", "Burston Prime Stock", "Uncommon", { ducats: 15, parent: "/w/burston" }),
  reward("/w/bp", "Burston Prime Barrel", "Rare", { ducats: 45, parent: "/w/burston" }),
]);
const meso = relicOf("Meso", "B2", false, [reward("/w/ash", "Ash Prime Systems Blueprint", "Uncommon", { ducats: 100, parent: "/w/ashPrime" })]);
const drops = [lith, meso];

describe("ownership", () => {
  it("lists the relics that drop an item, owned and unvaulted first", () => {
    const neo = { ...lith, tier: "Neo", relicName: "C3", fullName: "Neo C3", vaulted: false, refinements: ["/r/NeoC3i", null, null, null] };
    const withNeo = [...drops, neo];
    const sources = relicSources("/w/bp", [owning(lith, { radiant: 1 }), meso, neo]);
    expect(sources.map((s) => [s.relic.fullName, s.rarity, s.owned.total, s.vaulted])).toEqual([
      ["Lith A1", "Rare", 1, true],
      ["Neo C3", "Rare", 0, false],
    ]);
    expect(relicSources("/w/bp", withNeo).map((s) => s.relic.fullName)).toEqual(["Neo C3", "Lith A1"]);
    expect(relicSources("/nothing", drops)).toEqual([]);
  });

  it("reads complete from the backend, with or without Forma and Kuva", () => {
    const barrel = reward("/w/bp", "Burston Prime Barrel", "Rare", { completeIgnoringFormaKuva: true });
    expect(rewardDone(barrel, false)).toBe(false);
    expect(rewardDone(barrel, true)).toBe(true);
    const done = { ...lith, completeIgnoringFormaKuva: true };
    expect(relicDone(done, false)).toBe(false);
    expect(relicDone(done, true)).toBe(true);
  });
});

describe("filters and sorting", () => {
  const ctx = valued({
    [lith.uniqueName]: { plat: metric(1), ducat: metric(4) },
    [meso.uniqueName]: { plat: metric(0), ducat: metric(11) },
  });
  const drops = [lith, owning(meso, { intact: 1 })];

  it("searches relic and reward names, comma-separated OR", () => {
    expect(splitSearchTerms(" ash , barrel ")).toEqual(["ash", "barrel"]);
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, search: "ash" }, ctx).map((d) => d.fullName)).toEqual(["Meso B2"]);
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, search: "ash, barrel" }, ctx)).toHaveLength(2);
  });

  it("treats both options of a pair as no filter", () => {
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, vault: ["vaulted"] }, ctx).map((d) => d.fullName)).toEqual(["Lith A1"]);
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, vault: ["vaulted", "unvaulted"] }, ctx)).toHaveLength(2);
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, ownership: ["owned"] }, ctx).map((d) => d.fullName)).toEqual(["Meso B2"]);
  });

  it("sorts by owned count, ducats and platinum", () => {
    expect(filterRelics(drops, DEFAULT_RELIC_FILTERS, ctx)[0]?.fullName).toBe("Meso B2");
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, sort: "ducats" }, ctx)[0]?.fullName).toBe("Meso B2");
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, sort: "plat" }, ctx)[0]?.fullName).toBe("Lith A1");
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, sort: "za" }, ctx)[0]?.fullName).toBe("Meso B2");
  });
});

describe("planner", () => {
  it("rows filter and read the backend's values for the metric and squad", () => {
    const ctx = valued({
      [lith.uniqueName]: {
        plat: metric(0),
        ducat: { ...metric(1, { intact: 1, radiant: 5 }, "radiant"), rewards: [0, 15, 45] },
      },
    });
    const rows = plannerRows(drops, { metric: "ducat", squad: 2, eras: ["lith"], vault: "all", ownedOnly: false }, ctx);
    expect(rows.map((r) => r.drop.fullName)).toEqual(["Lith A1"]);
    expect(rows[0]).toMatchObject({ best: "radiant", gain: 4, values: [0, 15, 45] });
    expect(plannerRows(drops, { metric: "ducat", squad: 1, eras: ["meso"], vault: "all", ownedOnly: false }, ctx)[0]).toMatchObject({
      best: "intact",
      gain: 0,
      values: [0],
    });
  });
});
