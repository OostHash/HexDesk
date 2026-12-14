import { describe, expect, it } from "vitest";
import { chanceText, levelText, rewardText } from "../../src/domain/rewards.ts";

describe("rewards", () => {
  it("shows an amount only above one", () => {
    expect(rewardText([])).toBe("");
    expect(
      rewardText([
        { name: "Fieldron", count: 3 },
        { name: "Forma", count: 1 },
      ]),
    ).toBe("3 Fieldron, Forma");
  });

  it("shows a chance with at most two decimals", () => {
    expect(chanceText(0.2)).toBe("20%");
    expect(chanceText(0.1549)).toBe("15.49%");
    expect(chanceText(0.005)).toBe("0.5%");
  });

  it("shows a level range only when both levels are known", () => {
    expect(levelText(10, 15)).toBe("Level 10–15");
    expect(levelText(30, 30)).toBe("Level 30");
    expect(levelText(null, 15)).toBeNull();
  });
});
