import { describe, expect, it } from "vitest";
import { activeLocations, bountyLabel, cycleDetail } from "../../src/domain/locations.ts";
import { getTimerInfo } from "../../src/domain/timers.ts";
import type { WorldState } from "../../src/domain/worldstate.types.ts";

const expiry = "2026-12-14T19:02:54.000Z";
const ws: WorldState = {
  cetus: { expiry, isDay: false },
  bounties: { cetus: { expiry, jobCount: 7 }, vallis: { expiry, jobCount: 1 }, "entrati-lab": { expiry, jobCount: 0 } },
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
    expect(cycleDetail("duviri-spiral", { duviri: { mood: "Joy", next: "Anger", expiry } })).toBe("until Anger");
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
