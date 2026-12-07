import { describe, expect, it } from "vitest";
import { matchesConcept, matchesSharedFilters, toggleConcept } from "../../src/domain/filterVocabulary";
import { matchSearch, parseSearch } from "../../src/domain/search";

describe("shared filter concepts", () => {
  it("treats neither and both sides as no filter", () => {
    expect(matchesConcept([], true)).toBe(true);
    expect(matchesConcept(["positive", "negative"], false)).toBe(true);
    expect(matchesConcept(["positive", "negative"], null)).toBe(true);
  });

  it("matches exactly one selected side", () => {
    expect(matchesConcept(["positive"], true)).toBe(true);
    expect(matchesConcept(["positive"], false)).toBe(false);
    expect(matchesConcept(["negative"], false)).toBe(true);
    expect(matchesConcept(["negative"], null)).toBe(false);
  });

  it("combines concepts and toggles them independently", () => {
    const owned = toggleConcept({}, "owned", "positive");
    const filters = toggleConcept(owned, "vaulted", "negative");
    expect(matchesSharedFilters(filters, { owned: true, vaulted: false })).toBe(true);
    expect(matchesSharedFilters(filters, { owned: false, vaulted: false })).toBe(false);
    expect(toggleConcept(filters, "owned", "positive").owned).toEqual([]);
  });
});

const fields = [
  { label: "Name", values: ["Rhino Prime Chassis"], primary: true },
  { label: "Category", values: ["Parts"] },
  { label: "Syndicate", values: ["Steel Meridian"] },
];

describe("shared search", () => {
  it("uses AND between words and OR between comma groups", () => {
    expect(parseSearch("rhino parts, steel meridian")).toEqual([
      ["rhino", "parts"],
      ["steel", "meridian"],
    ]);
    expect(matchSearch("rhino parts", fields).matched).toBe(true);
    expect(matchSearch("rhino weapon, steel meridian", fields).matched).toBe(true);
    expect(matchSearch("rhino weapon", fields).matched).toBe(false);
  });

  it("explains matches outside the name", () => {
    expect(matchSearch("rhino", fields)).toEqual({ matched: true, reason: null });
    expect(matchSearch("parts", fields)).toEqual({ matched: true, reason: "Category: Parts" });
    expect(matchSearch("steel meridian", fields)).toEqual({ matched: true, reason: "Syndicate: Steel Meridian" });
  });
});
