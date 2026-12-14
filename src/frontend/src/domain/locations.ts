import { BOUNTY_KEYS, getTimerInfo, type BountyTimerId, type TimerId } from "./timers.ts";
import type { WorldState, WsBounty } from "./worldstate.types.ts";

/** A place with a cycle, bounties or both. Each of the two is a timer of its own, so each can be pinned. */
export type WorldLocation = { id: string; name: string; cycle?: TimerId; bounties?: BountyTimerId };

export const LOCATIONS = [
  { id: "cetus", name: "Cetus", cycle: "cetus-cycle", bounties: "bounty-cetus" },
  { id: "vallis", name: "Orb Vallis", cycle: "vallis-cycle", bounties: "bounty-vallis" },
  { id: "cambion", name: "Cambion Drift", cycle: "cambion-cycle", bounties: "bounty-cambion" },
  { id: "zariman", name: "Zariman", cycle: "zariman-cycle", bounties: "bounty-zariman" },
  { id: "cavia", name: "Cavia", bounties: "bounty-cavia" },
  { id: "hex", name: "Hex", bounties: "bounty-hex" },
  { id: "duviri", name: "Duviri", cycle: "duviri-spiral" },
] as const satisfies readonly WorldLocation[];

export type LocationId = (typeof LOCATIONS)[number]["id"];

/** The locations the worldstate has a cycle or bounties for. */
export const activeLocations = (ws: WorldState): ReadonlyArray<WorldLocation & { id: LocationId }> =>
  LOCATIONS.filter((location: WorldLocation) => [location.cycle, location.bounties].some((id) => id && getTimerInfo(id, ws)));

/** What comes after the current state of a cycle, e.g. "until Night". */
export function cycleDetail(id: TimerId, ws: WorldState): string {
  switch (id) {
    case "cetus-cycle":
      return `until ${ws.cetus?.isDay ? "Night" : "Day"}`;
    case "vallis-cycle":
      return `until ${ws.vallis?.isWarm ? "Cold" : "Warm"}`;
    case "duviri-spiral":
      return ws.duviri ? `until ${ws.duviri.next}` : "";
    case "cambion-cycle":
      return `until ${ws.cambion?.active === "fass" ? "Vome" : "Fass"}`;
    default:
      return "until reset";
  }
}

/** "5 bounties", or "Bounties" when the worldstate does not list them. */
export function bountyLabel(id: BountyTimerId, ws: WorldState): string {
  const count = ws.bounties?.[BOUNTY_KEYS[id]]?.jobCount ?? 0;
  if (count === 0) return "Bounties";
  return count === 1 ? "1 bounty" : `${String(count)} bounties`;
}

/** "Rotation B" or "Mixed rotations"; null when it is not known. */
export function rotationLabel(rotation: WsBounty["rotation"]): string | null {
  if (rotation === null) return null;
  return rotation === "mixed" ? "Mixed rotations" : `Rotation ${rotation}`;
}

/** "1,200 standing in 3 stages"; null when the worldstate does not say. */
export function payLabel(pay: readonly number[], currency: string): string | null {
  if (pay.length === 0) return null;
  const total = pay.reduce((sum, stage) => sum + stage, 0).toLocaleString("en-US");
  return `${total} ${currency} in ${pay.length === 1 ? "1 stage" : `${String(pay.length)} stages`}`;
}
