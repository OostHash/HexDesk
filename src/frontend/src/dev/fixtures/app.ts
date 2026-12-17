import type { CacheStatus, CacheStatuses } from "../../domain/cache";
import { noResult } from "./market";
import type { Fixture } from "./scenario";

let monitoring = false;

/** App core: scanner, catalogue, account, updater. */
/** Fixed against the frozen test clock (2026-11-12T12:00:00Z = 1 794 484 800 s). */
const NOW_S = 1_794_484_800;
const status = (state: CacheStatus["state"], ageS: number, nextS: number, warning: string | null = null): CacheStatus => ({
  state,
  last_success: NOW_S - ageS,
  last_attempt: state === "stale" ? NOW_S - 60 : NOW_S - ageS,
  next_refresh: NOW_S + nextS,
  warning,
});

const CACHES: CacheStatuses = {
  worldstate: status("fresh", 42, 13),
  "bulk-prices": status("fresh", 5 * 60, 55 * 60),
  catalogue: status("stale", 2 * 86_400, 4 * 60, "catalogue: showing the stored copy, the refresh failed: timed out"),
  "riven-db": status("cached", 86_400, 3),
  "image-manifest": status("fresh", 6 * 3600, 18 * 3600),
  "wfm-top": status("refreshing", 2 * 3600, 3 * 3600),
};

export const appFixtures = {
  start_monitor: {
    alwaysDefault: true,
    default: () => {
      monitoring = true;
      return null;
    },
  } satisfies Fixture<null>,
  stop_monitor: {
    alwaysDefault: true,
    default: () => {
      monitoring = false;
      return null;
    },
  } satisfies Fixture<null>,
  get_monitor_status: { alwaysDefault: true, default: () => monitoring } satisfies Fixture<boolean>,
  poke_scan: noResult(),
  clear_catalogue: { default: () => 18_432 } satisfies Fixture<number>,
  fetch_item_list: { default: () => 18_432, empty: () => 0 } satisfies Fixture<number, { force: boolean }>,
  get_player_name: { default: () => "Tenno-Mock", empty: () => null } satisfies Fixture<string | null>,
  check_for_update: { alwaysDefault: true, default: () => null } satisfies Fixture<string | null>,
  install_update: noResult(),
  force_quit: noResult(),
  hide_main_window: noResult(),
  get_cache_statuses: { default: () => CACHES, empty: () => ({}) } satisfies Fixture<CacheStatuses>,
  refresh_all_caches: noResult(),
  refresh_bulk_prices: noResult(),
  clear_cache: noResult(),
  clear_images: noResult(),
  factory_reset: noResult(),
  open_third_party_licences: noResult(),
};
