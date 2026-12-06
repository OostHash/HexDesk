import type { VendorCost, VendorItem, VendorStore } from "../../domain/vendors";
import type { Fixture } from "./scenario";

/**
 * Vendors covering every case a card shows: complete, blueprint and missing
 * items, a price in one or two currencies, a varying and a random price, a
 * bundle, a rotating offer, and an affordable, unaffordable and unknown
 * price. Baro is away with remembered offers. Fixed dates, so screenshots do
 * not change from day to day.
 */

const cost = (currency: string, name: string, min: number, max = min, held: number | null = null): VendorCost => ({ currency, name, min, max, held });

const item = (unique_name: string, name: string, category: string, extra: Partial<VendorItem> = {}): VendorItem => ({
  unique_name,
  name,
  category,
  owned: 0,
  result_unique: null,
  result_owned: 0,
  status: "none",
  quantity: 1,
  prices: [],
  random_price: false,
  rotates: false,
  purchase_limit: null,
  can_afford: null,
  ...extra,
});

const ESSENCE = "/Lotus/Types/Items/MiscItems/SteelEssence";
const DUCATS = "/Lotus/Types/Items/MiscItems/PrimeBucks";

const store = (id: string, name: string, group: string, items: VendorItem[], visit: VendorStore["visit"] = null): VendorStore => ({
  id,
  name,
  group,
  items,
  complete: items.filter((i) => i.status === "complete").length,
  total: items.length,
  visit,
});

const vendors: VendorStore[] = [
  store("teshin", "Teshin", "Hubs", [
    item("/Vendors/Teshin/ArmsBlueprint", "Teshin Arms Blueprint", "Blueprints", {
      result_unique: "/Vendors/Teshin/Arms",
      result_owned: 1,
      status: "complete",
      prices: [cost(ESSENCE, "Steel Essence", 15, 15, 40)],
      can_afford: true,
    }),
    item("/Vendors/Teshin/Kuva", "Kuva", "Resources", {
      quantity: 10000,
      prices: [cost(ESSENCE, "Steel Essence", 20, 20, 40)],
      rotates: true,
      purchase_limit: 1,
      can_afford: true,
    }),
    item("/Vendors/Teshin/Adapter", "Primary Arcane Adapter", "Misc", {
      prices: [cost(ESSENCE, "Steel Essence", 50, 50, 40)],
      can_afford: false,
    }),
  ]),
  store("focus-schools", "Focus schools", "Hubs", [
    item("/Vendors/Focus/MaduraiPoster", "Madurai Poster", "Misc", { prices: [cost("/_focus/Madurai", "Madurai Focus", 1_000_000)] }),
  ]),
  store("hai-luk", "Hai-Luk", "Cetus", [
    item("/Vendors/Cetus/Electroplax", "Charc Electroplax", "Fish", {
      quantity: 20,
      prices: [cost("/_currency/Platinum", "Platinum", 5, 10, 8)],
      rotates: true,
      can_afford: false,
    }),
  ]),
  store("acrithis", "Acrithis", "Hubs", [
    item("/Vendors/Acrithis/Ferrite", "Ferrite", "Resources", {
      random_price: true,
      rotates: true,
      purchase_limit: 1,
      owned: 1200,
      status: "complete",
    }),
  ]),
  store(
    "baro",
    "Baro Ki'Teer",
    "Rotating",
    [
      item("/Vendors/Baro/PrimedChamber", "Primed Chamber", "Mods", {
        owned: 1,
        status: "complete",
        prices: [cost(DUCATS, "Orokin Ducats", 350, 350, 900), cost("/_currency/Credits", "Credits", 110_000, 110_000, 2_000_000)],
        can_afford: true,
      }),
      item("/Vendors/Baro/PrismaGrakata", "Prisma Grakata", "Primary", {
        prices: [cost(DUCATS, "Orokin Ducats", 500, 500, 900), cost("/_currency/Credits", "Credits", 300_000, 300_000, 2_000_000)],
        can_afford: true,
      }),
    ],
    {
      activation_ms: Date.UTC(2030, 0, 17, 13, 0, 0),
      expiry_ms: Date.UTC(2030, 0, 19, 13, 0, 0),
      location: "Kronia Relay (Saturn)",
      offers_seen: Date.UTC(2030, 0, 3, 13, 5, 0) / 1000,
      offers_current: false,
    },
  ),
];

export const vendorStores: Fixture<VendorStore[]> = { default: () => vendors, empty: () => [] };
