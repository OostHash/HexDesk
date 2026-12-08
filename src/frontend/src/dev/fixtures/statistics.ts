import type {
  ItemStat,
  SnapshotPoint,
  SnapshotReport,
  TopItem,
  Totals,
  TrackedItem,
  Trade,
  TradeReport,
  TradeSession,
} from "../../domain/statistics";
import type { Fixture } from "./scenario";

/**
 * Statistics around the fixed test date 2026-11-12: trade sessions of every
 * kind (sale, purchase, trade, a legacy row), a mod with rank stars, a
 * loss-making category, the top-items list, and two tracked items with
 * snapshots (one without any yet).
 */
const day = (n: number, h = 18) => new Date(Date.UTC(2026, 10, 12 - n, h, 0)).toISOString();
const STAR = String.fromCharCode(0xe000);

let id = 0;
const row = (p: Partial<Trade> & Pick<Trade, "direction" | "item_name" | "platinum">): Trade => ({
  id: ++id,
  timestamp: day(1),
  with_player: "Tenno",
  item_url: "",
  quantity: 1,
  source: "eelog",
  notes: "",
  session_id: "",
  trade_type: "sale",
  ...p,
});

export const TRADES: Trade[] = [
  row({
    session_id: "s1",
    timestamp: day(0, 20),
    with_player: "Buyer1",
    direction: "sold",
    item_name: "Nova Prime Set",
    platinum: 180,
    trade_type: "sale",
  }),
  row({
    session_id: "s2",
    timestamp: day(1),
    with_player: "Buyer2",
    direction: "sold",
    item_name: `Serration${STAR.repeat(10)}`,
    platinum: 14,
    trade_type: "sale",
  }),
  row({
    session_id: "s3",
    timestamp: day(2),
    with_player: "Seller1",
    direction: "bought",
    item_name: "Arcane Energize",
    platinum: 45,
    quantity: 2,
    trade_type: "purchase",
  }),
  row({
    session_id: "s4",
    timestamp: day(3),
    with_player: "Friend",
    direction: "traded-out",
    item_name: "Braton Prime Barrel",
    platinum: 0,
    trade_type: "trade",
  }),
  row({
    session_id: "s4",
    timestamp: day(3),
    with_player: "Friend",
    direction: "traded-in",
    item_name: "Lith B1 Relic",
    platinum: 0,
    trade_type: "trade",
  }),
  row({
    session_id: "s5",
    timestamp: day(5),
    with_player: "Buyer3",
    direction: "sold",
    item_name: "Rifle Riven Mod (Veiled)",
    platinum: 25,
    quantity: 3,
    trade_type: "sale",
  }),
  row({
    session_id: "s6",
    timestamp: day(8),
    with_player: "Seller2",
    direction: "bought",
    item_name: "Soma Prime Set",
    platinum: 120,
    trade_type: "purchase",
  }),
  row({ timestamp: day(12), with_player: "OldBuyer", direction: "sold", item_name: "Ash Prime Systems Blueprint", platinum: 30 }),
  row({
    session_id: "s7",
    timestamp: day(45),
    with_player: "Buyer4",
    direction: "sold",
    item_name: "Nova Prime Set",
    platinum: 170,
    trade_type: "sale",
  }),
];

export const TOP_ITEMS: TopItem[] = [
  { name: "Arcane Energize", url_name: "arcane_energize", unit_price: 45, daily_volume: 310.4, total_value_7d: 97_776 },
  { name: "Nova Prime Set", url_name: "nova_prime_set", unit_price: 180, daily_volume: 42, total_value_7d: 52_920 },
  { name: "Primed Continuity", url_name: "primed_continuity", unit_price: 55, daily_volume: 88, total_value_7d: 33_880 },
  { name: "Serration", url_name: "serration", unit_price: 12, daily_volume: 160, total_value_7d: 13_440 },
  { name: "Soma Prime Set", url_name: "soma_prime_set", unit_price: 120, daily_volume: 12.5, total_value_7d: 10_500 },
  { name: "Blind Rage", url_name: "blind_rage", unit_price: 18, daily_volume: 30, total_value_7d: 3_780 },
];

