import { expect, it } from "vitest";
import { clampOverlayScale, DEFAULT_SCALES, scalesFrom, withScale } from "../../src/domain/overlayScales";

it("reads saved sizes, keeps them in range and on a 5 % step", () => {
  expect(scalesFrom({ riven: 1.25, relicPick: 9, status: 0.1, relic: "big" })).toEqual({ relic: 1, relicPick: 1.5, riven: 1.25, status: 0.75 });
  expect(scalesFrom(undefined)).toEqual(DEFAULT_SCALES);
  expect(scalesFrom("nope")).toEqual(DEFAULT_SCALES);
  expect(clampOverlayScale(1.02)).toBe(1);
  expect(clampOverlayScale(1.13)).toBe(1.15);
  expect(clampOverlayScale(Number.NaN)).toBe(1);
});

it("changes one overlay's size and leaves the others", () => {
  const scales = { ...DEFAULT_SCALES, riven: 1.2 };
  expect(withScale(scales, "relicPick", 0.8)).toEqual({ ...scales, relicPick: 0.8 });
  expect(withScale(scales, "status", 3)).toEqual({ ...scales, status: 1.5 });
  expect(scales.relicPick).toBe(1);
});
