/**
 * warframe.market trading (Market part 2).
 */

import { decodeFields, isString, type PresetCodec } from "./filterPresets.ts";

export type WfmStatus = "online" | "ingame" | "invisible" | "offline";
export const SETTABLE_STATUSES = ["online", "ingame", "invisible"] as const;
export type SettableStatus = (typeof SETTABLE_STATUSES)[number];
export const isSettable = (s: string): s is SettableStatus => (SETTABLE_STATUSES as readonly string[]).includes(s);
export const STATUS_LABEL: Readonly<Record<WfmStatus, string>> = { online: "Online", ingame: "In game", invisible: "Invisible", offline: "Offline" };

export type WfmManagedOrder = {
  id: string;
  itemId?: string;
  rank?: number;
  type: "sell" | "buy";
  platinum: number;
  quantity: number;
  visible: boolean;
  item?: { slug?: string; urlName?: string; url_name?: string; en?: { item_name: string }; i18n?: { en?: { name: string } } };
};

export type WfmAuction = {
  id: string;
  starting_price: number;
  buyout_price: number | null;
  top_bid: number | null;
  bids: number;
  is_closed: boolean;
  is_direct_sell: boolean;
  visible: boolean;
  item: { weapon_url_name: string; name: string; mod_rank?: number; re_rolls?: number };
};

export type RevertInfo = {
  orderId: string;
  itemId: string;
  platinum: number;
  originalQty: number;
  newQty: number;
  visible: boolean;
  modRank?: number;
};

export type Whisper = {
  /** Local id (the backend sends none). */
  id: string;
  from: string;
  message: string;
  item?: string;
  price?: number;
  timestamp: string;
  completedAt?: number;
  revertInfo?: RevertInfo;
};

/** The order changes of one sale (wfm-listing-changes). */
export type ListingChanges = { withPlayer: string; changes: ListingChange[] };

export type ListingChange = {
  id: string;
  timestamp: number;
  action: "decreased" | "completed";
  itemName: string;
  withPlayer: string;
  platinum: number;
  oldQty: number;
  newQty: number;
  revertInfo?: RevertInfo;
  reverted?: boolean;
};

export type TradeCompleted = {
  withPlayer: string;
  tradeType: "sale" | "purchase" | "trade";
  offeredItems: Array<{ name: string; qty: number }>;
  /** Present on the real event (EE.log); the whisper handling does not need them. */
  sessionId?: string;
  offeredPlat?: number;
  receivedItems?: Array<{ name: string; qty: number }>;
  receivedPlat?: number;
  /** RFC 3339. */
  timestamp?: string;
};

const titleCase = (slug: string) => slug.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());

/** Display name from whichever field the WFM API filled. */
export function orderName(o: WfmManagedOrder, itemNames: ReadonlyMap<string, string>): string {
  return (
    o.item?.i18n?.en?.name ??
    o.item?.en?.item_name ??
    o.item?.urlName ??
    o.item?.url_name ??
    (o.item?.slug ? titleCase(o.item.slug) : null) ??
    (o.itemId ? itemNames.get(o.itemId) : undefined) ??
    "—"
  );
}

export function isRivenOrder(o: WfmManagedOrder, itemNames: ReadonlyMap<string, string>): boolean {
  const url = (o.item?.urlName ?? o.item?.url_name ?? o.item?.slug ?? "").toLowerCase();
  return url.includes("riven") || orderName(o, itemNames).toLowerCase().includes("riven");
}

export function auctionName(a: WfmAuction): { weapon: string; mod: string } {
  const mod = a.item.name ? a.item.name.charAt(0).toUpperCase() + a.item.name.slice(1) : "";
  return { weapon: titleCase(a.item.weapon_url_name), mod };
}

/** Open auctions, visible first. */
export const activeAuctions = (list: readonly WfmAuction[]) => list.filter((a) => !a.is_closed).sort((a, b) => Number(b.visible) - Number(a.visible));

export const auctionPrice = (a: WfmAuction) => (a.is_direct_sell ? (a.buyout_price ?? a.starting_price) : a.starting_price);

// ── Whisper texts ───────────────────────────────────────────────────────────

export const inviteText = (from: string) => `/w ${from} Hi! I'm online, come to my orbiter.`;
export const soldText = (from: string, item?: string) => (item ? `/w ${from} ${item} sold! Thank you.` : `/w ${from} Sold! Thank you.`);

/** Completed whispers stay as a "ghost" for five minutes. */
export const GHOST_MS = 5 * 60_000;
export const pruneGhosts = (list: readonly Whisper[], now: number) =>
  list.filter((w) => w.completedAt === undefined || now - w.completedAt < GHOST_MS);

/** Marks the first open whisper from this player completed; returns null if none. */
export function completeWhisper(list: readonly Whisper[], player: string, now: number): { list: Whisper[]; whisper: Whisper } | null {
  const idx = list.findIndex((w) => w.completedAt === undefined && w.from.toLowerCase() === player.toLowerCase());
  const found = list[idx];
  if (!found) return null;
  const whisper = { ...found, completedAt: now };
  return { list: list.map((w, i) => (i === idx ? whisper : w)), whisper };
}

// ── Listing updates after a sale (the backend makes them) ──────────────────

export const revertHint = (r: RevertInfo) =>
  r.newQty > 0 ? `WFM quantity ${String(r.originalQty)} → ${String(r.newQty)}` : `WFM listing sold (was ×${String(r.originalQty)})`;

export const MAX_CHANGES = 50;

/** What Market → Listings filters on. */
export type ListingFilters = { search: string };

export const DEFAULT_LISTING_FILTERS: ListingFilters = { search: "" };

/** Market → Listings presets, under the stored module name "market". */
export const listingPresetCodec: PresetCodec<ListingFilters> = {
  module: "market",
  decode: (v) => decodeFields(v, DEFAULT_LISTING_FILTERS, { search: isString }),
  encode: (f) => f,
};
