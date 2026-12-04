import { describe, expect, it } from "vitest";
import { clockFormatFrom, fmtK, moveTracked, orderTracked, share, signed, trackCandidates } from "../../src/domain/statistics.ts";

describe("formatting", () => {
  it("formats with thousands separators below 10K and K above", () => {
    expect(fmtK(9_999)).toBe("9,999");
    expect(fmtK(12_450)).toBe("12.4K");
    expect(signed(-40)).toBe("-40");
    expect(signed(0)).toBe("+0");
    expect(share(50, 200)).toBe(0.25);
    expect(share(-5, 200)).toBe(0);
    expect(clockFormatFrom("12h")).toBe("12h");
    expect(clockFormatFrom(1)).toBe("auto");
  });
});

describe("tracked items", () => {
  it("finds untracked items: exact, then starts-with, then A–Z", () => {
    const catalog = [
      { unique_name: "a", name: "Ferrite Ore" },
      { unique_name: "b", name: "Alloy Ferrite" },
      { unique_name: "c", name: "Ferrite" },
      { unique_name: "d", name: "Ferrite Cell" },
    ];
    expect(trackCandidates(catalog, new Set(["d"]), "ferrite").map((c) => c.name)).toEqual(["Ferrite", "Ferrite Ore", "Alloy Ferrite"]);
    expect(trackCandidates(catalog, new Set(), " ")).toEqual([]);
  });

  it("orders cards and moves them", () => {
    const items = ["x", "y", "z"].map((id) => ({ unique_name: id, display_name: id, added_at: "" }));
    expect(orderTracked(items, ["z", "x"]).map((i) => i.unique_name)).toEqual(["z", "x", "y"]);
    expect(moveTracked(items, ["z", "x"], "y", -1)).toEqual(["z", "y", "x"]);
    expect(moveTracked(items, [], "x", -1)).toEqual(["x", "y", "z"]);
  });
});
