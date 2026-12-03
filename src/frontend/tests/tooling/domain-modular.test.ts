import { describe, expect, it } from "vitest";
import { clampModularWidth, modularWidthFrom, moveItem, sectionOrderFrom, watchedFissures } from "../../src/domain/modular";
import type { WsFissure } from "../../src/domain/worldstate.types";

describe("section order", () => {
  it("keeps known ids, drops unknown and duplicates, appends missing", () => {
    expect(sectionOrderFrom(["timers", "bogus", "timers", "tracking"])).toEqual(["timers", "tracking", "favorites", "fissures"]);
    expect(sectionOrderFrom(undefined)).toEqual(["tracking", "favorites", "timers", "fissures"]);
  });
});

it("moves an item one place and leaves the ends alone", () => {
  expect(moveItem(["a", "b", "c"], 1, -1)).toEqual(["b", "a", "c"]);
  expect(moveItem(["a", "b", "c"], 2, 1)).toEqual(["a", "b", "c"]);
});

it("keeps the docked width within 160–500 and the window", () => {
  expect(clampModularWidth(600, 2000)).toBe(500);
  expect(clampModularWidth(100, 2000)).toBe(160);
  expect(clampModularWidth(400, 900)).toBe(318);
  expect(modularWidthFrom("x")).toBe(240);
});

it("lists fissures that match a watch, by tier, with their variant", () => {
  const f = (id: string, tier: string, tierNum: number, missionType: string): WsFissure => ({
    id,
    tier,
    tierNum,
    missionType,
    node: "N",
    enemy: "E",
    expiry: "",
    isStorm: false,
    isHard: false,
    active: true,
  });
  const ws = { fissures: [f("1", "Meso", 2, "Defense"), f("2", "Lith", 1, "Capture")], spFissures: [f("3", "Neo", 3, "Defense")] };
  const watches = [{ id: "w", tier: "Any", missionType: "Defense", variant: "any" as const }];
  expect(watchedFissures(ws, watches).map((m) => [m.fissure.id, m.variant])).toEqual([
    ["1", "normal"],
    ["3", "hard"],
  ]);
  expect(watchedFissures(ws, [])).toEqual([]);
});
