/**
 * Vendors in Inventory: what each vendor and rotating trader sells, with what
 * you own of it and whether you hold the currency. The backend joins it
 * (`src/backend/crates/data/src/vendors.rs`). Pure functions.
 */

import { decodeStoreFilters, type ItemStatus, type ShopAvailability, type StoreStanding } from "./completionist.ts";
import { CREDITS, CREDITS_NAMES } from "./credits.ts";
import { matchSearch } from "./search.ts";
import { decodeFields, isBool, isString, isStringOrNull, oneOf, type PresetCodec, type PresetSettings } from "./filterPresets.ts";
import type { CardRow } from "./items.ts";

export type VendorCost = {
  /** The currency's item path, or a `/_currency/`, `/_focus/` or `/_standing/` key. */
  currency: string;
  name: string | null;
  /** The price, or the lowest it can be when the vendor varies it. */
  min: number;
  max: number;
  /** How much of the currency you hold; null before a scan and for a currency the scan does not count. */
  held: number | null;
};

export type VendorItem = {
  unique_name: string;
  name: string;
  category: string;
  owned: number;
  result_unique: string | null;
  result_owned: number;
  status: ItemStatus;
  /** How many one purchase gives. */
  quantity: number;
  /** Every part of the price; empty when it is random or not known. */
  prices: VendorCost[];
  /** The vendor picks the price from a pool each time. */
  random_price: boolean;
  /** Offered only in some rotations. */
  rotates: boolean;
  purchase_limit: number | null;
  /** The standing rank a standing offer needs, by name; null for other offers. */
  rank: string | null;
  /** The in-game number of that rank; null for other offers and an unknown rank. */
  rank_number: number | null;
  /** Whether you hold enough of every currency and, for a standing offer, have the rank; null when that is not known. */
  can_afford: boolean | null;
};

/** When a rotating trader is around, and which visit its offers are from. */
export type VendorVisit = {
  /** The current or next visit, in milliseconds since the Unix epoch. */
  activation_ms: number;
  expiry_ms: number;
  location: string;
  /** When the offers were first seen, in seconds since the Unix epoch. */
  offers_seen: number | null;
  /** Whether the offers are those of the visit above. */
  offers_current: boolean;
};

export type VendorStore = {
  id: string;
  name: string;
  group: string;
  npc?: string | null;
  location?: string | null;
  availability?: ShopAvailability;
  stock_unverified?: boolean;
  items: VendorItem[];
  complete: number;
  total: number;
  /** For a rotating trader: its visit. */
  visit: VendorVisit | null;
  /** For an NPC that sells for a syndicate's standing: that syndicate. */
  syndicate: string | null;
  /** Your standing with that syndicate; null without one and before a scan read it. */
  standing: StoreStanding | null;
};

/**
 * The hubs in sidebar order, each under the planet or region the star chart
 * lists it on. A store's `group` is its hub; groups without a planet, such as
 * Relays or Events, are top-level groups of their own.
 */
const VENDOR_HUBS: readonly (readonly [hub: string, planet: string])[] = [
  ["Fortuna", "Venus"],
  ["Cetus", "Earth"],
  ["Iron Wake", "Earth"],
  ["Drifter's Camp", "Earth"],
  ["Yuvan Peak", "Earth"],
  ["Maroo's Bazaar", "Mars"],
  ["Necralisk", "Deimos"],
  ["Sanctum Anatomica", "Deimos"],
  ["La Cathédrale", "Deimos"],
  ["Pontis Tower", "Uranus"],
  ["Chrysalith", "Zariman"],
  ["Duviri", "Duviri"],
  ["Höllvania Central Mall", "Höllvania"],
];

/** The sidebar groups in order; a group the backend adds later comes last. */
export const VENDOR_GROUPS: readonly string[] = [
  "Venus",
  "Earth",
  "Mars",
  "Deimos",
  "Uranus",
  "Zariman",
  "Duviri",
  "Höllvania",
  "Relays",
  "Menus",
  "Rotating",
  "Events",
];

/** The sidebar group of a store: its hub's planet, else its own group. */
export const vendorPlanet = (store: Pick<VendorStore, "group">): string => VENDOR_HUBS.find(([hub]) => hub === store.group)?.[1] ?? store.group;

