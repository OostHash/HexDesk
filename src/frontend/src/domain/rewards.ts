import type { WsReward } from "./worldstate.types.ts";

/** One reward of a bounty (get_bounty_rewards), The Circuit (get_circuit) or another activity (get_activity_rewards). */
export type Reward = {
  unique_name: string;
  name: string;
  /** Null when the catalogue does not list the item. */
  category: string | null;
  count: number;
  /** 0 to 1; null when it is not known, depends on the player's choice, or when it is what the player gets. */
  chance: number | null;
  /** The player does not have it and still needs it. Never set without inventory data. */
  missing: boolean;
};

/** Rewards an activity gives together or draws from, such as "Stages 2 and 3" of a bounty. */
export type RewardGroup = { name: string; rewards: Reward[] };

/** How many different rewards of these activities the player misses. */
export const countMissing = (activities: ReadonlyArray<readonly RewardGroup[] | undefined>): number =>
  new Set(
    activities
      .flatMap((groups) => groups ?? [])
      .flatMap((group) => group.rewards)
      .filter((reward) => reward.missing)
      .map((reward) => reward.unique_name),
  ).size;

/** "1 missing reward", "3 missing rewards". */
export const missingLabel = (count: number): string => (count === 1 ? "1 missing reward" : `${String(count)} missing rewards`);

/** "15.49%", "20%". */
export const chanceText = (chance: number): string => `${String(Math.round(chance * 10_000) / 100)}%`;

/** "3 Fieldron" or "Forma"; empty when there are no rewards. */
export const rewardText = (rewards: readonly WsReward[]): string =>
  rewards.map(({ name, count }) => (count > 1 ? `${count.toLocaleString("en-US")} ${name}` : name)).join(", ");

/** "Level 10–15", or null when a level is missing. */
export const levelText = (min: number | null, max: number | null): string | null =>
  min === null || max === null ? null : min === max ? `Level ${String(min)}` : `Level ${String(min)}–${String(max)}`;

/** One tier of a track of The Circuit. */
export type CircuitTier = {
  tier: number;
  label: string;
  /** The progress it takes in all, or on top of the tier before for the one that repeats. */
  progress: number;
  /** Whether the tier comes back for as long as the player goes on. */
  repeats: boolean;
  /** Whether the player has made the progress. Never set for the tier that repeats. */
  reached: boolean;
  /** Whether `rewards` is what the player gets, and not what is possible. */
  own: boolean;
  /** What it gives or can give; empty when that is not known. */
  rewards: Reward[];
};

/** How far the player is in a track of The Circuit, and the progress the next tier takes in all. */
export type CircuitProgress = { earned: number; next_tier: number; next_at: number };

/** "250 / 400 to tier 2". */
export const circuitProgressText = ({ earned, next_at: nextAt, next_tier: nextTier }: CircuitProgress): string =>
  `${earned.toLocaleString("en-US")} / ${nextAt.toLocaleString("en-US")} to tier ${String(nextTier)}`;

/** One track of The Circuit with the choices of this week (get_circuit). */
export type CircuitTrack = {
  id: "normal" | "steel-path";
  choices: Reward[];
  /** The choices the player made, by their unique_name. */
  chosen: string[];
  /** Null until a scan shows a choice for this week. */
  progress: CircuitProgress | null;
  tiers: CircuitTier[];
};

/** What the alerts of Gift From The Lotus give, by alert id, and the item they are all for (get_gift_alerts). */
export type GiftAlerts = { item: Reward | null; rewards: Record<string, Reward[]> };

/** What each side of an invasion node gives (get_invasion_rewards). Empty for a side nobody can fight for. */
export type InvasionRewards = { attacker: Reward[]; defender: Reward[] };
