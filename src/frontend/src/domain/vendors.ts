/**
 * Vendors in Inventory: what each vendor and rotating trader sells, with what
 * you own of it and whether you hold the currency. The backend joins it
 * (`src/backend/crates/data/src/vendors.rs`). Pure functions.
 */

import type { ItemStatus } from "./completionist.ts";
import { decodeFields, isBool, isString, isStringOrNull, type PresetCodec } from "./filterPresets.ts";
import type { CardRow } from "./items.ts";

export type VendorCost = {
  /** The currency's item path, or a `/_currency/` or `/_focus/` key. */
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
  /** Whether you hold enough of every currency; null when that is not known. */
  can_afford: boolean | null;
};

/** When a rotating trader is around, and which visit its offers are from. */
export type VendorVisit = {
  /** The current or next visit, in milliseconds since the Unix epoch. */
  activation_ms: number;
  expiry_ms: number;
  location: string;
  /** When the offers were first seen, in seconds since the Unix epoch. */
  offers_seen: number;
  /** Whether the offers are those of the visit above. */
  offers_current: boolean;
};

export type VendorStore = {
  id: string;
  name: string;
  group: string;
  items: VendorItem[];
  complete: number;
  total: number;
  /** For a rotating trader: its visit. */
  visit: VendorVisit | null;
};

/** The sidebar groups in order; a group the backend adds later comes last. */
export const VENDOR_GROUPS: readonly string[] = ["Hubs", "Cetus", "Fortuna", "Necralisk", "Rotating"];

/** The stores in sidebar order: group by group, the backend's order within each. */
export function orderVendors(stores: readonly VendorStore[]): VendorStore[] {
  const rank = (group: string) => {
    const i = VENDOR_GROUPS.indexOf(group);
    return i === -1 ? VENDOR_GROUPS.length : i;
  };
  return stores
    .map((store, i) => ({ store, i }))
    .sort((a, b) => rank(a.store.group) - rank(b.store.group) || a.i - b.i)
    .map(({ store }) => store);
}

/** What the Vendors tab filters on. */
export type VendorFilters = {
  /** The open vendor's id; null opens the first. */
  vendor: string | null;
  search: string;
  missingOnly: boolean;
  /** Only items you hold the currency for. */
  affordableOnly: boolean;
};

export const DEFAULT_VENDOR_FILTERS: VendorFilters = {
  vendor: null,
  search: "",
  missingOnly: false,
  affordableOnly: false,
};

export const vendorPresetCodec: PresetCodec<VendorFilters> = {
  module: "vendors",
  decode: (v) =>
    decodeFields(v, DEFAULT_VENDOR_FILTERS, {
      vendor: isStringOrNull,
      search: isString,
      missingOnly: isBool,
      affordableOnly: isBool,
    }),
  encode: (f) => f,
};

/** The items of a store the filters leave, by name; search matches the name, category or a currency. */
export function filterVendorItems(store: Pick<VendorStore, "items">, filters: Omit<VendorFilters, "vendor">): VendorItem[] {
  const q = filters.search.trim().toLowerCase();
  return store.items
    .filter((item) => !(filters.missingOnly && item.status === "complete"))
    .filter((item) => !filters.affordableOnly || item.can_afford === true)
    .filter(
      (item) =>
        !q ||
        item.name.toLowerCase().includes(q) ||
        item.category.toLowerCase().includes(q) ||
        item.prices.some((p) => p.name?.toLowerCase().includes(q)),
    )
    .sort((a, b) => a.name.localeCompare(b.name));
}

const amount = (cost: Pick<VendorCost, "min" | "max">) =>
  cost.min === cost.max ? cost.min.toLocaleString("en-US") : `${cost.min.toLocaleString("en-US")}–${cost.max.toLocaleString("en-US")}`;

/** The price rows of a card: one per currency, "for 5" on a bundle; "Varies" for a random price. */
export function priceRows(item: Pick<VendorItem, "prices" | "random_price" | "quantity">): CardRow[] {
  const per = item.quantity > 1 ? ` for ${String(item.quantity)}` : "";
  if (item.prices.length === 0) return item.random_price ? [{ label: "Price", value: `Varies${per}` }] : [];
  return item.prices.map((cost) => ({ label: cost.name ?? "Price", value: `${amount(cost)}${per}` }));
}

/** "Wed 12 Mar, 14:00" in the user's time zone. */
const when = (ms: number) =>
  new Date(ms).toLocaleString(undefined, { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

/** The line above a rotating trader's cards: where and until when it is, or when it comes back, and whose offers these are. */
export function visitSummary(visit: VendorVisit, nowMs: number): string {
  const here = visit.activation_ms <= nowMs && nowMs < visit.expiry_ms;
  const where = here ? `At ${visit.location} until ${when(visit.expiry_ms)}` : `Next at ${visit.location} on ${when(visit.activation_ms)}`;
  const offers = visit.offers_current && here ? "these are the current offers" : `offers from the visit seen ${when(visit.offers_seen * 1000)}`;
  return `${where} · ${offers}`;
}