const initialTracked = (): TrackedItem[] => [
  { unique_name: "/Res/Ferrite", display_name: "Ferrite", added_at: "2026-10-01T00:00:00Z" },
  { unique_name: "/Res/OrokinCell", display_name: "Orokin Cell", added_at: "2026-10-01T00:00:00Z" },
  { unique_name: "/Res/Plastids", display_name: "Plastids", added_at: "2026-11-12T00:00:00Z" },
];

function series(start: number, step: (i: number) => number, days: number): SnapshotPoint[] {
  const out: SnapshotPoint[] = [];
  let q = start;
  for (let i = days; i >= 0; i--) {
    const change = out.length === 0 ? 0 : step(i);
    q += change;
    out.push({ date: new Date(Date.UTC(2026, 10, 12 - i)).toISOString().slice(0, 10), quantity: q, change });
  }
  return out;
}

const SNAPSHOTS: Record<string, SnapshotPoint[]> = {
  "/Res/Ferrite": series(9_000, (i) => (i % 5 === 0 ? -400 : 120 + (i % 3) * 40), 40),
  "/Res/OrokinCell": series(30, (i) => (i % 4 === 0 ? 2 : -1), 20),
  "/Res/Plastids": [],
};

let tracked = initialTracked();

export function resetMockStatistics() {
  tracked = initialTracked();
}

/**
 * The trade report as the backend works it out (`hexdesk-data`), here from
 * the fixture trades, so the mock Statistics screen shows real-looking figures.
 */
function mockTradeReport(days: number | null): TradeReport {
  const clean = (name: string) => {
    const rank = name.match(/[\uE000-\uF8FF]/gu)?.length ?? 0;
    const bare = name.replace(/[\uE000-\uF8FF\p{Cc}]/gu, "").trim();
    return rank > 0 ? `${bare} (R${String(rank)})` : bare;
  };
  const since = days === null ? null : Date.now() - days * 86_400_000;
  const rows = TRADES.filter((t) => since === null || new Date(t.timestamp).getTime() >= since).map((t) => ({ ...t, item_name: clean(t.item_name) }));
  const isOut = (t: Trade) => t.direction === "sold" || t.direction === "traded-out";
  const value = (t: Trade) => t.platinum * t.quantity;
  const sum = (list: readonly Trade[]): Totals => {
    const revenue = list.filter(isOut).reduce((s, t) => s + value(t), 0);
    const expenses = list.filter((t) => !isOut(t)).reduce((s, t) => s + value(t), 0);
    return { revenue, expenses, profit: revenue - expenses };
  };
  const category = (name: string) => {
    const n = name.toLowerCase();
    if (n.includes("riven")) return "Riven";
    if (n.includes("arcane")) return "Arcane";
    if (n.includes("relic")) return "Relic";
    if (n.includes("prime")) return "Prime";
    if (/ set$/.test(n)) return "Set";
    if (/\bmod\b/.test(n)) return "Mod";
    return "Other";
  };
  const byCategory = new Map<string, Trade[]>();
  for (const t of rows) byCategory.set(category(t.item_name), [...(byCategory.get(category(t.item_name)) ?? []), t]);
  const aggregate = (list: readonly Trade[]): ItemStat[] => {
    const map = new Map<string, ItemStat>();
    for (const t of list) {
      const cur = map.get(t.item_name) ?? { item_name: t.item_name, quantity: 0, total_plat: 0 };
      cur.quantity += t.quantity;
      cur.total_plat += value(t);
      map.set(t.item_name, cur);
    }
    return [...map.values()];
  };
  const top = (list: ItemStat[], byQty = false) =>
    list.sort((a, b) => b.total_plat - a.total_plat || (byQty ? b.quantity - a.quantity : 0)).slice(0, 7);
  const bySession = new Map<string, Trade[]>();
  const sessions: TradeSession[] = [];
  for (const t of rows) {
    if (t.session_id) bySession.set(t.session_id, [...(bySession.get(t.session_id) ?? []), t]);
    else {
      const sold = t.direction === "sold";
      const bought = t.direction === "bought";
      sessions.push({
        sessionId: String(t.id),
        withPlayer: t.with_player,
        tradeType: bought ? "purchase" : "sale",
        givenItems: sold ? [{ name: t.item_name, qty: t.quantity }] : [],
        givenPlat: bought ? t.platinum : 0,
        receivedItems: bought ? [{ name: t.item_name, qty: t.quantity }] : [],
        receivedPlat: sold ? t.platinum : 0,
        timestamp: t.timestamp,
      });
    }
  }
  for (const [sessionId, list] of bySession) {
    const first = list[0];
    if (!first) continue;
    const items = (dirs: readonly string[]) => list.filter((r) => dirs.includes(r.direction)).map((r) => ({ name: r.item_name, qty: r.quantity }));
    const plat = (dir: string) => list.filter((r) => r.direction === dir).reduce((s, r) => s + r.platinum, 0);
    sessions.push({
      sessionId,
      withPlayer: first.with_player,
      tradeType: first.trade_type === "purchase" ? "purchase" : first.trade_type === "trade" ? "trade" : "sale",
      givenItems: items(["sold", "traded-out"]),
      receivedItems: items(["bought", "traded-in"]),
      receivedPlat: plat("sold"),
      givenPlat: plat("bought"),
      timestamp: first.timestamp,
    });
  }
  return {
    count: rows.length,
    all_count: TRADES.length,
    totals: sum(rows),
    categories: [...byCategory].map(([c, list]) => ({ category: c, ...sum(list) })).sort((a, b) => b.profit - a.profit),
    top_sold: top(aggregate(rows.filter(isOut))),
    top_bought: top(aggregate(rows.filter((t) => !isOut(t)))),
    top_traded: top(aggregate(rows), true),
    sessions: sessions.sort((a, b) => new Date(b.timestamp).getTime() - new Date(a.timestamp).getTime()),
  };
}

