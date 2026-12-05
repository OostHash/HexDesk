import { describe, expect, it } from "vitest";
import { groupByTier, itemStatus, standingRows, SYNDICATE_META, type SyndicateItem } from "../../src/domain/completionist.ts";
import { domainColors } from "../../src/theme/domain.ts";

const item = (i: Partial<SyndicateItem>): SyndicateItem => ({
  unique_name: "/x",
  name: "X",
  category: "Mods",
  tier: "Brave",
  owned: 0,
  result_owned: 0,
  status: "none",
  merchant: null,
  rank: i.tier ?? "Brave",
  rank_order: null,
  rank_number: null,
  standing: null,
  quantity: 1,
  ...i,
});

describe("itemStatus", () => {
  it("is the status the backend gives", () => {
    expect(itemStatus(item({}))).toBe("none");
    expect(itemStatus(item({ status: "blueprint" }))).toBe("blueprint");
  });
});

describe("groupByTier", () => {
  const store = {
    name: "Steel Meridian",
    items: [
      item({ unique_name: "/b", name: "Beta", tier: "Valiant", rank_order: 1, rank_number: 2 }),
      item({ unique_name: "/a", name: "Alpha", tier: "Brave", category: "Sigil", rank_order: 0, rank_number: 1 }),
      item({ unique_name: "/c", name: "Gamma", tier: "Mystery" }),
    ],
  };

  it("follows the backend's rank order with unknown ranks last", () => {
    const groups = groupByTier(store, { search: "", missingOnly: false });
    expect(groups.map((g) => g.tier)).toEqual(["Brave", "Valiant", "Mystery"]);
    expect(groups.map((g) => g.rankNumber)).toEqual([1, 2, null]);
  });

  it("searches name and category and hides complete items", () => {
    expect(groupByTier(store, { search: "sigil", missingOnly: false }).map((g) => g.tier)).toEqual(["Brave"]);
    const owned = { ...store, items: store.items.map((i) => (i.unique_name === "/a" ? { ...i, status: "complete" as const } : i)) };
    expect(groupByTier(owned, { search: "", missingOnly: true }).map((g) => g.tier)).toEqual(["Valiant", "Mystery"]);
  });
});

describe("merchant tiers", () => {
  it("groups by merchant in store order, then rank order", () => {
    const at = (unique_name: string, merchant: string, rank: string, rank_order: number) =>
      item({ unique_name, tier: `(${merchant}), ${rank}`, merchant, rank, rank_order });
    const ostron = {
      name: "Ostron",
      items: [at("/1", "Hok", "Trusted", 3), at("/2", "Fisher Hai-Luk", "Neutral", 0), at("/3", "Hok", "Neutral", 0)],
    };
    const groups = groupByTier(ostron, { search: "", missingOnly: false });
    expect(groups.map((g) => [g.merchant, g.rank])).toEqual([
      ["Hok", "Neutral"],
      ["Hok", "Trusted"],
      ["Fisher Hai-Luk", "Neutral"],
    ]);
  });
});

describe("syndicate tones", () => {
  it("every syndicate colour exists as a domain colour", () => {
    for (const meta of Object.values(SYNDICATE_META)) expect(Object.hasOwn(domainColors, meta.tone), meta.tone).toBe(true);
  });
});

describe("standingRows", () => {
  it("gives the standing price, per bundle when one purchase gives more", () => {
    expect(standingRows(item({ standing: 25000 }))).toEqual([{ label: "Standing", value: "25,000" }]);
    expect(standingRows(item({ standing: 2500, quantity: 5 }))).toEqual([{ label: "Standing", value: "2,500 for 5" }]);
  });

  it("leaves the row out without a price", () => {
    expect(standingRows(item({}))).toEqual([]);
  });
});
