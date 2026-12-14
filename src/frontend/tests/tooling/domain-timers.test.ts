import { describe, expect, it } from "vitest";
import { MISSION_TYPES_BY_VARIANT, sortByTier } from "../../src/domain/fissures.ts";
import { formatDuration, sharesExpiry } from "../../src/domain/time.ts";
import { getTimerInfo, normalizeFavorites, normalizeTimerId } from "../../src/domain/timers.ts";
import type { WsFissure } from "../../src/domain/worldstate.types.ts";

describe("formatDuration", () => {
  it.each([
    [0, "—"],
    [-5, "—"],
    [65_000, "1m 5s"],
    [3_725_000, "1h 2m 5s"],
    [90_061_000, "1d 1h 1m"],
  ])("%d ms → %s", (ms, text) => {
    expect(formatDuration(ms)).toBe(text);
  });
});

describe("sharesExpiry", () => {
  const reset = "2026-12-21T00:00:00Z";
  it.each([
    ["2026-12-21T00:00:00.000Z", reset, true],
    ["2026-12-20T23:59:59Z", reset, true],
    ["2026-12-20T17:00:00Z", reset, false],
    ["not a date", reset, false],
    [reset, undefined, false],
  ])("%s and %s → %s", (expiry, shared, expected) => {
    expect(sharesExpiry(expiry, shared)).toBe(expected);
  });
});

describe("timer ids", () => {
  it("maps the old duviri-cycle id to duviri-spiral", () => {
    expect(normalizeTimerId("duviri-cycle")).toBe("duviri-spiral");
    expect(normalizeFavorites(["duviri-cycle", "duviri-spiral", "sortie", "unknown"])).toEqual(["duviri-spiral", "sortie"]);
  });

  it("reads the clock timers from the backend's worldstate", () => {
    const ws = {
      duviri: { mood: "Joy", next: "Anger", expiry: "2023-03-22T04:00:00.000Z" },
      dailyReset: { expiry: "2026-11-12T00:00:00.000Z" },
      weeklyReset: { expiry: "2026-11-16T00:00:00.000Z" },
    };
    expect(getTimerInfo("duviri-spiral", ws)).toEqual({ state: "Joy", expiry: "2023-03-22T04:00:00.000Z" });
    expect(getTimerInfo("daily-reset", ws)).toEqual({ state: "UTC 00:00", expiry: "2026-11-12T00:00:00.000Z" });
    expect(getTimerInfo("weekly-reset", ws)).toEqual({ state: "Monday", expiry: "2026-11-16T00:00:00.000Z" });
    expect(getTimerInfo("duviri-spiral", {})).toBeNull();
    expect(getTimerInfo("sortie", {})).toBeNull();
  });
});

const fissure = (tier: string, missionType = "Capture"): WsFissure => ({
  id: tier,
  expiry: "",
  node: "",
  missionType,
  enemy: "",
  tier,
  tierNum: ["Lith", "Meso", "Neo", "Axi", "Requiem", "Omnia"].indexOf(tier) + 1,
  isStorm: false,
  isHard: false,
  active: true,
});

describe("fissure lists", () => {
  it("sorts by tier and keeps storm mission types separate", () => {
    expect(sortByTier([fissure("Axi"), fissure("Lith")]).map((f) => f.tier)).toEqual(["Lith", "Axi"]);
    expect(MISSION_TYPES_BY_VARIANT.storm).toContain("Skirmish");
    expect(MISSION_TYPES_BY_VARIANT.normal).not.toContain("Skirmish");
  });
});
