import type { WsReward } from "./worldstate.types.ts";

/** "3 Fieldron" or "Forma"; empty when there are no rewards. */
export const rewardText = (rewards: readonly WsReward[]): string =>
  rewards.map(({ name, count }) => (count > 1 ? `${count.toLocaleString("en-US")} ${name}` : name)).join(", ");

/** "Level 10–15", or null when a level is missing. */
export const levelText = (min: number | null, max: number | null): string | null =>
  min === null || max === null ? null : min === max ? `Level ${String(min)}` : `Level ${String(min)}–${String(max)}`;
