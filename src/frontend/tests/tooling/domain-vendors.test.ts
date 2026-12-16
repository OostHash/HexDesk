import { describe, expect, it } from "vitest";
import {
  DEFAULT_VENDOR_FILTERS,
  filterVendorItems,
  orderVendors,
  vendorPlanet,
  priceRows,
  sortVendorOffers,
  vendorPresetCodec,
  visitSummary,
  withVendorPresets,
  type VendorItem,
  type VendorStore,
  type VendorVisit,
} from "../../src/domain/vendors.ts";

const item = (i: Partial<VendorItem>): VendorItem => ({
  unique_name: "/x",
  name: "X",
  category: "Misc",
  owned: 0,
  result_unique: null,
  result_owned: 0,
  status: "none",
  quantity: 1,
  prices: [],
  random_price: false,
  rotates: false,
  purchase_limit: null,
  rank: null,
  rank_number: null,
  can_afford: null,
  ...i,
});

const store = (id: string, group: string): VendorStore => ({
  id,
  name: id,
  group,
  items: [],
  complete: 0,
  total: 0,
  visit: null,
  syndicate: null,
  standing: null,
});

describe("vendors", () => {
  it("orders vendors by planet, then hub, and keeps the backend order within one", () => {
    const ordered = orderVendors([
      store("baro", "Rotating"),
      store("chipper", "Drifter's Camp"),
      store("hai-luk", "Cetus"),
      store("teshin", "Relays"),
      store("x", "Elsewhere"),
      store("ticker", "Fortuna"),
      store("loid", "Sanctum Anatomica"),
      store("nakak", "Cetus"),
    ]);
    expect(ordered.map((s) => s.id)).toEqual(["ticker", "hai-luk", "nakak", "chipper", "loid", "teshin", "baro", "x"]);
    expect(ordered.map(vendorPlanet)).toEqual(["Venus", "Earth", "Earth", "Earth", "Deimos", "Relays", "Rotating", "Elsewhere"]);
  });

  it("shows each part of a price, a range, a bundle and a random price", () => {
    const essence = { currency: "/Essence", name: "Steel Essence", min: 15, max: 15, held: null };
    const credits = { currency: "/_currency/Credits", name: "Credits", min: 110_000, max: 110_000, held: null };
    expect(priceRows(item({ prices: [essence, credits] }), "Credits")).toEqual([
      { label: "Steel Essence", value: "15" },
      { label: "Credits", value: "110,000" },
    ]);
    expect(priceRows(item({ prices: [essence, credits] }), "Höllars").map((row) => row.label)).toEqual(["Steel Essence", "Höllars"]);
    expect(priceRows(item({ quantity: 20, prices: [{ currency: "/p", name: "Platinum", min: 5, max: 10, held: null }] }), "Credits")).toEqual([
      { label: "Platinum", value: "5–10 for 20" },
    ]);
    expect(priceRows(item({ random_price: true }), "Credits")).toEqual([{ label: "Price", value: "Varies" }]);
    expect(priceRows(item({}), "Credits")).toEqual([]);
    expect(priceRows(item({ prices: [{ ...essence, name: null }] }), "Credits")).toEqual([{ label: "Unidentified currency", value: "15" }]);
  });

  it("filters on missing, affordable and a search over name, category and currency, sorted by name", () => {
    const items = [
      item({ name: "Kuva", category: "Resources", status: "complete", can_afford: true }),
      item({ name: "Adapter", prices: [{ currency: "/e", name: "Steel Essence", min: 50, max: 50, held: 10 }], can_afford: false }),
      item({ name: "Arms", can_afford: true }),
    ];
    const names = (f: Partial<typeof DEFAULT_VENDOR_FILTERS>) => filterVendorItems({ items }, { ...DEFAULT_VENDOR_FILTERS, ...f }).map((i) => i.name);
    expect(names({})).toEqual(["Adapter", "Arms", "Kuva"]);
    expect(names({ missingOnly: true })).toEqual(["Adapter", "Arms"]);
    expect(names({ affordableOnly: true })).toEqual(["Arms", "Kuva"]);
    expect(names({ category: "Resources" })).toEqual(["Kuva"]);
    expect(names({ search: "essence" })).toEqual(["Adapter"]);
    expect(names({ search: "resour" })).toEqual(["Kuva"]);
    expect(names({ search: "essence steel" })).toEqual(["Adapter"]);
    expect(names({ search: "kuva, arms" })).toEqual(["Arms", "Kuva"]);
    items.push(item({ name: "Sands", prices: [{ currency: "/_currency/Credits", name: "Credits", min: 1, max: 1, held: null }] }));
    for (const search of ["credits", "höllars", "bits"]) expect(names({ search }), search).toEqual(["Sands"]);
  });

  it("lists offers without a rank first, then by the rank they need", () => {
    const items = [item({ name: "Bait", rank_number: 5 }), item({ name: "Spear", rank_number: 0 }), item({ name: "Fish" })];
    expect(filterVendorItems({ items }, DEFAULT_VENDOR_FILTERS).map((i) => i.name)).toEqual(["Fish", "Spear", "Bait"]);
  });

  it("orders offers by the selected sort", () => {
    const offers = [
      { store: store("a", "Hubs"), item: item({ name: "Zeta", rank_number: 1, owned: 0 }) },
      { store: store("b", "Hubs"), item: item({ name: "Alpha", rank_number: 2, owned: 3 }) },
      { store: store("c", "Hubs"), item: item({ name: "Beta", owned: 1 }) },
    ];
    const names = (sort: Parameters<typeof sortVendorOffers>[1]) => sortVendorOffers(offers, sort).map((offer) => offer.item.name);
    expect(names("default")).toEqual(["Beta", "Zeta", "Alpha"]);
    expect(names("name")).toEqual(["Alpha", "Beta", "Zeta"]);
    expect(names("owned")).toEqual(["Alpha", "Beta", "Zeta"]);
  });

  it("says where a rotating trader is and which visit its offers are from", () => {
    const when = (ms: number) => `time ${String(ms)}`;
    const visit: VendorVisit = {
      activation_ms: 1_000_000,
      expiry_ms: 2_000_000,
      location: "Kronia Relay (Saturn)",
      offers_seen: 500,
      offers_current: true,
    };
    expect(visitSummary(visit, 1_500_000, when)).toMatch(/^At Kronia Relay \(Saturn\) until .+ · these are the current offers$/);
    expect(visitSummary({ ...visit, offers_current: false }, 500_000, when)).toMatch(
      /^Next at Kronia Relay \(Saturn\) on .+ · offers from the visit seen .+$/,
    );
  });

  it("keeps every filter in a preset and refuses filters of another shape", () => {
    const filters = { vendor: "teshin", category: "Mods", search: "kuva", sort: "owned" as const, missingOnly: true, affordableOnly: true };
    expect(vendorPresetCodec.decode(JSON.parse(JSON.stringify(vendorPresetCodec.encode(filters))))).toEqual(filters);
    expect(vendorPresetCodec.decode({ vendor: 3 })).toBeNull();
    expect(vendorPresetCodec.decode({ search: "x" })).toEqual({ ...DEFAULT_VENDOR_FILTERS, search: "x" });
  });

  it("moves presets of a syndicate sold by NPCs to the Vendors tab", () => {
    const preset = (id: string, filters: unknown) => ({ id, name: id, module: "syndicates" as const, createdAt: 1, filters });
    const stores = { syndicate: null, merchant: null, rank: null, search: "", missingOnly: false, canBuyOnly: false };
    const moved = withVendorPresets({
      restorePreviousFiltersOnPresetClick: false,
      presets: [
        preset("fisher", {
          ...stores,
          syndicate: "Ostron",
          merchant: "Fisher Hai-Luk",
          search: "bait",
          canBuyOnly: true,
          category: "Fish",
          sort: "owned",
        }),
        preset("ostron", { ...stores, syndicate: "Ostron", missingOnly: true }),
        preset("meridian", { ...stores, syndicate: "Steel Meridian" }),
      ],
    }).presets;
    expect(moved.map((p) => [p.module, p.filters])).toEqual([
      ["vendors", { vendor: "hai-luk", category: "Fish", search: "bait", sort: "owned", missingOnly: false, affordableOnly: true }],
      ["vendors", { vendor: "hok", category: null, search: "", sort: "default", missingOnly: true, affordableOnly: false }],
      ["syndicates", { ...stores, syndicate: "Steel Meridian" }],
    ]);
  });
});
