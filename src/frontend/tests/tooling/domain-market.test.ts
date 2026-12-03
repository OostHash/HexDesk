import { describe, expect, it } from "vitest";
import {
  DEFAULT_SET_FILTERS,
  DEFAULT_MOD_FILTERS,
  ducatTotals,
  median48h,
  prefillPrice,
  queueOrder,
  matchSet,
  setGroup,
  setGroupCounts,
  setParts,
  sparkline,
  setValueLoading,
  summarizeSet,
  visibleMods,
  modGroupCounts,
  activeModFilterCount,
  activeSetFilterCount,
  visibleSets,
  whisper,
  type MarketMap,
  type PrimeSet,
  type SetFilters,
  type SetContext,
} from "../../src/domain/market.ts";
import { DEFAULT_SELL_FROM, type ItemSummary } from "../../src/domain/inventory.ts";
import type { CatalogItem } from "../../src/domain/relics.ts";

const catalog: CatalogItem[] = [
  { unique_name: "/ash", name: "Ash Prime", category: "Warframes", vaulted: true },
  { unique_name: "/ash/bp", name: "Ash Prime Blueprint", category: "Misc", ducats: 45 },
  { unique_name: "/ash/chassis", name: "Ash Prime Chassis", category: "Misc", ducats: 15 },
  { unique_name: "/ash/chassisbp", name: "Ash Prime Chassis Blueprint", category: "Misc" },
  { unique_name: "/ash/systemsbp", name: "Ash Prime Systems Blueprint", category: "Misc", ducats: 100 },
  { unique_name: "/aks", name: "Aksomati Prime", category: "Secondary", vaulted: false },
  { unique_name: "/aks/barrel", name: "Aksomati Prime Barrel", category: "Misc", ducats: 45 },
  { unique_name: "/aks/bp", name: "Aksomati Prime Blueprint", category: "Misc", ducats: 15 },
  { unique_name: "/talons", name: "Garuda Prime Talons Blueprint", category: "Misc" },
  { unique_name: "/serration", name: "Serration", category: "Mods" },
  { unique_name: "/grace", name: "Arcane Grace", category: "Arcanes" },
];

const item = (uniqueName: string): CatalogItem => {
  const found = catalog.find((i) => i.unique_name === uniqueName);
  if (!found) throw new Error(`fixture item ${uniqueName} missing`);
  return found;
};

