import { describe, expect, it } from "vitest";
import { cacheAge, cacheDetails, cacheDue, cacheHealth, cacheLabel, stateTone, type CacheStatus } from "../../src/domain/cache";
import { closeActionFrom, minimizeActionFrom } from "../../src/domain/settings";
import { memoryStatus, wfmStatus } from "../../src/domain/status";
import { connectionBadge } from "../../src/domain/trading";

const cache = (state: CacheStatus["state"], warning: string | null = null): CacheStatus => ({
  state,
  last_success: 0,
  last_attempt: 0,
  next_refresh: null,
  warning,
});

describe("cacheHealth", () => {
  it("is offline with no sources or any source without data", () => {
    expect(cacheHealth({})).toBe("offline");
    expect(cacheHealth({ a: cache("fresh"), b: cache("unavailable") })).toBe("offline");
  });
  it("is stale with any stale source or warning", () => {
    expect(cacheHealth({ a: cache("fresh"), b: cache("stale") })).toBe("stale");
    expect(cacheHealth({ a: cache("fresh", "slow") })).toBe("stale");
  });
  it("is fresh when every source is fresh, cached or refreshing", () => {
    expect(cacheHealth({ a: cache("fresh"), b: cache("cached"), c: cache("refreshing") })).toBe("fresh");
  });
});

describe("cacheDue", () => {
  const now = 1_000_000 * 1000;
  it.each([
    [null, "not scheduled"],
    [1_000_000 - 5, "now"],
    [1_000_000 + 12, "in 12s"],
    [1_000_000 + 5 * 60, "in 5m"],
    [1_000_000 + 3 * 3600, "in 3h"],
    [1_000_000 + 2 * 86_400, "in 2d"],
  ])("%s → %s", (next, expected) => {
    expect(cacheDue(next, now)).toBe(expected);
  });
});

it("lists when the data is from, the last attempt, the next refresh and the warning", () => {
  const now = 1_000_000 * 1000;
  const status: CacheStatus = {
    state: "stale",
    last_success: 1_000_000 - 3600,
    last_attempt: 1_000_000 - 60,
    next_refresh: 1_000_000 + 300,
    warning: "timed out",
  };
  expect(cacheDetails(status, now)).toBe("Data from 1h ago\nLast attempt 1m ago\nNext refresh in 5m\ntimed out");
});

describe("cacheAge", () => {
  const now = 1_000_000 * 1000;
  it.each([
    [null, "never"],
    [1_000_000 - 12, "12s ago"],
    [1_000_000 - 5 * 60, "5m ago"],
    [1_000_000 - 3 * 3600, "3h ago"],
    [1_000_000 - 2 * 86_400, "2d ago"],
    [1_000_000 + 30, "0s ago"],
  ])("%s → %s", (lastUpdated, expected) => {
    expect(cacheAge(lastUpdated, now)).toBe(expected);
  });
});

it("labels known caches and keeps unknown keys", () => {
  expect(cacheLabel("bulk-prices")).toBe("Bulk Prices");
  expect(cacheLabel("new-cache")).toBe("new-cache");
});

it("maps source states to tones", () => {
  expect(stateTone("fresh")).toBe("success");
  expect(stateTone("cached")).toBe("success");
  expect(stateTone("stale")).toBe("warning");
  expect(stateTone("unavailable")).toBe("neutral");
  expect(stateTone("refreshing")).toBe("info");
});

describe("memoryStatus", () => {
  const base = { enabled: true, monitoring: true, gameRunning: false, checking: false };
  it("is OFF when the setting is off", () => {
    expect(memoryStatus({ ...base, enabled: false })).toMatchObject({ state: "disabled", detail: "OFF", canPoke: false });
  });
  it("is Idle while the scanner is not running yet", () => {
    expect(memoryStatus({ ...base, monitoring: false })).toMatchObject({ state: "offline", detail: "Idle" });
  });
  it("is Scanning when the game runs", () => {
    expect(memoryStatus({ ...base, gameRunning: true })).toMatchObject({ state: "online", detail: "Scanning", canPoke: false });
  });
  it("offers a poke without the game, and shows Checking… after it", () => {
    expect(memoryStatus(base)).toMatchObject({ detail: "No Game", canPoke: true });
    expect(memoryStatus({ ...base, checking: true })).toMatchObject({ detail: "Checking…", canPoke: false });
  });
});

it("wfmStatus says whether you are logged in", () => {
  expect(wfmStatus(true)).toMatchObject({ state: "online", detail: "Online" });
  expect(wfmStatus(false)).toMatchObject({ state: "offline", detail: "Not logged in" });
});

describe("connectionBadge", () => {
  it("says when the connection is not up", () => {
    expect(connectionBadge("reconnecting", "online")).toEqual({ tone: "warning", label: "Reconnecting…" });
    expect(connectionBadge("connecting", "online")).toEqual({ tone: "neutral", label: "Connecting…" });
    expect(connectionBadge("closed", "invisible")).toEqual({ tone: "warning", label: "Not connected" });
  });
  it("says Offline only when warframe.market reports it while connected", () => {
    expect(connectionBadge("connected", "offline")).toEqual({ tone: "neutral", label: "Offline" });
    expect(connectionBadge("connected", "online")).toBeNull();
    expect(connectionBadge("connected", "invisible")).toBeNull();
  });
});

describe("close and minimize actions", () => {
  it("ask on close and use the taskbar unless a known choice is stored", () => {
    expect(closeActionFrom(undefined)).toBe("ask");
    expect(closeActionFrom("tray")).toBe("tray");
    expect(closeActionFrom("quit")).toBe("quit");
    expect(closeActionFrom("bogus")).toBe("ask");
    expect(minimizeActionFrom(undefined)).toBe("taskbar");
    expect(minimizeActionFrom("tray")).toBe("tray");
    expect(minimizeActionFrom(true)).toBe("taskbar");
  });
});
