import { describe, expect, it } from "vitest";
import type { Ownership } from "../../src/domain/completionist.ts";
import {
  buildPriceIndex,
  DEFAULT_RELIC_FILTERS,
  expectedValue,
  filterRelics,
  plannerRows,
  refinementCounts,
  relicComplete,
  relicSources,
  rewardState,
  splitSearchTerms,
  type DropReward,
  type Rarity,
  type RelicContext,
  type RelicDrop,
} from "../../src/domain/relics.ts";

const own = (o: Partial<Ownership> = {}): Ownership => ({ quantities: {}, mastery: {}, subsumed: new Set(), ...o });

const reward = (uniqueName: string, itemName: string, rarity: Rarity, extra: Partial<DropReward> = {}): DropReward => ({
  uniqueName,
  itemName,
  rarity,
  ducats: null,
  imageName: null,
  builds: null,
  parent: null,
  ...extra,
});

const relicOf = (tier: string, relicName: string, vaulted: boolean, rewards: DropReward[]): RelicDrop => ({
  uniqueName: `/r/${tier}${relicName}i`,
  tier,
  relicName,
  fullName: `${tier} ${relicName}`,
  vaulted,
  imageName: null,
  refinements: [`/r/${tier}${relicName}i`, null, null, `/r/${tier}${relicName}r`],
  rewards,
});

const lith = relicOf("Lith", "A1", true, [
  reward("/w/forma", "Forma Blueprint", "Common", { builds: "/w/formaBuilt" }),
  reward("/w/stock", "Burston Prime Stock", "Uncommon", { ducats: 15, parent: "/w/burston" }),
  reward("/w/bp", "Burston Prime Barrel", "Rare", { ducats: 45, parent: "/w/burston" }),
]);
const meso = relicOf("Meso", "B2", false, [reward("/w/ash", "Ash Prime Systems Blueprint", "Uncommon", { ducats: 100, parent: "/w/ashPrime" })]);
const drops = [lith, meso];

describe("ownership", () => {
  it("sums refinements", () => {
    const counts = refinementCounts(lith, own({ quantities: { "/r/LithA1i": 2, "/r/LithA1r": 1 } }));
    expect(counts).toMatchObject({ intact: 2, radiant: 1, total: 3 });
  });

  it("lists the relics that drop an item, owned and unvaulted first", () => {
    const neo = { ...lith, tier: "Neo", relicName: "C3", fullName: "Neo C3", vaulted: false, refinements: ["/r/NeoC3i", null, null, null] };
    const withNeo = [...drops, neo];
    const sources = relicSources("/w/bp", withNeo, own({ quantities: { "/r/LithA1r": 1 } }));
    expect(sources.map((s) => [s.relic.fullName, s.rarity, s.owned.total, s.vaulted])).toEqual([
      ["Lith A1", "Rare", 1, true],
      ["Neo C3", "Rare", 0, false],
    ]);
    expect(relicSources("/w/bp", withNeo, own()).map((s) => s.relic.fullName)).toEqual(["Neo C3", "Lith A1"]);
    expect(relicSources("/nothing", drops, own())).toEqual([]);
  });

  it("owned means the item, complete means the parent prime is owned or mastered", () => {
    const barrel = lith.rewards.find((r) => r.itemName.includes("Barrel"));
    if (!barrel) throw new Error("fixture reward missing");
    expect(rewardState(barrel, own({ quantities: { "/w/bp": 1 } }), false)).toEqual({ owned: true, complete: false });
    expect(rewardState(barrel, own({ mastery: { "/w/burston": 30 } }), false)).toEqual({ owned: false, complete: true });
  });

  it("a blueprint counts as owned when what it crafts is owned", () => {
    const forma = lith.rewards[0];
    if (!forma) throw new Error("fixture reward missing");
    expect(rewardState(forma, own({ quantities: { "/w/formaBuilt": 3 } }), false).owned).toBe(true);
  });

  it("Ignore Forma/Kuva completes those rewards", () => {
    const o = own({ mastery: { "/w/burston": 30 } });
    expect(relicComplete(lith, o, false)).toBe(false);
    expect(relicComplete(lith, o, true)).toBe(true);
  });
});

describe("filters and sorting", () => {
  const ctx: RelicContext = {
    own: own({ quantities: { "/r/MesoB2i": 1 } }),
    prices: buildPriceIndex([{ item_name: "Burston Prime Barrel", url_name: "burston_prime_barrel" }], { burston_prime_barrel: 50 }),
  };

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

  it("sorts by owned count, ducats and (now working) platinum", () => {
    expect(filterRelics(drops, DEFAULT_RELIC_FILTERS, ctx)[0]?.fullName).toBe("Meso B2");
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, sort: "ducats" }, ctx)[0]?.fullName).toBe("Meso B2");
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, sort: "plat" }, ctx)[0]?.fullName).toBe("Lith A1");
    expect(filterRelics(drops, { ...DEFAULT_RELIC_FILTERS, sort: "za" }, ctx)[0]?.fullName).toBe("Meso B2");
  });
});

describe("planner", () => {
  // A real relic: 3 common, 2 uncommon, 1 rare, so each draw's chances sum to 1.
  const rarities: Rarity[] = ["Common", "Common", "Common", "Uncommon", "Uncommon", "Rare"];
  const full = rarities.map((rarity, i) => reward(`/x/${String(i)}`, `X${String(i)}`, rarity));
  const rareOnly = [0, 0, 0, 0, 0, 100];

  it("solo EV is Σ chance × value", () => {
    expect(expectedValue(full, "intact", rareOnly, 1)).toBeCloseTo(2, 5);
    expect(expectedValue(full, "radiant", rareOnly, 1)).toBeCloseTo(10, 5);
  });
  it("a squad picks the best of every draw", () => {
    expect(expectedValue(full, "intact", rareOnly, 2)).toBeCloseTo(100 * (1 - 0.98 ** 2), 1);
    expect(expectedValue(full, "intact", rareOnly, 4)).toBeCloseTo(100 * (1 - 0.98 ** 4), 1);
  });
  it("rows filter, value and pick the best refinement", () => {
    const ctx: RelicContext = { own: own(), prices: new Map() };
    const rows = plannerRows(drops, { metric: "ducat", squad: 1, eras: ["lith"], vault: "all", ownedOnly: false }, ctx);
    expect(rows.map((r) => r.drop.fullName)).toEqual(["Lith A1"]);
    expect(rows[0]?.best).toBe("radiant");
    expect(rows[0]?.gain).toBeGreaterThan(0);
  });
});
