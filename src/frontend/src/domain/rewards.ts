import type { WsReward } from "./worldstate.types.ts";

/** One reward of a bounty stage (get_bounty_rewards). */
export type BountyReward = {
  unique_name: string;
  name: string;
  /** Null when the catalogue does not list the item. */
  category: string | null;
  count: number;
  /** 0 to 1. */
  chance: number;
  /** The player does not have it and still needs it. Never set without inventory data. */
  missing: boolean;
};

/** What one stage of a bounty can give, named as in the official drop tables. */
export type BountyStage = { name: string; rewards: BountyReward[] };

/** How many different rewards of these bounties the player misses. */
export const countMissing = (bounties: ReadonlyArray<readonly BountyStage[] | undefined>): number =>
  new Set(
    bounties
      .flatMap((stages) => stages ?? [])
      .flatMap((stage) => stage.rewards)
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
