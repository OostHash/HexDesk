import { describe, expect, it } from "vitest";
import {
  auctionPrices,
  rollLabel,
  splitSigns,
  toggleCompare,
  toggleRollStat,
  verdictLevel,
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
    const one = toggleRollStat([], "Damage to Grineer");
    expect(one).toEqual([{ name: "Damage to Grineer", value: "", positive: true, useMultiplier: true }]);
    expect(toggleRollStat(one, "Damage to Grineer")).toEqual([]);
    expect(
      splitSigns([
        { name: "A", value: "", positive: true },
        { name: "B", value: "", positive: false },
      ]),
    ).toEqual({ positives: ["A"], negatives: ["B"] });
  });

  it("reads verdicts and labels rolls", () => {
    expect(verdictLevel("GREAT — sell")).toBe("great");
    expect(verdictLevel("MEDIOCRE — reroll")).toBe("mediocre");
    expect(verdictLevel("Unknown")).toBe("bad");
    expect(verdictShort("GOOD — usable")).toBe("GOOD");
    expect(rollLabel("soma prime", new Date(2026, 10, 13))).toBe("Soma prime · 13 Nov 2026");
  });

  it("compares at most two rolls", () => {
    const two = toggleCompare(toggleCompare(new Set(), "a"), "b");
    expect([...toggleCompare(two, "c")]).toEqual(["a", "b"]);
    expect([...toggleCompare(two, "a")]).toEqual(["b"]);
  });
});

describe("selling", () => {
  it("validates auction and direct sale prices", () => {
    expect(auctionPrices({ type: "auction", start: "100", buyout: "50", direct: "", minRep: "" })).toEqual({
      error: "Buyout price must be at least the starting price.",
    });
    expect(auctionPrices({ type: "auction", start: "100", buyout: "", direct: "", minRep: "2" })).toEqual({ start: 100, buyout: null, minRep: 2 });
    expect(auctionPrices({ type: "direct", start: "", buyout: "", direct: "150", minRep: "5" })).toEqual({ start: 150, buyout: 150, minRep: 0 });
    expect(auctionPrices({ type: "direct", start: "", buyout: "", direct: "0", minRep: "" })).toEqual({
      error: "Selling price must be at least 1 platinum.",
    });
  });
});
