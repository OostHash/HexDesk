import { useQuery } from "@tanstack/react-query";
import type { WatchedFissure } from "../domain/fissures";
import { invoke } from "./invoke";

export const worldstateKeys = { all: ["worldstate"] as const, watched: ["worldstate", "watched"] as const };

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