/** A selected sidebar group shares the same filter field as a selected vendor. */
const GROUP_SELECTION_PREFIX = "group:";
export const vendorGroupSelection = (group: string) => `${GROUP_SELECTION_PREFIX}${group}`;
export const vendorSelectionGroup = (selection: string | null): string | null =>
  selection?.startsWith(GROUP_SELECTION_PREFIX) ? selection.slice(GROUP_SELECTION_PREFIX.length) : null;

/** The stores in sidebar order: planet by planet, hub by hub, the backend's order within each. */
export function orderVendors(stores: readonly VendorStore[]): VendorStore[] {
  const rank = (list: readonly string[], value: string) => {
    const i = list.indexOf(value);
    return i === -1 ? list.length : i;
  };
  const hubs = VENDOR_HUBS.map(([hub]) => hub);
  return stores
    .map((store, i) => ({ store, i }))
    .sort(
      (a, b) =>
        rank(VENDOR_GROUPS, vendorPlanet(a.store)) - rank(VENDOR_GROUPS, vendorPlanet(b.store)) ||
        rank(hubs, a.store.group) - rank(hubs, b.store.group) ||
        a.i - b.i,
    )
    .map(({ store }) => store);
}

/** What the Vendors tab filters on. */
export type VendorFilters = {
  /** Selected vendor id, `group:<name>`, or null for all vendors. */
  vendor: string | null;
  /** The item category, such as "Mods" or "Fish"; null for every category. */
  category: string | null;
  search: string;
  /** The offer order; "default" keeps the rank each offer needs, then its name. */
  sort: VendorSort;
  missingOnly: boolean;
  /** Only items you hold the currency for. */
  affordableOnly: boolean;
};

export const VENDOR_SORTS = ["default", "name", "owned"] as const;
export type VendorSort = (typeof VENDOR_SORTS)[number];

export const DEFAULT_VENDOR_FILTERS: VendorFilters = {
  vendor: null,
  category: null,
  search: "",
  sort: "default",
  missingOnly: false,
  affordableOnly: false,
};

export const vendorPresetCodec: PresetCodec<VendorFilters> = {
  module: "vendors",
  decode: (v) =>
    decodeFields(v, DEFAULT_VENDOR_FILTERS, {
      vendor: isStringOrNull,
      category: isStringOrNull,
      search: isString,
      sort: oneOf(VENDOR_SORTS),
      missingOnly: isBool,
      affordableOnly: isBool,
    }),
  encode: (f) => f,
};

/** Whether a search finds an offer by its name, category or a currency, and why. */
export const vendorItemSearchMatch = (item: VendorItem, search: string) =>
  matchSearch(search, [
    { label: "Name", values: [item.name], primary: true },
    { label: "Category", values: [item.category] },
    { label: "Currency", values: item.prices.flatMap((p) => (p.currency === CREDITS ? CREDITS_NAMES : p.name ? [p.name] : [])) },
  ]);

/**
 * The items of a store the filters leave: offers without a rank first, then
 * by the rank they need, then by name. Search matches the name, category or a
 * currency.
 */
export function filterVendorItems(store: Pick<VendorStore, "items">, filters: Omit<VendorFilters, "vendor" | "sort">): VendorItem[] {
  return store.items
    .filter((item) => filters.category === null || item.category === filters.category)
    .filter((item) => !(filters.missingOnly && item.status === "complete"))
    .filter((item) => !filters.affordableOnly || item.can_afford === true)
    .filter((item) => vendorItemSearchMatch(item, filters.search).matched)
    .sort((a, b) => (a.rank_number ?? -1) - (b.rank_number ?? -1) || a.name.localeCompare(b.name));
}

/**
 * Orders vendor offers the way the Sort select asks. "default" keeps the rank
 * each offer needs, then its name; the other sorts compare the cards and fall
 * back to the name, so equal values keep the store order.
 */
export function sortVendorOffers<T extends { item: VendorItem }>(
  offers: readonly T[],
  sort: VendorSort,
  ownedOf: (item: VendorItem) => number = (item) => item.owned,
): T[] {
  const byName = (a: T, b: T) => a.item.name.localeCompare(b.item.name);
  return [...offers].sort((a, b) => {
    if (sort === "name") return byName(a, b);
    if (sort === "owned") return ownedOf(b.item) - ownedOf(a.item) || byName(a, b);
    return (a.item.rank_number ?? -1) - (b.item.rank_number ?? -1) || byName(a, b);
  });
}

