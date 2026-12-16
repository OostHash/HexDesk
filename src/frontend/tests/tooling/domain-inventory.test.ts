import { describe, expect, it } from "vitest";
import {
  addPreset,
  isPresetActive,
  modulePresets,
  movePreset,
  parsePresetSettings,
  removePreset,
  renamePreset,
  togglePin,
} from "../../src/domain/filterPresets.ts";
import {
  DEFAULT_INVENTORY_FILTERS,
  inventoryPresetCodec,
  formatAge,
  recentWindowFrom,
  toggleRank,
  visibleItems,
  type InventoryContext,
  type ItemSummary,
  type InventoryFilters,
} from "../../src/domain/inventory.ts";
import { DEFAULT_RELIC_FILTERS, relicPresetCodec } from "../../src/domain/relics.ts";

/** A summary as the backend gives it; owned and copies default to none. */
const summary = (o: Partial<ItemSummary> & Pick<ItemSummary, "unique_name" | "name" | "category">): ItemSummary => ({
  plat: null,
  ducats_per_plat: null,
  owned: 0,
  mastery: 0,
  subsumed: false,
  copies: null,
  market_slug: null,
  prime: false,
  tradeable: false,
  mastered: false,
  collected: false,
  syndicates: [],
  relics: [],
  ...o,
});
const items: ItemSummary[] = [
  summary({
    unique_name: "/a",
    name: "Ash Prime Systems",
    category: "Parts",
    vaulted: true,
    ducats: 100,
    owned: 2,
    prime: true,
    tradeable: true,
    plat: 20,
    ducats_per_plat: 5,
  }),
  summary({ unique_name: "/b", name: "Braton", category: "Primary", mastery: 30 }),
  summary({ unique_name: "/c", name: "Ferrite", category: "Resources", owned: 900 }),
  summary({
    unique_name: "/m",
    name: "Serration",
    category: "Mods",
    copies: { total: 3, by_rank: { "0": 1, "10": 2 } },
    tradeable: true,
    mod_info: { groups: ["all", "mods", "mod-primary"], exilus: false, incomplete: false, veiled_riven: false },
  }),
];
const ctx = (o: Partial<InventoryContext> = {}): InventoryContext => ({
  items,
  pricesReady: true,
  recent: new Map([["/c", { delta: 50, last_changed: 1000 }]]),
  ...o,
});
const f = (o: Partial<InventoryFilters>): InventoryFilters => ({ ...DEFAULT_INVENTORY_FILTERS, ...o });
const names = (o: Partial<InventoryFilters>, c = ctx()) => visibleItems(f(o), c).rows.map((r) => r.item.name);

describe("visibleItems", () => {
  it("finds Credits under any of their names and says why", () => {
    const credits = summary({ unique_name: "/_currency/Credits", name: "Bits", category: "Miscellaneous", owned: 5 });
    const found = (search: string) => visibleItems(f({ search }), ctx({ items: [...items, credits] })).rows.map((r) => [r.item.name, r.reason]);
    expect(found("bits")).toEqual([["Bits", null]]);
    expect(found("credits")).toEqual([["Bits", "Also called: Credits"]]);
    expect(found("hollars")).toEqual([["Bits", "Also called: Hollars"]]);
  });
  it("lists owned items first by quantity", () => {
    expect(names({})).toEqual(["Ferrite", "Ash Prime Systems", "Braton", "Serration"]);
  });
  it("filters by category, search, owned, recent, vault and tradeable", () => {
    expect(names({ category: "Primary" })).toEqual(["Braton"]);
    expect(names({ search: "fer, bra" })).toEqual(["Ferrite", "Braton"]);
    expect(names({ filterOwned: true })).toEqual(["Ferrite", "Ash Prime Systems"]);
    expect(names({ filterRecent: true })).toEqual(["Ferrite"]);
    expect(names({ filterVaulted: true })).toEqual(["Ash Prime Systems"]);
    expect(names({ filterTradeable: true })).toEqual(["Ash Prime Systems", "Serration"]);
  });
  it("filters mods by scanned rank", () => {
    expect(names({ category: "Mods", filterRank: [10] })).toEqual(["Serration"]);
    expect(names({ category: "Mods", filterRank: [5] })).toEqual([]);
    expect(names({ category: "Mods", filterRank: [5, 10] })).toEqual(["Serration"]);
    expect(toggleRank([10, "unranked"], 3)).toEqual(["unranked", 3, 10]);
    expect(toggleRank([3, 10], 3)).toEqual([10]);
  });
  it("price sorts list unpriced items last and fall back while prices load", () => {
    const all = ["Ash Prime Systems", "Braton", "Ferrite", "Serration"];
    for (const sortMode of ["plat-desc", "plat-asc", "ducat-desc", "ducat-asc"] as const) expect(names({ sortMode })).toEqual(all);
    expect(names({ sortMode: "plat-desc" }, ctx({ pricesReady: false }))).toEqual(["Ferrite", "Ash Prime Systems", "Braton", "Serration"]);
  });
  it("sorts by the ducats per platinum the backend gives", () => {
    const priced = (name: string, plat: number, ratio: number) =>
      summary({ unique_name: `/${name}`, name, category: "Parts", ducats: 45, plat, ducats_per_plat: ratio });
    const unpriced = ["Braton", "Ferrite", "Serration"];
    const withRatios = ctx({ items: [...items, priced("Lex Prime Barrel", 9, 5), priced("Ember Prime Blueprint", 3, 15)] });
    expect(names({ sortMode: "ducat-ratio-desc" }, withRatios)).toEqual([
      "Ember Prime Blueprint",
      "Ash Prime Systems",
      "Lex Prime Barrel",
      ...unpriced,
    ]);
    expect(names({ sortMode: "ducat-ratio-asc" }, withRatios)).toEqual([
      "Ash Prime Systems",
      "Lex Prime Barrel",
      "Ember Prime Blueprint",
      ...unpriced,
    ]);
  });
  it("sorts by the latest change, also for an item that is gone", () => {
    const recent = new Map([
      ["/c", { delta: 50, last_changed: 1000 }],
      ["/b", { delta: -1, last_changed: 2000 }],
      ["/a", { delta: 1, last_changed: 1000 }],
    ]);
    expect(names({ filterRecent: true, sortMode: "recent" }, ctx({ recent }))).toEqual(["Braton", "Ash Prime Systems", "Ferrite"]);
  });
});

