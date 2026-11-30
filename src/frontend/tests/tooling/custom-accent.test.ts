import { describe, expect, it } from "vitest";
import { contrast } from "../../src/theme/contrast.ts";
import { accentAdjusted, accentFits, accentFor, customAccent, isHexColor, parseHexColor } from "../../src/theme/customAccent.ts";
import { accentPresets, themes } from "../../src/theme/tokens.ts";

describe("custom accent", () => {
  it("reads hex with or without #, short or long, in any case", () => {
    expect(parseHexColor("#C1874A")).toBe("#c1874a");
    expect(parseHexColor("c1874a")).toBe("#c1874a");
    expect(parseHexColor(" #f80 ")).toBe("#ff8800");
    expect(parseHexColor("#c1874")).toBeNull();
    expect(parseHexColor("orange")).toBeNull();
    expect(isHexColor("#c1874a")).toBe(true);
    expect(isHexColor("#C1874A")).toBe(false);
  });

  it("keeps a colour that is readable on both themes as it is", () => {
    for (const preset of Object.values(accentPresets)) {
      expect(accentFor("dark", preset.dark)).toBe(preset.dark);
      expect(accentFor("light", preset.light)).toBe(preset.light);
    }
  });

  it("lightens on dark and darkens on light only as far as needed", () => {
    const accent = customAccent("#2050a0");
    expect(accent.light).toBe("#2050a0");
    expect(accent.dark).not.toBe("#2050a0");
    expect(accentFits("dark", accent.dark)).toBe(true);
    expect(accentAdjusted(accent)).toBe(true);
    expect(contrast(accent.dark, themes.dark.bg)).toBeGreaterThan(contrast("#2050a0", themes.dark.bg));
  });

  it("finds a readable value for black and white", () => {
    expect(accentFits("dark", customAccent("#000000").dark)).toBe(true);
    expect(accentFits("light", customAccent("#ffffff").light)).toBe(true);
  });
});
