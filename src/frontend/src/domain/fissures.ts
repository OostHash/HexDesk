import type { FissureVariant } from "./worldstate.types.ts";

/** A saved fissure watch (persisted in settings as `fissureWatches`). */
export type FissureWatch = {
  id: string;
  tier: string;
  missionType: string;
  variant: "any" | FissureVariant;
};

export const WATCH_TIERS = ["Any", "Omnia", "Lith", "Meso", "Neo", "Axi", "Requiem"] as const;

export const WATCH_VARIANTS: ReadonlyArray<{ value: FissureWatch["variant"]; label: string }> = [
  { value: "any", label: "Any" },
  { value: "normal", label: "Normal" },
  { value: "hard", label: "Steel Path" },
  { value: "storm", label: "Storm" },
];

const STAR_CHART = [
  "Any",
  "Rescue",
  "Capture",
  "Defense",
  "Survival",
  "Excavation",
  "Interception",
  "Disruption",
  "Sabotage",
  "Spy",
  "Mobile Defense",
  "Extermination",
  "Assassination",
  "Assault",
  "Void Cascade",
  "Void Flood",
  "Alchemy",
];

/** Mission types per variant (storms are Railjack: a different pool). */
export const MISSION_TYPES_BY_VARIANT: Readonly<Record<FissureWatch["variant"], readonly string[]>> = {
  any: [...STAR_CHART, "Skirmish", "Volatile"],
  normal: STAR_CHART,
  hard: STAR_CHART,
  storm: ["Any", "Skirmish", "Volatile", "Defense", "Extermination", "Sabotage", "Assassination"],
};

const isWatch = (value: unknown): value is FissureWatch =>
  typeof value === "object" &&
  value !== null &&
  typeof (value as FissureWatch).id === "string" &&
  typeof (value as FissureWatch).tier === "string" &&
  typeof (value as FissureWatch).missionType === "string" &&
  typeof (value as FissureWatch).variant === "string";

/** Valid watches from the settings file (`fissureWatches`). */
export const watchesFrom = (raw: unknown): FissureWatch[] => (Array.isArray(raw) ? raw.filter(isWatch) : []);

/** Sorted copy by tier (Lith → Requiem). */
export function sortByTier<T extends { tierNum: number }>(list: readonly T[]): T[] {
  return [...list].sort((a, b) => a.tierNum - b.tierNum);
}

/** Domain colour name per relic tier, for --hex-tone. */
export function tierTone(tier: string): "tier-lith" | "tier-meso" | "tier-neo" | "tier-axi" | "tier-requiem" | "tier-omnia" | null {
  switch (tier) {
    case "Lith":
      return "tier-lith";
    case "Meso":
      return "tier-meso";
    case "Neo":
      return "tier-neo";
    case "Axi":
      return "tier-axi";
    case "Requiem":
      return "tier-requiem";
    case "Omnia":
      return "tier-omnia";
    default:
      return null;
  }
}

/** An active fissure a watch matches (get_watched_fissures). */
export type WatchedFissure = {
  id: string;
  tier: string;
  tierNum: number;
  missionType: string;
  node: string;
  enemy: string;
  /** Unix milliseconds. */
  expiryMs: number;
  variant: FissureVariant;
};
