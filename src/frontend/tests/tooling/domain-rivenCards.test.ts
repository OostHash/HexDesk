import { describe, expect, it } from "vitest";
import { DEFAULT_MOD_FILTERS, type ModFilters } from "../../src/domain/market.ts";
import { ownRivenCards, rivenRows, visibleRivens, type RivenCatalogItem, type RivenEntry } from "../../src/domain/rivenCards.ts";
import type { CatalogItem } from "../../src/domain/relics.ts";
import type { OwnedRivens, RivenView } from "../../src/domain/rivens.ts";

const BASE = "/Lotus/Upgrades/Mods/Randomized/";

/** An owned riven as get_rivens gives it. */
const riven = (patch: Partial<RivenView>): RivenView => ({
  item_id: "",
  item_type: `${BASE}LotusRifleRandomModRare`,
  stage: "unlocked",
  category: "Rifle",
  name: "Rifle Riven Mod",
  weapon: null,
  weapon_slug: null,
  mod_name: "",
  polarity: null,
  wfm_polarity: "madurai",
  lvl_req: null,
  rank: 0,
  max_rank: 8,
  incomplete: false,
  rerolls: 0,
  count: 1,
  disposition: 1,
  challenge: null,
  stats: [],
  attributes: [],
  unmapped: 0,
  veiled_slug: null,
  ...patch,
});

const OWNED: OwnedRivens = {
  rivens: [
    riven({ item_id: "a", name: "Soma Acri-visitis", polarity: "Madurai", rank: 8, rerolls: 14 }),
    riven({ item_id: "b", item_type: `${BASE}LotusPistolRandomModRare`, category: "Pistol", name: "Unknown Crita-tis", rank: 3, incomplete: true }),
    riven({
      item_id: "c",
      item_type: `${BASE}LotusMeleeRandomModRare`,
      category: "Melee",
      name: "Melee Riven Mod",
      stage: "revealed",
      incomplete: true,
    }),
    riven({ item_type: `${BASE}RawShotgunRandomMod`, category: "Shotgun", name: "Shotgun Riven Mod", stage: "unrevealed", count: 3 }),
  ],
  veiled: {
    [`${BASE}RawRifleRandomMod`]: { count: 0, rank: 0, incomplete: false },
    [`${BASE}RawShotgunRandomMod`]: { count: 3, rank: 0, incomplete: false },
  },
  counts: { owned: 4, total: 5 },
  unrevealed: 3,
};

/** The mod info the backend gives a riven type. */
const rivenInfo = (veiled_riven: boolean) => ({ groups: ["all", "mods", "mod-riven"], exilus: false, incomplete: false, veiled_riven });

const CATALOG: RivenCatalogItem[] = [
  { unique_name: `${BASE}LotusRifleRandomModRare`, name: "Rifle Riven Mod", category: "Mods", mod_info: rivenInfo(false) },
  { unique_name: `${BASE}RawRifleRandomMod`, name: "Rifle Riven Mod", category: "Mods", mod_info: rivenInfo(true) },
  { unique_name: `${BASE}RawShotgunRandomMod`, name: "Shotgun Riven Mod", category: "Mods", mod_info: rivenInfo(true) },
  { unique_name: "/Mods/Serration", name: "Serration", category: "Mods" },
];

const cards = ownRivenCards(OWNED);
const veiled = new Map(Object.entries(OWNED.veiled));
const ctx = { meta: {}, price: (i: CatalogItem) => (i.unique_name.endsWith("RawRifleRandomMod") ? 30 : 0) };
const f = (patch: Partial<ModFilters>): ModFilters => ({ ...DEFAULT_MOD_FILTERS, group: "mod-riven", ...patch });
const label = (e: RivenEntry) => (e.kind === "riven" ? e.riven.name : `${e.item.name} (Veiled) ×${String(e.count)}`);
const shown = (patch: Partial<ModFilters>) => visibleRivens(CATALOG, cards, veiled, f(patch), ctx).map(label);

describe("riven cards", () => {
  it("takes the backend's names and leaves out unrevealed rivens", () => {
    expect(cards.map((c) => c.name)).toEqual(["Soma Acri-visitis", "Unknown Crita-tis", "Melee Riven Mod"]);
    expect(cards[0]?.subline).toBe("Rifle riven · Madurai");
    expect(cards[2]?.subline).toBe("Melee riven");
  });

  it("shows rank and rerolls, or the state of a revealed riven", () => {
    expect(cards[0] && rivenRows(cards[0])).toEqual([
      { label: "Rank", value: "8/8" },
      { label: "Rerolls", value: "14" },
    ]);
    expect(cards[2] && rivenRows(cards[2])).toEqual([{ label: "State", value: "Challenge to complete" }]);
  });

  it("lists your rivens and the veiled placeholders, not the unveiled placeholders", () => {
    expect(shown({ sort: "az" })).toEqual([
      "Melee Riven Mod",
      "Rifle Riven Mod (Veiled) ×0",
      "Shotgun Riven Mod (Veiled) ×3",
      "Soma Acri-visitis",
      "Unknown Crita-tis",
    ]);
  });

  it("applies owned, incomplete, rank, polarity and search", () => {
    expect(shown({ owned: true, sort: "az" })).not.toContain("Rifle Riven Mod (Veiled) ×0");
    expect(shown({ incomplete: true, sort: "az" })).toEqual(["Melee Riven Mod", "Unknown Crita-tis"]);
    expect(shown({ ranks: [8] })).toEqual(["Soma Acri-visitis"]);
    expect(shown({ ranks: ["unranked"], sort: "az" })).toEqual(["Melee Riven Mod", "Shotgun Riven Mod (Veiled) ×3"]);
    expect(shown({ polarity: ["madurai"] })).toEqual(["Soma Acri-visitis"]);
    expect(shown({ search: "soma" })).toEqual(["Soma Acri-visitis"]);
    expect(shown({ search: "shotgun" })).toEqual(["Shotgun Riven Mod (Veiled) ×3"]);
    expect(shown({ traits: ["augment"] })).toEqual([]);
  });

  it("shows the rivens of a type that changed recently, latest first", () => {
    const recent = new Map([
      [`${BASE}LotusRifleRandomModRare`, { delta: 1, last_changed: 100 }],
      [`${BASE}RawShotgunRandomMod`, { delta: -1, last_changed: 200 }],
    ]);
    const labels = visibleRivens(CATALOG, cards, veiled, f({ recent: true, sort: "recent" }), { ...ctx, recent }).map(label);
    expect(labels).toEqual(["Shotgun Riven Mod (Veiled) ×3", "Soma Acri-visitis"]);
    expect(shown({ recent: true })).toEqual([]);
  });

  it("sorts by count, platinum and name", () => {
    expect(shown({ sort: "qty" })[0]).toBe("Shotgun Riven Mod (Veiled) ×3");
    expect(shown({ sort: "plat" })[0]).toBe("Rifle Riven Mod (Veiled) ×0");
    expect(shown({ sort: "za" })[0]).toBe("Unknown Crita-tis");
  });
});
