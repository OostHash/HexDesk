/** Backend data sources (src/backend/src/cache.rs), shown in the header's Data chip. */

/** Loaded from disk, fresh, stale after a failed refresh, without data, or refreshing now. */
export type CacheState = "cached" | "fresh" | "stale" | "unavailable" | "refreshing";

export type CacheStatus = {
  state: CacheState;
  /** Unix seconds of the data shown; null when there is none. */
  last_success: number | null;
  /** Unix seconds a refresh last finished, successful or not. */
  last_attempt: number | null;
  /** Unix seconds the next refresh is due. */
  next_refresh: number | null;
  /** Why the last refresh failed. */
  warning: string | null;
};

export type CacheStatuses = Readonly<Record<string, CacheStatus>>;

export type CacheHealth = "fresh" | "stale" | "offline";

/** Any source without data → offline; any stale source or warning → stale; none known → offline. */
export function cacheHealth(statuses: CacheStatuses): CacheHealth {
  const values = Object.values(statuses);
  if (values.length === 0) return "offline";
  if (values.some((s) => s.state === "unavailable")) return "offline";
  if (values.some((s) => s.state === "stale" || s.warning)) return "stale";
  return "fresh";
}

/** "12s ago", "5m ago", "3h ago", "2d ago" or "never". */
export function cacheAge(lastUpdated: number | null, nowMs: number): string {
  if (lastUpdated == null) return "never";
  const secs = Math.max(0, Math.floor(nowMs / 1000) - lastUpdated);
  if (secs < 60) return `${String(secs)}s ago`;
  if (secs < 3600) return `${String(Math.floor(secs / 60))}m ago`;
  if (secs < 86_400) return `${String(Math.floor(secs / 3600))}h ago`;
  return `${String(Math.floor(secs / 86_400))}d ago`;
}

const CACHE_LABEL: Readonly<Record<string, string>> = {
  worldstate: "Worldstate",
  "worldstate-names": "Worldstate Names",
  "bounty-cycle": "Bounty Cycle",
  incursions: "Steel Path Incursions",
  arbitrations: "Arbitrations",
  news: "News",
  "bulk-prices": "Bulk Prices",
  catalogue: "Catalogue",
  "market-items": "Market Items",
  "riven-db": "Riven DB",
  "image-manifest": "Image Manifest",
  "export-names": "Export Names",
  "wfm-top": "WFM Top Items",
};

export const cacheLabel = (key: string): string => CACHE_LABEL[key] ?? key;

/** "in 12s", "in 5m", "in 3h", "in 2d", "now" when due, or "not scheduled". */
export function cacheDue(nextRefresh: number | null, nowMs: number): string {
  if (nextRefresh == null) return "not scheduled";
  const secs = nextRefresh - Math.floor(nowMs / 1000);
  if (secs <= 0) return "now";
  if (secs < 60) return `in ${String(secs)}s`;
  if (secs < 3600) return `in ${String(Math.floor(secs / 60))}m`;
  if (secs < 86_400) return `in ${String(Math.floor(secs / 3600))}h`;
  return `in ${String(Math.floor(secs / 86_400))}d`;
}

/** The facts behind a source's badge, one per line. */
export function cacheDetails(status: CacheStatus, nowMs: number): string {
  return [
    `Data from ${cacheAge(status.last_success, nowMs)}`,
    `Last attempt ${cacheAge(status.last_attempt, nowMs)}`,
    `Next refresh ${cacheDue(status.next_refresh, nowMs)}`,
    ...(status.warning ? [status.warning] : []),
  ].join("\n");
}

/** Fresh and cached are fine, stale is a warning, unavailable means no data. */
export function stateTone(state: CacheState): "success" | "warning" | "neutral" | "info" {
  if (state === "stale") return "warning";
  if (state === "unavailable") return "neutral";
  if (state === "refreshing") return "info";
  return "success";
}
