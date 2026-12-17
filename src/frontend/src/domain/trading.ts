/**
 * warframe.market trading (Market part 2).
 */

import { formatClockTime } from "./changelog.ts";
import { decodeFields, isString, type PresetCodec } from "./filterPresets.ts";
import type { OrderDetails } from "./market.ts";
import type { ClockFormat } from "./statistics.ts";

export type WfmStatus = "online" | "ingame" | "invisible" | "offline";
export const SETTABLE_STATUSES = ["online", "ingame", "invisible"] as const;
export type SettableStatus = (typeof SETTABLE_STATUSES)[number];
export const isSettable = (s: string): s is SettableStatus => (SETTABLE_STATUSES as readonly string[]).includes(s);
export const STATUS_LABEL: Readonly<Record<WfmStatus, string>> = { online: "Online", ingame: "In game", invisible: "Invisible", offline: "Offline" };

/** Where the backend's connection to warframe.market is. */
export type WfmConnection = "closed" | "idle" | "connecting" | "reconnecting" | "connected";

/** The session as the backend sends it (wfm_get_session and wfm-session). */
export type WfmSessionData = {
  user: string;
  status: string;
  connection: WfmConnection;
  /** When the status ends, in Unix milliseconds; null while it lasts as long as a client is connected. */
  untilMs: number | null;
  /** How long a chosen status lasts, in minutes; null while HexDesk is connected. */
  keepMinutes: number | null;
};

/** The choices for keeping a status, as `KEEP_STATUS_MINUTES` in src/backend/crates/persist/src/settings.rs offers them. */
export const KEEP_STATUS_CHOICES: ReadonlyArray<{ minutes: number | null; label: string }> = [
  { minutes: null, label: "While connected" },
  { minutes: 30, label: "30 minutes" },
  { minutes: 60, label: "1 hour" },
  { minutes: 120, label: "2 hours" },
  { minutes: 240, label: "4 hours" },
];

/** When a status ends, as the local time of day, or null while it lasts as long as a client is connected. */
export function statusUntil(untilMs: number | null, clock: ClockFormat, locale: string): string | null {
  return untilMs == null ? null : formatClockTime(untilMs / 1000, clock, locale);
}

/**
 * One of the player's own orders as the backend sends it (wfm_get_orders): typed and named by
 * `src/backend/crates/market/src/orders.rs`.
 */
export type WfmManagedOrder = {
  id: string;
  itemId: string;
  type: "sell" | "buy";
  platinum: number;
  quantity: number;
  visible: boolean;
  /** The item's name, or "Unknown item" when the backend does not know the item. */
  name: string;
  /** The item's warframe.market slug; null for an unknown item. */
  slug: string | null;
  /** Whether the item is a riven mod; riven orders are listed with the riven auctions. */
  riven: boolean;
} & OrderDetails;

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
} & OrderDetails;

/** One trade whisper in the backend's inbox (`TradeWhisper` in src/backend/crates/market/src/inbox.rs). */
export type Whisper = {
  id: number;
  from: string;
  message: string;
  item: string | null;
  price: number | null;
  /** When it arrived, as the clock showed it. */
  timestamp: string;
  /** When a finished trade answered it (Unix ms). */
  completedAt: number | null;
  /** When the backend takes it out of the inbox (Unix ms). */
  expiresAt: number | null;
  /** What undoes the order change its sale made. */
  revertInfo: RevertInfo | null;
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
  /** The whisper this trade answered, if any. */
  whisper?: Whisper | null;
};

const titleCase = (slug: string) => slug.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());

export function auctionName(a: WfmAuction): { weapon: string; mod: string } {
  const mod = a.item.name ? a.item.name.charAt(0).toUpperCase() + a.item.name.slice(1) : "";
  return { weapon: titleCase(a.item.weapon_url_name), mod };
}

/** "Sell · Rank 5" and "Buy · Radiant": which listing of an item an order is. */
export const orderSummary = (o: WfmManagedOrder): string =>
  [
    o.type === "sell" ? "Sell" : "Buy",
    o.rank === null ? null : `Rank ${String(o.rank)}`,
    o.subtype === null ? null : o.subtype.charAt(0).toUpperCase() + o.subtype.slice(1),
    o.amberStars === null && o.cyanStars === null ? null : `${String(o.amberStars ?? 0)} amber, ${String(o.cyanStars ?? 0)} cyan stars`,
  ]
    .filter((part) => part !== null)
    .join(" · ");

/** Open auctions, visible first. */
export const activeAuctions = (list: readonly WfmAuction[]) => list.filter((a) => !a.is_closed).sort((a, b) => Number(b.visible) - Number(a.visible));

export const auctionPrice = (a: WfmAuction) => (a.is_direct_sell ? (a.buyout_price ?? a.starting_price) : a.starting_price);

// ── Whisper texts ───────────────────────────────────────────────────────────

export const inviteText = (from: string) => `/w ${from} Hi! I'm online, come to my orbiter.`;
export const soldText = (from: string, item?: string | null) => (item ? `/w ${from} ${item} sold! Thank you.` : `/w ${from} Sold! Thank you.`);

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
