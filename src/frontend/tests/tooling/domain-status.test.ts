import { describe, expect, it } from "vitest";
import { cacheAge, cacheDetails, cacheDue, cacheHealth, cacheLabel, stateTone, type CacheStatus } from "../../src/domain/cache";
import { closeActionFrom, minimizeActionFrom } from "../../src/domain/settings";
import { inventoryNotice, lastScanText, memoryStatus, wfmStatus, wfmStatusBlocked } from "../../src/domain/status";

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

describe("wfmStatus", () => {
  it("says when you are not logged in", () => {
    expect(wfmStatus(null)).toMatchObject({ state: "offline", detail: "Not logged in" });
  });
  it("shows the reported status in the site's colours while connected", () => {
    expect(wfmStatus({ connection: "connected", status: "ingame" })).toMatchObject({ state: "ingame", detail: "In game" });
    expect(wfmStatus({ connection: "connected", status: "online" })).toMatchObject({ state: "online", detail: "Online" });
    expect(wfmStatus({ connection: "connected", status: "invisible" })).toMatchObject({ state: "offline", detail: "Invisible" });
    expect(wfmStatus({ connection: "connected", status: "offline" })).toMatchObject({ state: "offline", detail: "Offline" });
  });
  it("shows the connection while there is no report to show", () => {
    expect(wfmStatus({ connection: "connecting", status: "online" })).toMatchObject({ state: "warn", detail: "Connecting…" });
    expect(wfmStatus({ connection: "reconnecting", status: "online" })).toMatchObject({ state: "warn", detail: "Reconnecting…" });
    expect(wfmStatus({ connection: "closed", status: "invisible" })).toMatchObject({ state: "warn", detail: "Not connected" });
  });
});

it("allows setting status on a connected or idle session", () => {
  expect(wfmStatusBlocked("connected")).toBeNull();
  expect(wfmStatusBlocked("idle")).toBeNull();
  expect(wfmStatusBlocked("connecting")).toMatch(/report your status/);
  expect(wfmStatusBlocked("reconnecting")).toMatch(/^Reconnecting/);
  expect(wfmStatusBlocked("closed")).toMatch(/Log in again/);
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

describe("inventory notice", () => {
  const notice = (enabled: boolean, hasInventory: boolean, gameRunning = false) => inventoryNotice({ enabled, hasInventory, gameRunning });

  it("says why there is no inventory, or no new one", () => {
    expect(notice(false, false)).toBe("off-empty");
    expect(notice(false, true)).toBe("off-stale");
    expect(notice(true, false)).toBe("waiting");
    expect(notice(true, false, true)).toBe("waiting-in-game");
    expect(notice(true, true)).toBeNull();
  });

  it("shows no scan time while the scanner is off or nothing was read", () => {
    expect(lastScanText(null, "14:05")).toBe("last scan 14:05");
    expect(lastScanText(null, null)).toBe("last scan not yet");
    expect(lastScanText("waiting", "14:05")).toBe("last scan not yet");
    expect(lastScanText("off-stale", "14:05")).toBe("memory scanner off");
  });
});
