import type { Refinement } from "./relics.ts";
import { untilExpiry } from "./time.ts";
import type { FissureVariant, WorldState, WsFissure, WsStorm } from "./worldstate.types.ts";

/** A saved fissure watch (persisted in settings as `fissureWatches`). */
export type FissureWatch = {
  id: string;
  tier: string;
  missionType: string;
  variant: "any" | FissureVariant;
};

/** The relic tiers, in the order of the board. */
export const FISSURE_TIERS = ["Lith", "Meso", "Neo", "Axi", "Requiem", "Omnia"] as const;

/** A watch that is not saved yet. */
export type NewWatch = Omit<FissureWatch, "id">;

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

const variantLabel = (variant: FissureWatch["variant"]) => WATCH_VARIANTS.find((v) => v.value === variant)?.label ?? variant;

/** Whether a watch matches every fissure. One that was saved keeps working, but a new one cannot be made. */
export const matchesEverything = (watch: NewWatch): boolean => watch.tier === "Any" && watch.missionType === "Any" && watch.variant === "any";

/** "Lith · Capture · Normal", without the mission and mode that match anything. */
export const describeWatch = (watch: NewWatch): string =>
  matchesEverything(watch)
    ? "Every fissure"
    : [watch.tier, watch.missionType === "Any" ? null : watch.missionType, watch.variant === "any" ? null : variantLabel(watch.variant)]
        .filter(Boolean)
        .join(" · ");

/** The saved watches for the same tier, mission and mode. */
export const sameWatches = (watches: readonly FissureWatch[], watch: NewWatch): FissureWatch[] =>
  watches.filter((w) => w.tier === watch.tier && w.missionType === watch.missionType && w.variant === watch.variant);

/** Several tiers, missions and modes at once. An empty list matches any. */
export type WatchSelection = { tiers: readonly string[]; missionTypes: readonly string[]; variants: readonly FissureVariant[] };

export const EMPTY_SELECTION: WatchSelection = { tiers: [], missionTypes: [], variants: [] };

const ALL_VARIANTS: readonly FissureVariant[] = ["normal", "hard", "storm"];

/** The modes of a selection as a watch saves them: every mode is the same as any. */
const savedVariants = (variants: readonly FissureVariant[]): ReadonlyArray<FissureWatch["variant"]> =>
  variants.length === 0 || ALL_VARIANTS.every((v) => variants.includes(v)) ? ["any"] : variants;

/** The missions the selected modes offer, without "Any". */
export const missionTypesFor = (variants: readonly FissureVariant[]): string[] => [
  ...new Set(savedVariants(variants).flatMap((variant) => MISSION_TYPES_BY_VARIANT[variant].filter((m) => m !== "Any"))),
];

/** One watch per combination. A mission that a mode does not have is left out for that mode. */
export function watchesFor({ tiers, missionTypes, variants }: WatchSelection): NewWatch[] {
  const savedTiers = tiers.length === 0 || FISSURE_TIERS.every((t) => tiers.includes(t)) ? ["Any"] : tiers;
  const missions = missionTypes.length === 0 ? ["Any"] : missionTypes;
  return savedVariants(variants).flatMap((variant) =>
    savedTiers.flatMap((tier) =>
      missions.filter((m) => MISSION_TYPES_BY_VARIANT[variant].includes(m)).map((missionType) => ({ tier, missionType, variant })),
    ),
  );
}

/** Ids for watches that are saved together. {@link groupWatches} reads them back as one group. */
export const groupIds = (count: number, now: number): string[] =>
  Array.from({ length: count }, (_, i) => (count === 1 ? String(now) : `${String(now)}-${String(i)}`));

/** Watches shown as one entry, with a short and a full description. */
export type WatchGroup = { ids: string[]; label: string; fullLabel: string };

const unique = <T>(values: readonly T[]): T[] => [...new Set(values)];

function describeSelection({ tiers, missionTypes, variants }: WatchSelection, most: number): string {
  const list = (values: readonly string[]) =>
    values.length > most ? `${values.slice(0, most - 1).join(", ")} +${String(values.length - most + 1)}` : values.join(", ");
  return [tiers.length > 0 ? list(tiers) : "Any", list(missionTypes), list(variants.map(variantLabel))].filter(Boolean).join(" · ");
}

