import { describe, expect, it } from "vitest";
import {
  EMPTY_SELECTION,
  FISSURE_TIERS,
  groupIds,
  groupWatches,
  missionTypesFor,
  watchesFor,
  boardFissures,
  describeWatch,
  matchesFissureFilter,
  MISSION_TYPES_BY_VARIANT,
  NO_FISSURE_FILTER,
  sameWatches,
  watchFor,
} from "../../src/domain/fissures.ts";
import type { WsFissure } from "../../src/domain/worldstate.types.ts";

const NOW = Date.parse("2026-12-14T18:00:00Z");

const fissure = (id: string, minutes: number, missionType = "Capture"): WsFissure => ({
  id,
  expiry: new Date(NOW + minutes * 60_000).toISOString(),
  node: "",
  missionType,
  enemy: "",
  tier: "Lith",
  tierNum: 1,
  isStorm: false,
  isHard: false,
  active: true,
});

describe("fissures", () => {
  it("joins the modes, leaves out what has ended and puts the one that ends first at the top", () => {
    const board = boardFissures(
      { fissures: [fissure("a", 50), fissure("ended", 0)], spFissures: [fissure("a", 10)], voidStorms: [fissure("c", 30)] },
      NOW,
    );
    expect(board.map((f) => f.key)).toEqual(["hard:a", "storm:c", "normal:a"]);
    expect(boardFissures({}, NOW)).toEqual([]);
  });

  it("filters on mode and mission type", () => {
    const board = boardFissures({ fissures: [fissure("a", 10), fissure("b", 20, "Survival")], spFissures: [fissure("c", 30)] }, NOW);
    const shown = (filter: Parameters<typeof matchesFissureFilter>[1]) => board.filter((f) => matchesFissureFilter(f, filter)).map((f) => f.key);
    expect(shown(NO_FISSURE_FILTER)).toHaveLength(3);
    expect(shown({ mode: "normal", missionType: null })).toEqual(["normal:a", "normal:b"]);
    expect(shown({ mode: "all", missionType: "Capture" })).toEqual(["normal:a", "hard:c"]);
    expect(shown({ mode: "hard", missionType: "Survival" })).toEqual([]);
  });

  it("makes a watch for the next fissure like this one", () => {
    const [first] = boardFissures({ spFissures: [fissure("a", 10)] }, NOW);
    if (!first) throw new Error("the fissure is on the board");
    const watch = watchFor(first);
    expect(watch).toEqual({ tier: "Lith", missionType: "Capture", variant: "hard" });
    expect(describeWatch(watch)).toBe("Lith · Capture · Steel Path");
    expect(describeWatch({ tier: "Axi", missionType: "Any", variant: "any" })).toBe("Axi");

    expect(describeWatch({ tier: "Any", missionType: "Any", variant: "any" })).toBe("Every fissure");
    expect(describeWatch({ tier: "Any", missionType: "Any", variant: "hard" })).toBe("Any · Steel Path");

    const wider = { id: "1", ...watch, variant: "any" as const };
    expect(sameWatches([wider], watch)).toEqual([]);
    expect(sameWatches([wider, { id: "2", ...watch }], watch).map((w) => w.id)).toEqual(["2"]);
  });

  it("makes a watch for every combination of the choices", () => {
    expect(watchesFor(EMPTY_SELECTION)).toEqual([{ tier: "Any", missionType: "Any", variant: "any" }]);
    expect(watchesFor({ tiers: ["Lith", "Axi"], missionTypes: ["Capture", "Survival"], variants: ["hard"] })).toHaveLength(4);
    // Every tier or every mode is the same as any.
    expect(watchesFor({ tiers: FISSURE_TIERS, missionTypes: [], variants: ["normal", "hard", "storm"] })).toEqual([
      { tier: "Any", missionType: "Any", variant: "any" },
    ]);
    // Storms have no Capture and normal fissures no Skirmish.
    expect(watchesFor({ tiers: [], missionTypes: ["Capture", "Skirmish"], variants: ["normal", "storm"] })).toEqual([
      { tier: "Any", missionType: "Capture", variant: "normal" },
      { tier: "Any", missionType: "Skirmish", variant: "storm" },
    ]);
    expect(missionTypesFor(["storm"])).toContain("Skirmish");
    expect(missionTypesFor(["storm"])).not.toContain("Capture");
    expect(missionTypesFor([])).not.toContain("Any");
  });

  it("shows watches that were saved together as one", () => {
    const save = (selection: Parameters<typeof watchesFor>[0], now: number) => {
      const watches = watchesFor(selection);
      return watches.map((watch, i) => ({ ...watch, id: groupIds(watches.length, now)[i] ?? "" }));
    };
    const alone = { id: "w1", tier: "Neo", missionType: "Any", variant: "any" as const };
    const together = save({ tiers: ["Lith", "Meso"], missionTypes: ["Capture", "Rescue", "Spy", "Survival"], variants: ["hard"] }, 5);
    const groups = groupWatches([alone, ...together]);
    expect(groups.map((g) => g.label)).toEqual(["Neo", "Lith, Meso · Capture, Rescue +2 · Steel Path"]);
    expect(groups[1]?.fullLabel).toBe("Lith, Meso · Capture, Rescue, Spy, Survival · Steel Path");
    expect(groups[1]?.ids).toHaveLength(8);

    // Without one of its combinations the group would say too much.
    expect(groupWatches(together.slice(1)).map((g) => g.label)).toHaveLength(7);
    expect(groupIds(1, 5)).toEqual(["5"]);
  });

  it("keeps storm mission types separate", () => {
    expect(MISSION_TYPES_BY_VARIANT.storm).toContain("Skirmish");
    expect(MISSION_TYPES_BY_VARIANT.normal).not.toContain("Skirmish");
  });
});
