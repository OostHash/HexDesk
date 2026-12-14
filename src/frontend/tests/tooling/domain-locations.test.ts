import { describe, expect, it } from "vitest";
import { activeLocations, bountyLabel, cycleDetail, payLabel, rotationLabel } from "../../src/domain/locations.ts";
import { getTimerInfo } from "../../src/domain/timers.ts";
import type { WorldState, WsBounty } from "../../src/domain/worldstate.types.ts";

const expiry = "2026-12-14T19:02:54.000Z";
const reset = (jobCount: number): WsBounty => ({ expiry, jobCount, currency: "standing", rotation: null, jobs: [] });
const ws: WorldState = {
  cetus: { expiry, isDay: false },
  bounties: { cetus: reset(7), vallis: reset(1), "entrati-lab": reset(0) },
};

describe("locations", () => {
  it("lists only the locations with a cycle or bounties", () => {
    expect(activeLocations(ws).map((location) => location.id)).toEqual(["cetus", "vallis", "cavia"]);
    expect(activeLocations({})).toEqual([]);
  });

  it("names what follows a cycle", () => {
    expect(cycleDetail("cetus-cycle", ws)).toBe("until Day");
    expect(cycleDetail("cambion-cycle", { cambion: { expiry, active: "fass" } })).toBe("until Vome");
    expect(cycleDetail("cambion-cycle", { cambion: { expiry, active: "vome" } })).toBe("until Fass");
    expect(getTimerInfo("cambion-cycle", { cambion: { expiry, active: "vome" } })).toEqual({ state: "Vome", expiry });
    expect(cycleDetail("duviri-spiral", { duviri: { mood: "Joy", next: "Anger", expiry, upcoming: [] } })).toBe("until Anger");
  });

  it("names a rotation only when it is known", () => {
    expect(rotationLabel("B")).toBe("Rotation B");
    expect(rotationLabel("mixed")).toBe("Mixed rotations");
    expect(rotationLabel(null)).toBeNull();
  });

  it("adds up what the stages pay", () => {
    expect(payLabel([650, 650, 650, 950], "standing")).toBe("2,900 standing in 4 stages");
    expect(payLabel([4], "Mother Tokens")).toBe("4 Mother Tokens in 1 stage");
    expect(payLabel([], "standing")).toBeNull();
  });

  it("shows no count for bounties the worldstate does not list", () => {
    expect(bountyLabel("bounty-cetus", ws)).toBe("7 bounties");
    expect(bountyLabel("bounty-vallis", ws)).toBe("1 bounty");
    expect(bountyLabel("bounty-cavia", ws)).toBe("Bounties");
    expect(getTimerInfo("bounty-cetus", ws)).toEqual({ state: "7 jobs", expiry });
    expect(getTimerInfo("bounty-cavia", ws)).toEqual({ state: "Active", expiry });
    expect(getTimerInfo("bounty-hex", ws)).toBeNull();
  });
});