/**
 * The saved watches, with those that were saved together as one group. A group
 * that lost some of its combinations is shown as separate watches, so the
 * description never says more than it watches.
 */
export function groupWatches(watches: readonly FissureWatch[]): WatchGroup[] {
  const groups = new Map<string, FissureWatch[]>();
  for (const watch of watches) {
    const key = /^(\d+)-\d+$/.exec(watch.id)?.[1] ?? watch.id;
    groups.set(key, [...(groups.get(key) ?? []), watch]);
  }
  return [...groups.values()].flatMap((group) => {
    const single = (watch: FissureWatch): WatchGroup => ({ ids: [watch.id], label: describeWatch(watch), fullLabel: describeWatch(watch) });
    const selection: WatchSelection = {
      tiers: unique(group.map((w) => w.tier)).filter((t) => t !== "Any"),
      missionTypes: unique(group.map((w) => w.missionType)).filter((m) => m !== "Any"),
      variants: unique(group.map((w) => w.variant)).filter((v) => v !== "any"),
    };
    if (group.length === 1 || watchesFor(selection).length !== group.length) return group.map(single);
    return [
      {
        ids: group.map((w) => w.id),
        label: describeSelection(selection, 3),
        fullLabel: describeSelection(selection, Number.POSITIVE_INFINITY),
      },
    ];
  });
}

const isWatch = (value: unknown): value is FissureWatch =>
  typeof value === "object" &&
  value !== null &&
  typeof (value as FissureWatch).id === "string" &&
  typeof (value as FissureWatch).tier === "string" &&
  typeof (value as FissureWatch).missionType === "string" &&
  typeof (value as FissureWatch).variant === "string";

/** Valid watches from the settings file (`fissureWatches`). */
export const watchesFrom = (raw: unknown): FissureWatch[] => (Array.isArray(raw) ? raw.filter(isWatch) : []);

/** An active fissure or void storm with the mode it belongs to. */
export type BoardFissure = { key: string; variant: FissureVariant; expiry: string } & Pick<WsFissure, "tier" | "missionType" | "node" | "enemy">;

/** The key of a fissure on the board. Ids are only unique within a mode. */
export const fissureKey = (fissure: { id: string; variant: FissureVariant }): string => `${fissure.variant}:${fissure.id}`;

/** Every fissure and void storm that still runs at `now`, the one that ends first at the top. */
export function boardFissures(ws: WorldState, now: number): BoardFissure[] {
  const lists: Record<FissureVariant, ReadonlyArray<WsFissure | WsStorm>> = {
    normal: ws.fissures ?? [],
    hard: ws.spFissures ?? [],
    storm: ws.voidStorms ?? [],
  };
  return (Object.keys(lists) as FissureVariant[])
    .flatMap((variant) =>
      lists[variant].map(({ id, tier, missionType, node, enemy, expiry }) => ({
        key: fissureKey({ id, variant }),
        variant,
        tier,
        missionType,
        node,
        enemy,
        expiry,
      })),
    )
    .filter((fissure) => untilExpiry(fissure.expiry, now) > 0)
    .sort((a, b) => Date.parse(a.expiry) - Date.parse(b.expiry));
}

/** The watch that finds the next fissure like this one. */
export const watchFor = ({ tier, missionType, variant }: BoardFissure): NewWatch => ({ tier, missionType, variant });

/** What the board shows. A null mission type shows every mission. */
export type FissureFilter = { mode: "all" | FissureVariant; missionType: string | null };

export const NO_FISSURE_FILTER: FissureFilter = { mode: "all", missionType: null };

export const matchesFissureFilter = (fissure: BoardFissure, filter: FissureFilter): boolean =>
  (filter.mode === "all" || filter.mode === fissure.variant) && (filter.missionType === null || filter.missionType === fissure.missionType);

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

/** The relics the player can open in the fissures of one tier (get_fissure_relics). */
export type FissureRelics = {
  tier: string;
  /** Every copy and refinement counted. */
  owned: number;
  /** The ones worth most, the best first; relics without a price are left out. */
  best: BestRelic[];
};

/** A relic the player owns, in one refinement. */
export type BestRelic = {
  /** The Intact relic's unique name. */
  unique_name: string;
  name: string;
  refinement: Refinement;
  owned: number;
  /** Expected platinum of one run alone. */
  value: number;
};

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