describe("prime sets", () => {
  // As get_market_items gives them: the market lists the chassis blueprint as
  // the built chassis, and each prime as its set.
  const listed = (slug: string) => ({ id: slug, slug, name: slug });
  const market: MarketMap = new Map([
    ["/ash", { item: null, set: listed("ash_prime_set") }],
    ["/aks", { item: null, set: listed("aksomati_prime_set") }],
    ["/ash/bp", { item: listed("ash_prime_blueprint"), set: null }],
    ["/ash/chassisbp", { item: listed("ash_prime_chassis"), set: null }],
    ["/ash/systemsbp", { item: listed("ash_prime_systems_blueprint"), set: null }],
    ["/aks/barrel", { item: listed("aksomati_prime_barrel"), set: null }],
    ["/aks/bp", { item: listed("aksomati_prime_blueprint"), set: null }],
  ]);
  const summary = (i: CatalogItem): ItemSummary => ({
    ...i,
    owned: 0,
    mastery: 0,
    subsumed: false,
    copies: null,
    market_slug: market.get(i.unique_name)?.item?.slug ?? null,
  });
  // As get_prime_sets returns them: the relic parts of each prime's recipe, with their slugs.
  const asSet = (name: string, parent: CatalogItem, parts: CatalogItem[]): PrimeSet => ({
    name,
    parent: summary(parent),
    parts: parts.map((p) => ({ ...summary(p), relics: [], owned_relics: [], required: 1, in_set: 0, spare: 0 })),
    set_market_slug: market.get(parent.unique_name)?.set?.slug ?? null,
    owned_parts: 0,
    complete: false,
    has_spares: false,
    ducats: 0,
    spare_ducats: 0,
  });
  const sets: PrimeSet[] = [
    asSet("Ash Prime", item("/ash"), [item("/ash/bp"), { ...item("/ash/chassisbp"), ducats: 15 }, item("/ash/systemsbp")]),
    asSet("Aksomati Prime", item("/aks"), [item("/aks/barrel"), item("/aks/bp")]),
  ];
  const [ash] = sets;
  const ashSet = () => {
    if (!ash) throw new Error("no Ash Prime set");
    return ash;
  };
  /** Copies one set needs, where it is more than one (Aksomati Prime: 2× Barrel). */
  const REQUIRED: Readonly<Record<string, number>> = { "/aks/barrel": 2 };
  /** The sets with what the player owns, as the backend gives them. */
  const owning = (list: readonly PrimeSet[], quantities: Record<string, number>): PrimeSet[] =>
    list.map((set) => {
      const parts = set.parts.map((part) => {
        const owned = quantities[part.unique_name] ?? 0;
        const required = REQUIRED[part.unique_name] ?? 1;
        return { ...part, owned, required, in_set: Math.min(owned, required), spare: Math.max(0, owned - required) };
      });
      const ownedParts = parts.filter((p) => p.owned > 0).length;
      return {
        ...set,
        parent: { ...set.parent, owned: quantities[set.parent.unique_name] ?? 0 },
        parts,
        owned_parts: ownedParts,
        complete: ownedParts === parts.length,
        has_spares: parts.some((p) => p.spare > 0),
        ducats: parts.reduce((t, p) => t + (p.ducats ?? 0) * p.owned, 0),
        spare_ducats: parts.reduce((t, p) => t + (p.ducats ?? 0) * p.spare, 0),
      };
    });

  /** A set context with the quantities the sets are owned with. */
  type TestCtx = SetContext & { quantities: Record<string, number> };
  const ctx = (quantities: Record<string, number>): TestCtx => ({
    quantities,
    sellFrom: DEFAULT_SELL_FROM,
    prices: new Map([
      ["ash_prime_set", { sell_median: 80 }],
      ["aksomati_prime_set", { sell_median: 120 }],
    ]),
    queued: new Set(),
  });
  const visible = (list: readonly PrimeSet[], filters: SetFilters, c: TestCtx) => visibleSets(owning(list, c.quantities), filters, c);
  const partsOf = (set: PrimeSet, c: TestCtx) => setParts(owning([set], c.quantities)[0] ?? set, c);
  const f = (patch: Partial<SetFilters>): SetFilters => ({ ...DEFAULT_SET_FILTERS, ...patch });
  const names = (rows: ReturnType<typeof visibleSets>) => rows.map((r) => r.set.name);

  it("shows a price as loading only while its lookup is queued and no price is known", () => {
    const base = ctx({ "/ash/bp": 1, "/ash/chassisbp": 1 });
    const [ash] = owning([ashSet()], base.quantities);
    if (!ash) throw new Error("no Ash Prime set");
    const waiting = (prices: SetContext["prices"], queued: string[]) => {
      const c = { ...base, prices, queued: new Set(queued) };
      return { ...setValueLoading(ash, summarizeSet(ash, c), c), bp: partsOf(ash, c).find((p) => p.label === "Blueprint")?.priceLoading };
    };
    const all = ["ash_prime_set", "ash_prime_blueprint", "ash_prime_chassis"];
    expect(waiting(new Map(), all)).toEqual({ set: true, parts: true, bp: true });
    expect(waiting(new Map(), [])).toEqual({ set: false, parts: false, bp: false });
    // A known answer without a price is no longer loading, and the parts can then never add up.
    expect(waiting(new Map([["ash_prime_blueprint", { sell_median: null }]]), all)).toEqual({ set: true, parts: false, bp: false });
    expect(waiting(new Map([["ash_prime_blueprint", { sell_median: 5 }]]), all)).toEqual({ set: true, parts: true, bp: false });
  });

  it("takes each part's slug from its market entry", () => {
    expect(partsOf(ashSet(), ctx({})).find((p) => p.label === "Chassis Blueprint")?.slug).toBe("ash_prime_chassis");
  });

  it("lists parts in the game's order and marks parts better for ducats", () => {
    expect(partsOf(ashSet(), ctx({})).map((p) => p.label)).toEqual(["Blueprint", "Chassis Blueprint", "Systems Blueprint"]);
    const aks = sets.find((s) => s.name === "Aksomati Prime");
    if (!aks) throw new Error("no Aksomati Prime set");
    const priced: TestCtx = {
      ...ctx({}),
      prices: new Map([
        ["aksomati_prime_barrel", { sell_median: 4 }],
        ["aksomati_prime_blueprint", { sell_median: 50 }],
      ]),
    };
    // A 45-ducat part sells from 5p by default, a 15-ducat part from 2p.
    expect(partsOf(aks, priced).map((p) => [p.label, p.better])).toEqual([
      ["Blueprint", "plat"],
      ["Barrel", "ducats"],
    ]);
    expect(partsOf(aks, { ...priced, sellFrom: { ...DEFAULT_SELL_FROM, 45: 4 } }).map((p) => p.better)).toEqual(["plat", "plat"]);
    expect(partsOf(aks, ctx({})).every((p) => p.better === null)).toBe(true);
  });

  it("counts duplicates against the recipe (two barrels are not a dupe)", () => {
    const c = ctx({ "/aks/barrel": 2, "/ash/bp": 2 });
    expect(names(visible(sets, f({ dupes: true }), c))).toEqual(["Ash Prime"]);
    expect(ducatTotals(owning(sets, c.quantities))).toEqual({ total: 2 * 45 + 2 * 45, dupes: 45 });
  });

  it("filters on the built item, parts, complete sets and vault status", () => {
    const c = ctx({ "/aks": 1, "/ash/bp": 1, "/ash/chassisbp": 1, "/ash/systemsbp": 1 });
    expect(names(visible(sets, f({ built: ["owned"] }), c))).toEqual(["Aksomati Prime"]);
    expect(names(visible(sets, f({ built: ["owned", "notowned"] }), c))).toHaveLength(2);
    expect(names(visible(sets, f({ hasParts: true }), c))).toEqual(["Ash Prime"]);
    expect(names(visible(sets, f({ complete: true }), c))).toEqual(["Ash Prime"]);
    expect(names(visible(sets, f({ vault: ["vaulted"] }), c))).toEqual(["Ash Prime"]);
  });

  it("finds sets one part short of complete", () => {
    const c = ctx({ "/ash/bp": 1, "/ash/chassisbp": 1, "/aks/bp": 1 });
    expect(names(visible(sets, f({ missingOne: true }), c))).toEqual(["Aksomati Prime", "Ash Prime"]);
    expect(names(visible(sets, f({ missingOne: true }), ctx({ "/ash/bp": 1 })))).toEqual([]);
  });

  it("finds sets with spare parts better traded for ducats", () => {
    const priced = (quantities: Record<string, number>): TestCtx => ({
      ...ctx(quantities),
      prices: new Map([
        ["aksomati_prime_barrel", { sell_median: 4 }],
        ["aksomati_prime_blueprint", { sell_median: 50 }],
      ]),
    });
    const ducats = f({ ducatSpares: true });
    // The recipe needs two barrels, so only a third one is spare.
    expect(names(visible(sets, ducats, priced({ "/aks/barrel": 2 })))).toEqual([]);
    expect(names(visible(sets, ducats, priced({ "/aks/barrel": 3 })))).toEqual(["Aksomati Prime"]);
    // A spare blueprint is better sold, and a part without a price does not count.
    expect(names(visible(sets, ducats, priced({ "/aks/bp": 2 })))).toEqual([]);
    expect(names(visible(sets, ducats, ctx({ "/aks/barrel": 3 })))).toEqual([]);
    // Same rule as the parts table marks.
    const aks = sets.find((s) => s.name === "Aksomati Prime");
    if (!aks) throw new Error("no Aksomati Prime set");
    expect(partsOf(aks, priced({ "/aks/barrel": 3 })).find((p) => p.label === "Barrel")?.better).toBe("ducats");
    // Combines with the other filters.
    expect(names(visible(sets, f({ ducatSpares: true, vault: ["vaulted"] }), priced({ "/aks/barrel": 3 })))).toEqual([]);
    expect(names(visible(sets, f({ ducatSpares: true, dupes: true }), priced({ "/aks/barrel": 3 })))).toEqual(["Aksomati Prime"]);
    expect(activeSetFilterCount(ducats)).toBe(1);
  });

  it("groups sets by the built item's category, else Other", () => {
    expect(setGroup(ashSet())).toBe("Warframes");
    const collar = { unique_name: "/kavasa", name: "Kavasa Prime Kubrow Collar", category: "Skins" };
    expect(setGroup(asSet("Kavasa Prime Kubrow Collar", collar, []))).toBe("other");
    expect(names(visible(sets, f({ group: "Secondary" }), ctx({})))).toEqual(["Aksomati Prime"]);
    const counts = setGroupCounts(owning(sets, { "/ash/bp": 1 }));
    expect(counts.total).toEqual({ all: 2, Warframes: 1, Secondary: 1 });
    expect(counts.withParts).toEqual({ all: 1, Warframes: 1 });
  });

  it("sorts by best value, set price, ducats and name", () => {
    const c = ctx({ "/ash/systemsbp": 1 });
    expect(names(visible(sets, f({ sort: "plat" }), c))).toEqual(["Aksomati Prime", "Ash Prime"]);
    expect(names(visible(sets, f({ sort: "ducats" }), c))).toEqual(["Ash Prime", "Aksomati Prime"]);
    expect(names(visible(sets, f({ sort: "za" }), c))).toEqual(["Ash Prime", "Aksomati Prime"]);
    const full = ctx({ "/aks/barrel": 2, "/aks/bp": 1 });
    expect(names(visible(sets, f({ sort: "value" }), full))).toEqual(["Aksomati Prime", "Ash Prime"]);
  });

  it("matches a set by name, part, vaulted or category, and says why", () => {
    const terms = (s: string) => s.split(",").map((t) => t.trim());
    expect(matchSet(ashSet(), true, terms("ash"))).toEqual({ match: true, reason: null });
    expect(matchSet(ashSet(), true, terms("chassis"))).toEqual({ match: true, reason: "Part: Chassis Blueprint" });
    expect(matchSet(ashSet(), true, terms("vaulted"))).toEqual({ match: true, reason: "Vaulted" });
    expect(matchSet(ashSet(), false, terms("vaulted")).match).toBe(false);
    expect(matchSet(ashSet(), false, terms("warframe"))).toEqual({ match: true, reason: "Warframes" });
    expect(matchSet(ashSet(), false, [])).toEqual({ match: true, reason: null });
    const c = ctx({});
    expect(visible(sets, f({ search: "barrel" }), c).map((r) => [r.set.name, r.reason])).toEqual([["Aksomati Prime", "Part: Barrel"]]);
  });

  it("compares one set's worth of parts with the set price", () => {
    const priced = (quantities: Record<string, number>): TestCtx => ({
      ...ctx(quantities),
      prices: new Map([
        ["aksomati_prime_set", { sell_median: 120 }],
        ["aksomati_prime_barrel", { sell_median: 40 }],
        ["aksomati_prime_blueprint", { sell_median: 50 }],
      ]),
    });
    const value = (quantities: Record<string, number>) => visible(sets, f({ group: "Secondary" }), priced(quantities))[0]?.value;
    // Three barrels: the recipe needs two, the third is a dupe and is left out.
    expect(value({ "/aks/barrel": 3, "/aks/bp": 1 })).toEqual({ set: 120, parts: 130, ducats: 2 * 45 + 15, best: "parts", top: 130 });
    expect(value({ "/aks/barrel": 2 })).toEqual({ set: 120, parts: 80, ducats: 90, best: null, top: 80 });
    // A part without a price makes the parts value unknown, not lower.
    const ash = visible(sets, f({ group: "Warframes" }), priced({ "/ash/bp": 1, "/ash/chassisbp": 1, "/ash/systemsbp": 1 }))[0]?.value;
    expect(ash).toMatchObject({ parts: null, best: null });
  });

  it("queues owned sets first, set slug before parts", () => {
    const order = queueOrder(owning(sets, { "/aks/bp": 1 }));
    expect(order[0]).toBe("aksomati_prime_set");
    expect(order.indexOf("ash_prime_set")).toBeGreaterThan(order.indexOf("aksomati_prime_blueprint"));
  });
});

