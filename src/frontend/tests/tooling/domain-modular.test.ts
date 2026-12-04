import { describe, expect, it } from "vitest";
import { clampModularWidth, modularWidthFrom, moveItem, sectionOrderFrom } from "../../src/domain/modular";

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
