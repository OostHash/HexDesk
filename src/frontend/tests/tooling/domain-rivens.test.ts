import { describe, expect, it } from "vitest";
import {
  auctionPrices,
  parseRollStats,
  rollLabel,
  rollStatText,
  splitSigns,
  toggleCompare,
  toggleRollStat,
  verdictShort,
  weaponSuggestions,
} from "../../src/domain/rivens.ts";

describe("analyzer helpers", () => {
  it("suggests up to eight weapons containing the text", () => {
    const list = Array.from({ length: 12 }, (_, i) => `soma ${String(i)}`);
    expect(weaponSuggestions(list, " SOMA ")).toHaveLength(8);
    expect(weaponSuggestions(["soma", "lato"], "at")).toEqual(["lato"]);
    expect(weaponSuggestions(["soma"], "")).toEqual([]);
  });

  it("adds stats as positive, faction damage as a multiplier", () => {
    const grineer = { name: "Damage to Grineer", multiplier: true };
    const one = toggleRollStat([], grineer);
    expect(one).toEqual([{ name: "Damage to Grineer", value: "", positive: true, useMultiplier: true }]);
    expect(toggleRollStat(one, grineer)).toEqual([]);
    expect(toggleRollStat([], { name: "Multishot", multiplier: false })[0]?.useMultiplier).toBe(false);
    expect(
      splitSigns([
        { name: "A", value: "", positive: true },
        { name: "B", value: "", positive: false },
      ]),
    ).toEqual({ positives: ["A"], negatives: ["B"] });
  });

  it("shortens verdicts and labels rolls", () => {
    expect(verdictShort("GOOD — usable")).toBe("GOOD");
    expect(rollLabel("soma prime", new Date(2026, 10, 13))).toBe("Soma prime · 13 Nov 2026");
  });

  it("shows a saved stat as the game does, from the analyzer and the overlay", () => {
    const text = (value: string, positive = true, useMultiplier?: boolean) =>
      parseRollStats(JSON.stringify([{ name: "Stat", value, positive, useMultiplier }])).map(rollStatText)[0];
    // Typed in the analyzer.
    expect(text("112", true, false)).toBe("+112% Stat");
    expect(text("34", false)).toBe("-34% Stat");
    expect(text("-34", false)).toBe("-34% Stat");
    expect(text("0.88", false, true)).toBe("x0.88 Stat");
    // Read by the overlay.
    expect(text("+180%")).toBe("+180% Stat");
    expect(text("-20.5%", false)).toBe("-20.5% Stat");
    expect(text("x1.29")).toBe("x1.29 Stat");
    expect(text("x?")).toBe("x? Stat");
    expect(text("+%")).toBe("+?% Stat");
    expect(text("")).toBe("+Stat");
    // Less recoil is the positive.
    expect(rollStatText({ name: "Recoil", value: "91.1", positive: true })).toBe("-91.1% Recoil");
    expect(rollStatText({ name: "Recoil", value: "45", positive: false })).toBe("+45% Recoil");
    expect(parseRollStats("{}")).toEqual([]);
    expect(parseRollStats("no json")).toEqual([]);
  });

  it("compares at most two rolls", () => {
    const two = toggleCompare(toggleCompare(new Set(), "a"), "b");
    expect([...toggleCompare(two, "c")]).toEqual(["a", "b"]);
    expect([...toggleCompare(two, "a")]).toEqual(["b"]);
  });
});

describe("selling", () => {
  it("reads the sell form as whole platinum and leaves the checks to the backend", () => {
    expect(auctionPrices({ type: "auction", start: "100", buyout: "50", direct: "", minRep: "" })).toEqual({ start: 100, buyout: 50, minRep: 0 });
    expect(auctionPrices({ type: "auction", start: "100", buyout: "", direct: "", minRep: "2" })).toEqual({ start: 100, buyout: null, minRep: 2 });
    expect(auctionPrices({ type: "direct", start: "", buyout: "", direct: "150", minRep: "5" })).toEqual({ start: 150, buyout: 150, minRep: 0 });
    expect(auctionPrices({ type: "direct", start: "", buyout: "", direct: "-3", minRep: "" })).toEqual({ start: 0, buyout: 0, minRep: 0 });
  });
});
