/**
 * Statistics: trade report and tracked item quantities.
 */

import { CREDITS, matchesCredits } from "./credits.ts";

export type Trade = {
  id: number;
  timestamp: string;
  with_player: string;
  direction: "sold" | "bought" | "traded-out" | "traded-in";
  item_name: string;
  item_url: string;
  quantity: number;
  platinum: number;
  source: string;
  notes: string;
  session_id: string;
  trade_type: string;
};

export type TopItem = {
  name: string;
  url_name: string;
  unique_name?: string | null;
  unit_price: number;
  daily_volume: number;
  total_value_7d: number;
};
export type TopProgress = { completed: number; total: number; refreshing: boolean };
export type TrackedItem = { unique_name: string; display_name: string; added_at: string };
export type SnapshotPoint = { date: string; quantity: number; change: number };

// ── Trades ──────────────────────────────────────────────────────────────────

export type Period = 7 | 30 | 90 | "all";
export const PERIODS: ReadonlyArray<{ value: Period; label: string }> = [
  { value: 7, label: "7 days" },
  { value: 30, label: "30 days" },
  { value: 90, label: "90 days" },
  { value: "all", label: "All" },
];

/** Platinum in and out. */
export type Totals = { revenue: number; expenses: number; profit: number };
export type CategoryStat = Totals & { category: string };
export type ItemStat = { item_name: string; quantity: number; total_plat: number };

export type TradeSession = {
  sessionId: string;
  withPlayer: string;
  tradeType: "sale" | "purchase" | "trade";
  givenItems: Array<{ name: string; qty: number }>;
  givenPlat: number;
  receivedItems: Array<{ name: string; qty: number }>;
  receivedPlat: number;
  timestamp: string;
};

/** The trade report of one period (get_trade_report). */
export type TradeReport = {
  /** Trades in the period. */
  count: number;
  /** Trades in all. */
  all_count: number;
  totals: Totals;
  /** Most profit first. */
  categories: CategoryStat[];
  top_sold: ItemStat[];
  top_bought: ItemStat[];
  top_traded: ItemStat[];
  /** Newest first. */
  sessions: TradeSession[];
};

/** Days in a period; null for all. */
export const periodDays = (period: Period): number | null => (period === "all" ? null : period);

/** "12,450" below 10 000, "12.5K" above. */
export const fmtK = (n: number) => (Math.abs(n) >= 10_000 ? `${(n / 1000).toFixed(1)}K` : n.toLocaleString("en-US"));
export const signed = (n: number) => `${n >= 0 ? "+" : ""}${fmtK(n)}`;

/** Bar length relative to the largest value in the list (0–1). */
export const share = (value: number, max: number) => (max > 0 ? Math.max(0, value) / max : 0);

export type ClockFormat = "auto" | "12h" | "24h";
export const clockFormatFrom = (v: unknown): ClockFormat => (v === "12h" || v === "24h" ? v : "auto");

export function formatWhen(iso: string, locale: string, clock: ClockFormat): string {
  const date = new Date(iso);
  const time: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit", ...(clock === "auto" ? {} : { hour12: clock === "12h" }) };
  return `${date.toLocaleDateString(locale, { month: "short", day: "numeric", year: "numeric" })} ${date.toLocaleTimeString(locale, time)}`;
}

// ── Item report ─────────────────────────────────────────────────────────────

export type Timeframe = 7 | 30 | 90 | "all";

/** A tracked item's quantities over a timeframe with their figures (get_snapshot_report). */
export type SnapshotReport = {
  points: SnapshotPoint[];
  current: number | null;
  avg_per_day: number | null;
  total: number | null;
};

/** Up to 20 untracked catalogue items: exact match, then starts-with, then A–Z. */
export function trackCandidates<T extends { unique_name: string; name: string }>(
  catalog: readonly T[],
  tracked: ReadonlySet<string>,
  query: string,
): T[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const rank = (n: string) => (n === q ? 0 : n.startsWith(q) ? 1 : 2);
  return catalog
    .filter((c) => !tracked.has(c.unique_name) && (c.name.toLowerCase().includes(q) || (c.unique_name === CREDITS && matchesCredits(q))))
    .sort((a, b) => rank(a.name.toLowerCase()) - rank(b.name.toLowerCase()) || a.name.localeCompare(b.name))
    .slice(0, 20);
}

/** Saved order first; new items keep their backend order at the end. */
export function orderTracked(items: readonly TrackedItem[], order: readonly string[]): TrackedItem[] {
  const pos = (id: string) => {
    const i = order.indexOf(id);
    return i === -1 ? Number.MAX_SAFE_INTEGER : i;
  };
  return [...items].sort((a, b) => pos(a.unique_name) - pos(b.unique_name));
}

/** Moves one item up or down; returns the full new order. */
export function moveTracked(items: readonly TrackedItem[], order: readonly string[], id: string, direction: -1 | 1): string[] {
  const ids = orderTracked(items, order).map((t) => t.unique_name);
  const from = ids.indexOf(id);
  const to = from + direction;
  if (from === -1 || to < 0 || to >= ids.length) return ids;
  const next = [...ids];
  const [moved] = next.splice(from, 1);
  if (moved !== undefined) next.splice(to, 0, moved);
  return next;
}