const amount = (cost: Pick<VendorCost, "min" | "max">) =>
  cost.min === cost.max ? cost.min.toLocaleString("en-US") : `${cost.min.toLocaleString("en-US")}–${cost.max.toLocaleString("en-US")}`;

/** The price rows of a card: one per currency, "for 5" on a bundle; "Varies" for a random price. `creditsName` is the name Credits are shown under. */
export function priceRows(item: Pick<VendorItem, "prices" | "random_price" | "quantity">, creditsName: string): CardRow[] {
  const per = item.quantity > 1 ? ` for ${String(item.quantity)}` : "";
  if (item.prices.length === 0) return item.random_price ? [{ label: "Price", value: `Varies${per}` }] : [];
  const prices = item.prices.map((cost) => ({
    label: cost.currency === CREDITS ? creditsName : (cost.name ?? "Unidentified currency"),
    value: `${amount(cost)}${per}`,
  }));
  if (item.random_price) prices.push({ label: "Additional cost", value: "Varies" });
  return prices;
}

/** The line above a rotating trader's cards: where and until when it is, or when it comes back, and whose offers these are. `when` writes a time in milliseconds. */
export function visitSummary(visit: VendorVisit, nowMs: number, when: (ms: number) => string, permanent = false): string {
  const here = visit.activation_ms <= nowMs && nowMs < visit.expiry_ms;
  const where = permanent
    ? here
      ? `Current selection until ${when(visit.expiry_ms)}`
      : `Selection window ${when(visit.activation_ms)}–${when(visit.expiry_ms)}`
    : here
      ? `At ${visit.location} until ${when(visit.expiry_ms)}`
      : `Next at ${visit.location} on ${when(visit.activation_ms)}`;
  if (visit.offers_seen === null) return `${where} · offers unverified`;
  if (here && visit.offers_current) return `${where} · these are the current offers`;
  return `${where} · offers from the visit seen ${when(visit.offers_seen * 1_000)}`;
}

/**
 * The syndicates whose store is sold by NPCs, with each NPC's merchant name
 * in the syndicate data and its vendor id
 * (`NPC_STORES` in `src/backend/crates/data/src/vendors.rs`). The Syndicates
 * tab no longer lists them.
 */
export const NPC_SYNDICATES: Readonly<Record<string, ReadonlyArray<readonly [merchant: string, vendor: string]>>> = {
  Ostron: [
    ["Hok", "hok"],
    ["Old Man Suumbaat", "old-man-suumbaat"],
    ["Fisher Hai-Luk", "hai-luk"],
    ["Master Teasonai", "master-teasonai"],
  ],
  "Solaris United": [
    ["Rude Zuud", "rude-zuud"],
    ["Legs", "legs"],
    ["The Business", "the-business"],
    ["Smokefinger", "smokefinger"],
  ],
  Entrati: [
    ["Father", "father"],
    ["Daughter", "daughter"],
    ["Son", "son"],
    ["Otak", "otak"],
  ],
  Necraloid: [["Loid", "loid"]],
  "The Holdfasts": [
    ["Hombask", "hombask"],
    ["Cavalero", "cavalero"],
  ],
  "Kahl's Garrison": [["Chipper", "chipper"]],
};

/**
 * Syndicates presets for a syndicate whose NPCs now sell on the Vendors tab
 * become Vendors presets: for the preset's merchant, or the syndicate's first
 * NPC without one. Category, search and Incomplete carry over; Can buy now
 * becomes Can afford.
 */
export function withVendorPresets(settings: PresetSettings): PresetSettings {
  return {
    ...settings,
    presets: settings.presets.map((p) => {
      if (p.module !== "syndicates") return p;
      const filters = decodeStoreFilters(p.filters);
      const npcs = filters?.syndicate ? NPC_SYNDICATES[filters.syndicate] : undefined;
      if (!filters || !npcs) return p;
      const vendor = npcs.find(([merchant]) => merchant === filters.merchant)?.[1] ?? npcs[0]?.[1] ?? null;
      const moved: VendorFilters = {
        vendor,
        category: filters.category,
        search: filters.search,
        sort: filters.sort === "name" || filters.sort === "owned" ? filters.sort : "default",
        missingOnly: filters.incomplete,
        affordableOnly: filters.canBuyOnly,
      };
      return { ...p, module: "vendors", filters: vendorPresetCodec.encode(moved) };
    }),
  };
}
