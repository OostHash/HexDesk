import { useQuery } from "@tanstack/react-query";
import { useCallback } from "react";
import type { WatchedFissure } from "../domain/fissures";
import type { StoreStanding } from "../domain/completionist";
import type { CircuitTrack, GiftAlerts, InvasionRewards, RewardGroup } from "../domain/rewards";
import type { ChallengeProgress } from "../domain/worldstate.types";
import { useNameCredits } from "./credits";
import { invoke } from "./invoke";

export const worldstateKeys = {
  all: ["worldstate"] as const,
  watched: ["worldstate", "watched"] as const,
  /** Under ["items"], so catalogue events refresh it; worldstate events do too. */
  bountyRewards: ["items", "bounty-rewards"] as const,
  circuit: ["items", "circuit"] as const,
  activityRewards: ["items", "activity-rewards"] as const,
  giftAlerts: ["items", "gift-alerts"] as const,
  invasionRewards: ["items", "invasion-rewards"] as const,
  /** Under ["items"], so a scan refreshes it; worldstate events do too, for a new season. */
  nightwaveStanding: ["items", "nightwave-standing"] as const,
  /** Under ["items"], so a scan refreshes it. */
  nightwaveProgress: ["items", "nightwave-progress"] as const,
};

/**
 * The backend publishes a new worldstate about once a minute and emits
 * worldstate-updated; the poll re-reads it so timers stay current.
 */
export const WORLDSTATE_POLL_MS = 60_000;

/**
 * Worldstate for every consumer in this window (Timers, modular window).
 * One query key means one poll and one shared snapshot.
 */
export function useWorldState() {
  return useQuery({
    queryKey: worldstateKeys.all,
    queryFn: () => invoke("fetch_worldstate"),
    refetchInterval: WORLDSTATE_POLL_MS,
    refetchIntervalInBackground: true,
  });
}

const NO_WATCHED: WatchedFissure[] = [];

/** Active fissures the saved watches match, Lith first; refreshed with the worldstate and the settings. */
export function useWatchedFissures(): WatchedFissure[] {
  return useQuery({ queryKey: worldstateKeys.watched, queryFn: () => invoke("get_watched_fissures") }).data ?? NO_WATCHED;
}

type RewardsById = Readonly<Record<string, RewardGroup[]>>;

const NO_REWARDS: RewardsById = {};

/** Names the credits among the rewards the way the player chose. */
function useNamedRewards() {
  const named = useNameCredits();
  return useCallback(
    (activities: RewardsById) =>
      Object.fromEntries(
        Object.entries(activities).map(([id, groups]) => [id, groups.map((group) => ({ ...group, rewards: named(group.rewards) }))]),
      ),
    [named],
  );
}

/** The rewards per stage of the open-world bounties, by the bounty's id. */
export function useBountyRewards(): RewardsById {
  const select = useNamedRewards();
  return (
    useQuery({ queryKey: worldstateKeys.bountyRewards, queryFn: () => invoke("get_bounty_rewards"), select, staleTime: Infinity }).data ?? NO_REWARDS
  );
}

/** What the activities with a reset can give, by their timer id. */
export function useActivityRewards(): RewardsById {
  const select = useNamedRewards();
  return (
    useQuery({ queryKey: worldstateKeys.activityRewards, queryFn: () => invoke("get_activity_rewards"), select, staleTime: Infinity }).data ??
    NO_REWARDS
  );
}

const NO_TRACKS: CircuitTrack[] = [];

/** Both tracks of The Circuit with the choices of this week. */
export function useCircuit(): CircuitTrack[] {
  const named = useNameCredits();
  const select = useCallback(
    (tracks: CircuitTrack[]) => tracks.map((track) => ({ ...track, tiers: track.tiers.map((tier) => ({ ...tier, rewards: named(tier.rewards) })) })),
    [named],
  );
  return useQuery({ queryKey: worldstateKeys.circuit, queryFn: () => invoke("get_circuit"), select, staleTime: Infinity }).data ?? NO_TRACKS;
}

/** The player's rank and standing in the current Nightwave season; null without a season or a scan. */
export function useNightwaveStanding(): StoreStanding | null {
  return useQuery({ queryKey: worldstateKeys.nightwaveStanding, queryFn: () => invoke("get_nightwave_standing") }).data ?? null;
}

const NO_PROGRESS: Readonly<Record<string, ChallengeProgress>> = {};

/** How far the player is in each Nightwave challenge the scan has progress for, by the challenge's path. */
export function useNightwaveProgress(): Readonly<Record<string, ChallengeProgress>> {
  return useQuery({ queryKey: worldstateKeys.nightwaveProgress, queryFn: () => invoke("get_nightwave_progress") }).data ?? NO_PROGRESS;
}

const NO_GIFTS: GiftAlerts = { item: null, rewards: {} };

/** What the alerts of Gift From The Lotus give, and the item they are all for. */
export function useGiftAlerts(): GiftAlerts {
  return useQuery({ queryKey: worldstateKeys.giftAlerts, queryFn: () => invoke("get_gift_alerts") }).data ?? NO_GIFTS;
}

const NO_INVASION_REWARDS: Readonly<Record<string, InvasionRewards>> = {};

/** What each side of every invasion node gives, by the id of the node. */
export function useInvasionRewards(): Readonly<Record<string, InvasionRewards>> {
  return useQuery({ queryKey: worldstateKeys.invasionRewards, queryFn: () => invoke("get_invasion_rewards") }).data ?? NO_INVASION_REWARDS;
}
