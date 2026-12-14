import { describe, expect, it } from "vitest";
import { countUnseenNews, newestNews, newsSeenFrom, newsTime } from "../../src/domain/news.ts";
import type { WsNews } from "../../src/domain/worldstate.types.ts";

const item = (date: string | number): WsNews => ({ message: "", link: "", date, stream: false, primeAccess: false, update: false });
const NOW = 1000;

describe("news", () => {
  it("reads dates as milliseconds or ISO text, and refuses others", () => {
    expect(newsTime(item(500))).toBe(500);
    expect(newsTime(item("1970-01-01T00:00:01Z"))).toBe(1000);
    expect(newsTime(item("soon"))).toBeNull();
    expect(newsTime(item(Number.MAX_SAFE_INTEGER))).toBeNull();
  });

  it("counts the items after the newest seen one", () => {
    const news = [item(300), item(200), item(100)];
    expect(countUnseenNews(news, 0, NOW)).toBe(3);
    expect(countUnseenNews(news, 200, NOW)).toBe(1);
    expect(countUnseenNews(news, newestNews(news, 0, NOW), NOW)).toBe(0);
  });

  it("ignores unreadable and future dates", () => {
    const news = [item("soon"), item(NOW + 1), item(100)];
    expect(countUnseenNews(news, 0, NOW)).toBe(1);
    expect(newestNews(news, 0, NOW)).toBe(100);
  });

  it("never moves the seen date back", () => {
    expect(newestNews([item(100)], 400, NOW)).toBe(400);
    expect(newestNews([], 400, NOW)).toBe(400);
  });

  it("reads a missing or invalid setting as nothing seen", () => {
    expect(newsSeenFrom(undefined)).toBe(0);
    expect(newsSeenFrom("400")).toBe(0);
    expect(newsSeenFrom(400)).toBe(400);
  });
});