describe("recent window", () => {
  it("falls back to since HexDesk started for a missing or unknown setting", () => {
    expect(recentWindowFrom(undefined)).toBe("session");
    expect(recentWindowFrom("month")).toBe("session");
    expect(recentWindowFrom("week")).toBe("week");
  });

  it("formats a badge age in minutes, hours or days", () => {
    expect([0, 12, 60, 1439, 1440, 4000].map(formatAge)).toEqual(["now", "12m", "1h", "23h", "1d", "2d"]);
  });
});

describe("filter presets", () => {
  const stored = {
    presets: [
      { id: "i1", name: "Owned", module: "inventory", createdAt: 1, pinned: true, filters: { ...DEFAULT_INVENTORY_FILTERS, filterOwned: true } },
      {
        id: "i2",
        name: "Legacy plat",
        module: "inventory",
        createdAt: 2,
        filters: { ...DEFAULT_INVENTORY_FILTERS, sortMode: "recent", filterPlat: true },
      },
      { id: "f1", name: "Foundry thing", module: "foundry", createdAt: 3, filters: { anything: true } },
      {
        id: "r1",
        name: "Lith",
        module: "relics",
        createdAt: 4,
        filters: { search: "", tiers: ["lith"], ownership: [], vault: [], completion: [], sortMode: "count", ignoreFormaKuva: false },
      },
      { id: "bad", name: "", module: "inventory", createdAt: 5, filters: {} },
    ],
    restorePreviousFiltersOnPresetClick: true,
  };
  const settings = parsePresetSettings(stored);

  it("keeps presets of other modules and drops invalid ones", () => {
    expect(settings.presets.map((p) => p.id)).toEqual(["i1", "i2", "f1", "r1"]);
    expect(settings.restorePreviousFiltersOnPresetClick).toBe(true);
  });

  it("decodes per module, including legacy fields", () => {
    const inv = modulePresets(settings, inventoryPresetCodec);
    expect(inv.map((p) => p.id)).toEqual(["i1", "i2"]);
    expect(inv[1]?.decoded.sortMode).toBe("plat-desc");
    expect(inv[0]?.decoded.filterRank).toEqual([]);
    const base = { ...DEFAULT_INVENTORY_FILTERS, filterRank: undefined };
    expect(inventoryPresetCodec.decode({ ...base, filterRank: 5 })?.filterRank).toEqual([5]);
    expect(inventoryPresetCodec.decode({ ...base, filterRank: [10, "unranked", 10] })?.filterRank).toEqual(["unranked", 10]);
    expect(modulePresets(settings, relicPresetCodec)[0]?.decoded.eras).toEqual(["lith"]);
  });

  it("detects the active preset", () => {
    const [owned] = modulePresets(settings, inventoryPresetCodec);
    if (!owned) throw new Error("fixture");
    expect(isPresetActive(owned, { ...DEFAULT_INVENTORY_FILTERS, filterOwned: true }, inventoryPresetCodec)).toBe(true);
    expect(isPresetActive(owned, DEFAULT_INVENTORY_FILTERS, inventoryPresetCodec)).toBe(false);
  });

  it("adds, renames, pins, moves and removes without touching other modules", () => {
    let s = addPreset(settings, relicPresetCodec, " Axi ", { ...DEFAULT_RELIC_FILTERS, eras: ["axi"] }, 99);
    const added = s.presets.at(-1);
    expect(added).toMatchObject({ name: "Axi", module: "relics", filters: { tiers: ["axi"], sortMode: "count" } });
    s = renamePreset(s, "r1", "Lith only");
    s = togglePin(s, "i2");
    s = movePreset(s, "relics-99", -1);
    expect(s.presets.filter((p) => p.module === "relics").map((p) => p.id)).toEqual(["relics-99", "r1"]);
    s = removePreset(s, "r1");
    expect(s.presets.map((p) => p.id)).toEqual(["i1", "i2", "f1", "relics-99"]);
    expect(s.presets.find((p) => p.id === "i2")?.pinned).toBe(true);
    expect(s.presets.find((p) => p.id === "f1")).toEqual(settings.presets[2]);
  });
});
