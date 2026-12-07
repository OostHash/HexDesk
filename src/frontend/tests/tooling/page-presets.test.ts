import { describe, expect, it } from "vitest";
import { DEFAULT_SYNDICATE_FILTERS, labPresetCodec, syndicatePresetCodec, withLabPresets } from "../../src/domain/completionist.ts";
import { decodeFields, isBool, isString, parsePresetSettings, type PresetCodec } from "../../src/domain/filterPresets.ts";
import { DEFAULT_MOD_FILTERS, DEFAULT_SET_FILTERS, modPresetCodec, setPresetCodec } from "../../src/domain/market.ts";
import { DEFAULT_PLANNER_FILTERS, plannerPresetCodec } from "../../src/domain/relics.ts";
import { DEFAULT_LISTING_FILTERS, listingPresetCodec } from "../../src/domain/trading.ts";

/** Stored as JSON in the settings file, so a round trip goes through JSON too. */
const roundTrip = <F>(codec: PresetCodec<F>, filters: NoInfer<F>) => codec.decode(JSON.parse(JSON.stringify(codec.encode(filters))));

describe("page presets", () => {
  it("read fields over the defaults and reject invalid values", () => {
    const defaults = { search: "", owned: false };
    const checks = { search: isString, owned: isBool };
    expect(decodeFields({ owned: true }, defaults, checks)).toEqual({ search: "", owned: true });
    expect(decodeFields({ owned: "yes" }, defaults, checks)).toBeNull();
    expect(decodeFields(["owned"], defaults, checks)).toBeNull();
    // Fields the page does not know are dropped.
    expect(decodeFields({ search: "x", extra: 1 }, defaults, checks)).toEqual({ search: "x", owned: false });
  });

  it("keep every filter and the sort of each page", () => {
    expect(roundTrip(setPresetCodec, { ...DEFAULT_SET_FILTERS, group: "Warframes", ducatSpares: true, vault: ["vaulted"], sort: "ducats" })).toEqual({
      ...DEFAULT_SET_FILTERS,
      group: "Warframes",
      ducatSpares: true,
      vault: ["vaulted"],
      sort: "ducats",
    });
    const mods = {
      ...DEFAULT_MOD_FILTERS,
      group: "arcanes",
      rarity: ["Rare"],
      traits: ["augment" as const],
      ranks: [10, "unranked" as const],
      sort: "plat" as const,
    };
    expect(roundTrip(modPresetCodec, mods)).toEqual(mods);
    const syndicates = {
      ...DEFAULT_SYNDICATE_FILTERS,
      syndicate: "Ostron",
      merchant: "Fisher Hai-Luk",
      rank: "Neutral",
      search: "lure",
      sort: "standing" as const,
      incomplete: true,
      canBuyOnly: true,
    };
    expect(roundTrip(syndicatePresetCodec, syndicates)).toEqual(syndicates);
    // A preset saved before Can buy now existed reads with it off.
    const older = { syndicate: "Ostron", merchant: null, rank: null, search: "", missingOnly: true };
    expect(syndicatePresetCodec.decode(older)).toEqual({ ...DEFAULT_SYNDICATE_FILTERS, syndicate: "Ostron", incomplete: true });
    const planner = {
      ...DEFAULT_PLANNER_FILTERS,
      metric: "ducat" as const,
      squad: 4 as const,
      eras: ["lith", "axi"],
      sort: { id: "intact", desc: false },
    };
    expect(roundTrip(plannerPresetCodec, planner)).toEqual(planner);
    expect(roundTrip(plannerPresetCodec, { ...DEFAULT_PLANNER_FILTERS, sort: null })?.sort).toBeNull();
    expect(roundTrip(listingPresetCodec, { search: "soma" })).toEqual({ search: "soma" });
  });

  it("refuse stored filters that do not fit the page", () => {
    expect(setPresetCodec.decode({ group: "Boats" })).toBeNull();
    expect(setPresetCodec.decode({ built: ["mine"] })).toBeNull();
    expect(modPresetCodec.decode({ ranks: [-1] })).toBeNull();
    expect(syndicatePresetCodec.decode({ syndicate: 3 })).toBeNull();
    expect(syndicatePresetCodec.decode({ sort: "plat" })).toBeNull();
    expect(plannerPresetCodec.decode({ squad: 5 })).toBeNull();
    expect(plannerPresetCodec.decode({ eras: ["Lith"] })).toBeNull();
    expect(plannerPresetCodec.decode({ sort: { id: "radiant" } })).toBeNull();
    expect(listingPresetCodec.decode({ search: 1 })).toBeNull();
  });

  it("give an older preset the defaults for filters added later", () => {
    expect(setPresetCodec.decode({ search: "ash" })).toEqual({ ...DEFAULT_SET_FILTERS, search: "ash" });
    expect(syndicatePresetCodec.decode({})).toEqual(DEFAULT_SYNDICATE_FILTERS);
    expect(listingPresetCodec.decode({})).toEqual(DEFAULT_LISTING_FILTERS);
  });

  it("are kept by the settings file under their own module", () => {
    const modules = ["sets", "mods", "syndicates", "labs", "planner", "market"];
    const settings = parsePresetSettings({ presets: modules.map((module, i) => ({ id: module, name: module, module, createdAt: i, filters: {} })) });
    expect(settings.presets.map((p) => p.module)).toEqual(modules);
  });

  it("list a store preset under Labs when its store is a research lab", () => {
    const stored = (id: string, module: string, syndicate: string | null) => ({ id, name: id, module, createdAt: 0, filters: { syndicate } });
    const settings = withLabPresets(
      parsePresetSettings({
        presets: [stored("lab", "syndicates", "Tenno Lab"), stored("meridian", "syndicates", "Steel Meridian"), stored("any", "syndicates", null)],
      }),
    );
    expect(settings.presets.map((p) => [p.id, p.module])).toEqual([
      ["lab", "labs"],
      ["meridian", "syndicates"],
      ["any", "syndicates"],
    ]);
    expect(labPresetCodec.decode(settings.presets[0]?.filters)).toEqual({ ...DEFAULT_SYNDICATE_FILTERS, syndicate: "Tenno Lab" });
  });
});
