import { describe, expect, it } from "vitest";
import { levelText, rewardText } from "../../src/domain/rewards.ts";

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

  it("shows a level range only when both levels are known", () => {
    expect(levelText(10, 15)).toBe("Level 10–15");
    expect(levelText(30, 30)).toBe("Level 30");
    expect(levelText(null, 15)).toBeNull();
  });
});
