/** Time helpers for world timers. Pure functions; `now` is always passed in. */

const SECOND = 1000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** "2d 3h 4m", "3h 4m 5s" or "4m 5s"; "—" when the time has passed. */
export function formatDuration(ms: number): string {
  if (ms <= 0) return "—";
  const s = Math.floor(ms / SECOND) % 60;
  const m = Math.floor(ms / MINUTE) % 60;
  const h = Math.floor(ms / HOUR) % 24;
  const d = Math.floor(ms / DAY);
  if (d > 0) return `${String(d)}d ${String(h)}h ${String(m)}m`;
  if (h > 0) return `${String(h)}h ${String(m)}m ${String(s)}s`;
  return `${String(m)}m ${String(s)}s`;
}

export function untilExpiry(expiry: string, now: number): number {
  return new Date(expiry).getTime() - now;
}