describe("mods", () => {
  const mods = { "/serration": { total: 3, by_rank: { "0": 1, "10": 2 } } };
  const summarize = (i: CatalogItem): ItemSummary => ({
    ...i,
    owned: i.unique_name === "/serration" ? 3 : 0,
    mastery: 0,
    subsumed: false,
    copies: i.unique_name === "/serration" ? mods["/serration"] : null,
    market_slug: i.unique_name === "/grace" ? "arcane_grace" : null,
  });
  const summaries = catalog.map(summarize);
  const ctx = {
    prices: new Map([["arcane_grace", { sell_median: 30 }]]),
    meta: {
      "/serration": {
        rarity: "Uncommon",
        polarity: "madurai",
        compat: "Rifle",
        type_name: "Primary Mod",
        max_rank: 10,
        augment: false,
        exilus: false,
        utility: false,
        damage_types: [],
        effect: [],
      },
      "/grace": {
        rarity: "Legendary",
        polarity: null,
        compat: null,
        type_name: "Warframe Arcane",
        max_rank: 5,
        augment: false,
        exilus: false,
        utility: false,
        damage_types: [],
        effect: [],
      },
    },
  };

  it("filters by navigator group and ownership and sorts by price", () => {
    const names = (patch: Partial<typeof DEFAULT_MOD_FILTERS>) =>
      visibleMods(summaries, { ...DEFAULT_MOD_FILTERS, ...patch }, ctx).map((i) => i.name);
    expect(names({})).toEqual(["Serration", "Arcane Grace"]);
    expect(names({ group: "arcanes" })).toEqual(["Arcane Grace"]);
    expect(names({ group: "mod-primary" })).toEqual(["Serration"]);
    expect(names({ group: "mod-warframe" })).toEqual([]);
    expect(names({ owned: true })).toEqual(["Serration"]);
    expect(names({ incomplete: true })).toEqual([]);
    expect(names({ sort: "plat" })).toEqual(["Arcane Grace", "Serration"]);
  });

  it("filters by rarity, polarity, traits and owned rank", () => {
    const names = (patch: Partial<typeof DEFAULT_MOD_FILTERS>) =>
      visibleMods(summaries, { ...DEFAULT_MOD_FILTERS, ...patch }, ctx).map((i) => i.name);
    expect(names({ rarity: ["Legendary"] })).toEqual(["Arcane Grace"]);
    expect(names({ polarity: ["madurai"] })).toEqual(["Serration"]);
    expect(names({ traits: ["augment"] })).toEqual([]);
    expect(names({ ranks: [10] })).toEqual(["Serration"]);
    expect(names({ ranks: [5] })).toEqual([]);
    expect(activeModFilterCount({ ...DEFAULT_MOD_FILTERS, rarity: ["Rare"], ranks: [10, "unranked"] })).toBe(3);
  });

  it("lists rivens in their own group and counts each navigator group", () => {
    const riven = { unique_name: "/Lotus/Upgrades/Mods/Randomized/RawRifleRandomMod", name: "Rifle Riven Mod", category: "Mods" };
    const withRiven = [...summaries, summarize(riven)];
    const names = (group: string) => visibleMods(withRiven, { ...DEFAULT_MOD_FILTERS, group }, ctx).map((i) => i.name);
    expect(names("mod-riven")).toEqual(["Rifle Riven Mod"]);
    expect(names("mod-primary")).toEqual(["Serration"]);
    const counts = modGroupCounts(withRiven, ctx.meta);
    expect(counts.total).toEqual({ all: 3, mods: 2, "mod-primary": 1, "mod-riven": 1, arcanes: 1, "arcane-warframe": 1 });
    expect(counts.owned).toEqual({ all: 1, mods: 1, "mod-primary": 1 });
  });
});

describe("item window", () => {
  const stats = Array.from({ length: 30 }, (_, i) => ({ datetime: String(i), median: 10 + i, volume: 1 }));
  const order = { platinum: 25, quantity: 1, user: { ingameName: "Tenno", reputation: 1, status: "ingame" } };

  it("uses the second-to-last point as the 48h median and draws three weeks", () => {
    expect(median48h(stats)).toBe(38);
    const line = sparkline(stats);
    expect(line?.points.split(" ")).toHaveLength(21);
    expect(line).toMatchObject({ low: 19, high: 39, last: 39 });
    expect(sparkline(stats.slice(0, 1))).toBeNull();
  });

  it("writes the whisper from the other side", () => {
    expect(whisper(order, "sell", "Ash Prime Set")).toBe('/w Tenno Hi! I want to buy: "Ash Prime Set" for 25 platinum. (warframe.market)');
    expect(whisper(order, "buy", "X")).toContain("I want to sell");
  });

  it("prefills the best order, else the median, in whole platinum", () => {
    expect(prefillPrice("sell", { sell: [order], buy: [] }, 30)).toBe(25);
    expect(prefillPrice("buy", { sell: [order], buy: [] }, 30.6)).toBe(31);
  });
});
