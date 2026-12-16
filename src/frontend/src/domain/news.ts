import type { WsNews } from "./worldstate.types.ts";

/** When a news item was published, in milliseconds; null when its date cannot be read. */
export function newsTime(item: Pick<WsNews, "date">): number | null {
  const time = new Date(item.date).getTime();
  return Number.isNaN(time) ? null : time;
}

/** The saved `newsSeen` setting: the date of the newest item the player has seen, 0 when there is none. */
export const newsSeenFrom = (value: unknown): number => (typeof value === "number" && Number.isFinite(value) ? value : 0);

/**
 * When the items were published, up to now. A date that cannot be read or
 * lies in the future is left out: once saved as seen, it would hide every
 * item after it.
 */
const publishedTimes = (news: readonly WsNews[], now: number): number[] =>
  news.map(newsTime).filter((time): time is number => time !== null && time <= now);

/**
 * The value to save when the list is shown. It is the date of the newest item
 * and not the current time, so an item that is published before the list is
 * opened but downloaded after it still counts as new.
 */
export const newestNews = (news: readonly WsNews[], seen: number, now: number): number => Math.max(seen, ...publishedTimes(news, now));

/** How many items are newer than the newest one the player has seen. */
export const countUnseenNews = (news: readonly WsNews[], seen: number, now: number): number =>
  publishedTimes(news, now).filter((time) => time > seen).length;
