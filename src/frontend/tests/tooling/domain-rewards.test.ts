import { describe, expect, it } from "vitest";
import { chanceText, countMissing, levelText, missingLabel, rewardText } from "../../src/domain/rewards.ts";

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

  it("counts a missing reward once, however many stages give it", () => {
    const reward = (unique_name: string, missing: boolean) => ({ unique_name, name: "", category: null, count: 1, chance: 1, missing });
    const stages = [
      { name: "Stage 1", rewards: [reward("/a", true), reward("/b", false)] },
      { name: "Final Stage", rewards: [reward("/a", true), reward("/c", true)] },
    ];
    expect(countMissing([stages, stages, undefined])).toBe(2);
    expect(countMissing([])).toBe(0);
    expect(missingLabel(1)).toBe("1 missing reward");
    expect(missingLabel(2)).toBe("2 missing rewards");
  });

  it("shows a level range only when both levels are known", () => {
    expect(levelText(10, 15)).toBe("Level 10–15");
    expect(levelText(30, 30)).toBe("Level 30");
    expect(levelText(null, 15)).toBeNull();
  });
});
