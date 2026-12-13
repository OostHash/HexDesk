import { describe, expect, it } from "vitest";
import {
  groupByTier,
  itemStatus,
  rankLabel,
  sortStoreOffers,
  standingRows,
  standingSummary,
  SYNDICATE_META,
  DEFAULT_SYNDICATE_FILTERS,
  type SyndicateItem,
} from "../../src/domain/completionist.ts";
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
  can_buy: null,
  ...i,
});
const storeFilters = (patch: Partial<typeof DEFAULT_SYNDICATE_FILTERS> = {}) => ({ ...DEFAULT_SYNDICATE_FILTERS, ...patch });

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
    const groups = groupByTier(store, storeFilters());
    expect(groups.map((g) => g.tier)).toEqual(["Brave", "Valiant", "Mystery"]);
    expect(groups.map((g) => g.rankNumber)).toEqual([1, 2, null]);
  });

  it("searches name and category and hides complete items", () => {
    expect(groupByTier(store, storeFilters({ search: "sigil" })).map((g) => g.tier)).toEqual(["Brave"]);
    const owned = { ...store, items: store.items.map((i) => (i.unique_name === "/a" ? { ...i, status: "complete" as const } : i)) };
    expect(groupByTier(owned, storeFilters({ incomplete: true })).map((g) => g.tier)).toEqual(["Valiant", "Mystery"]);
  });

  it("keeps only the chosen category", () => {
    const names = (category: string | null) => groupByTier(store, storeFilters({ category })).flatMap((g) => g.items.map((i) => i.name));
    expect(names("Mods")).toEqual(["Beta", "Gamma"]);
    expect(names("Sigil")).toEqual(["Alpha"]);
    expect(names(null)).toEqual(["Alpha", "Beta", "Gamma"]);
  });

  it("keeps only what can be bought now, leaving out items where that is not known", () => {
    const buyable = {
      ...store,
      items: store.items.map((i) => ({ ...i, can_buy: i.unique_name === "/a" ? true : i.unique_name === "/b" ? false : null })),
    };
    const names = (canBuyOnly: boolean) => groupByTier(buyable, { ...storeFilters(), canBuyOnly }).flatMap((g) => g.items.map((i) => i.name));
    expect(names(true)).toEqual(["Alpha"]);
    expect(names(false)).toEqual(["Alpha", "Beta", "Gamma"]);
  });
});

describe("sortStoreOffers", () => {
  const offers = () => {
    const store = {
      name: "Steel Meridian",
      items: [
        item({ unique_name: "/a", name: "Alpha", tier: "Valiant", rank_order: 2, standing: 5000 }),
        item({ unique_name: "/z", name: "Zeta", tier: "Brave", rank_order: 1, owned: 3, standing: 100 }),
        item({ unique_name: "/b", name: "Beta", tier: "Brave", rank_order: 1, owned: 1 }),
      ],
    };
    return groupByTier(store, storeFilters()).flatMap((tier) => tier.items.map((entry) => ({ item: entry, tier })));
  };
  const names = (sort: Parameters<typeof sortStoreOffers>[1]) => sortStoreOffers(offers(), sort).map((entry) => entry.item.name);

  it("keeps the store order by default", () => {
    expect(names("default")).toEqual(["Beta", "Zeta", "Alpha"]);
  });

  it("orders by name, owned count and standing price", () => {
    expect(names("name")).toEqual(["Alpha", "Beta", "Zeta"]);
    expect(names("owned")).toEqual(["Zeta", "Beta", "Alpha"]);
    expect(names("standing")).toEqual(["Zeta", "Alpha", "Beta"]);
  });
});

describe("standing", () => {
  it("summarises rank, title, standing and what is left today", () => {
    expect(standingSummary({ standing: 12000, rank: 3, rank_title: "Trusted", daily_left: 8000, read_at: 1 })).toBe(
      "Rank 3 · Trusted · 12,000 standing · 8,000 left today",
    );
    expect(standingSummary({ standing: -100, rank: -1, rank_title: null, daily_left: null, read_at: null })).toBe("Rank -1 · -100 standing");
  });

  it("labels the rank for the sidebar", () => {
    expect(rankLabel({ rank: 5 })).toBe("R5");
    expect(rankLabel({ rank: 0 })).toBe("R0");
    expect(rankLabel({ rank: -2 })).toBe("-R2");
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
    const groups = groupByTier(ostron, storeFilters());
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
    expect(standingRows(item({ standing: 25000 }), "Credits")).toEqual([{ label: "Standing", value: "25,000" }]);
    expect(standingRows(item({ standing: 2500, quantity: 5 }), "Credits")).toEqual([{ label: "Standing", value: "2,500 for 5" }]);
  });

  it("labels a credit price with the name chosen for Credits", () => {
    expect(standingRows(item({ standing: 100, credits: 5000 }), "Bits")).toEqual([
      { label: "Standing", value: "100" },
      { label: "Bits", value: "5,000" },
    ]);
  });

  it("leaves the row out without a price", () => {
    expect(standingRows(item({}), "Credits")).toEqual([]);
  });
});
