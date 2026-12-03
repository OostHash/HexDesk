import { expect, it } from "vitest";
import { comboName, PREVIEW_VIEW, rivenSummary, savedRollLabel, verdictText, weaponTitle } from "../../src/domain/rivenOverlay";

it("sums up a view for the log", () => {
  expect(rivenSummary({ kind: "scanning", rollCount: 2 })).toBe("scanning, roll 2");
  expect(rivenSummary(PREVIEW_VIEW)).toBe("Tenora Prime: 4 stats, GOOD — usable");
});

it("writes the verdict as a sentence", () => {
  expect(verdictText("GOOD — usable")).toBe("Good — usable");
  expect(verdictText("GREAT")).toBe("Great");
});

it("names a combination by its stats", () => {
  expect(comboName({ matched: ["Multishot"], missing: ["Base Damage / Status Chance"] })).toBe("Multishot + Base Damage / Status Chance");
});

it("titles the weapon and labels a saved roll", () => {
  expect(weaponTitle("tenora prime")).toBe("Tenora Prime");
  expect(weaponTitle("")).toBe("Riven Analyzer");
  expect(savedRollLabel("tenora prime", 4, new Date(2026, 10, 12))).toBe("Tenora prime · Roll #4 · 12 Nov");
});
