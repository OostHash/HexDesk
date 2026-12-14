import { useQuery } from "@tanstack/react-query";
import { useCallback } from "react";
import type { WatchedFissure } from "../domain/fissures";
import type { BountyStage, CircuitTrack } from "../domain/rewards";
import { useNameCredits } from "./credits";
import { invoke } from "./invoke";

export const worldstateKeys = {
  all: ["worldstate"] as const,
  watched: ["worldstate", "watched"] as const,
  /** Under ["items"], so catalogue events refresh it; worldstate events do too. */
  bountyRewards: ["items", "bounty-rewards"] as const,
  circuit: ["items", "circuit"] as const,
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

const NO_REWARDS: Readonly<Record<string, BountyStage[]>> = {};

/** The rewards per stage of the open-world bounties, by the bounty's id. */
export function useBountyRewards(): Readonly<Record<string, BountyStage[]>> {
  const named = useNameCredits();
  const select = useCallback(
    (bounties: Record<string, BountyStage[]>) =>
      Object.fromEntries(Object.entries(bounties).map(([id, stages]) => [id, stages.map((stage) => ({ ...stage, rewards: named(stage.rewards) }))])),
    [named],
  );
  return (
    useQuery({ queryKey: worldstateKeys.bountyRewards, queryFn: () => invoke("get_bounty_rewards"), select, staleTime: Infinity }).data ?? NO_REWARDS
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