/** A tracked item's report as the backend gives it; the backend filters the days. */
function mockSnapshotReport(uniqueName: string, days: number | null): SnapshotReport {
  const all = SNAPSHOTS[uniqueName] ?? [];
  const cutoff = new Date();
  if (days !== null) cutoff.setDate(cutoff.getDate() - days);
  const cut = cutoff.toISOString().slice(0, 10);
  const points = days === null ? all : all.filter((p) => p.date >= cut);
  const last = points[points.length - 1];
  if (!last) return { points, current: null, avg_per_day: null, total: null };
  if (points.length < 2) return { points, current: last.quantity, avg_per_day: null, total: null };
  const total = points.slice(1).reduce((s, p) => s + p.change, 0);
  return { points, current: last.quantity, avg_per_day: Math.round(total / (points.length - 1)) || 0, total };
}

export const statisticsFixtures = {
  get_wfm_top_items: { default: () => TOP_ITEMS, empty: () => [] } satisfies Fixture<TopItem[]>,
  get_tracked_items: { default: () => tracked, empty: () => [] } satisfies Fixture<TrackedItem[]>,
  add_tracked_item: {
    alwaysDefault: true,
    default: ({ uniqueName, displayName }) => {
      tracked = [...tracked, { unique_name: uniqueName, display_name: displayName, added_at: "2026-11-12T12:00:00Z" }];
      return null;
    },
  } satisfies Fixture<null, { uniqueName: string; displayName: string }>,
  remove_tracked_item: {
    alwaysDefault: true,
    default: ({ uniqueName }) => {
      tracked = tracked.filter((t) => t.unique_name !== uniqueName);
      return null;
    },
  } satisfies Fixture<null, { uniqueName: string }>,
  get_trade_report: {
    default: ({ days }) => mockTradeReport(days),
    empty: () => ({
      count: 0,
      all_count: 0,
      totals: { revenue: 0, expenses: 0, profit: 0 },
      categories: [],
      top_sold: [],
      top_bought: [],
      top_traded: [],
      sessions: [],
    }),
  } satisfies Fixture<TradeReport, { days: number | null }>,
  get_snapshot_report: { default: ({ uniqueName, days }) => mockSnapshotReport(uniqueName, days) } satisfies Fixture<
    SnapshotReport,
    { uniqueName: string; days: number | null }
  >,
  get_system_locale: { alwaysDefault: true, default: () => "en-GB" } satisfies Fixture<string>,
};
