import { useSaveSettings, useSettings } from "../../api/settings";
import { groupIds, watchesFrom, type NewWatch } from "../../domain/fissures";
import { normalizeFavorites, type TimerId } from "../../domain/timers";

/**
 * Timer favourites, fissure watches and the notification switch, read from
 * and written to the shared settings file.
 */
export function useTimerPreferences() {
  const { data: settings } = useSettings();
  const save = useSaveSettings();

  const rawFavorites = settings?.timerFavorites;
  const favorites = normalizeFavorites(Array.isArray(rawFavorites) ? rawFavorites.filter((v): v is string => typeof v === "string") : []);
  const watches = watchesFrom(settings?.fissureWatches);
  const notificationsEnabled = settings?.fissureNotifications !== false;

  return {
    favorites,
    watches,
    notificationsEnabled,
    toggleFavorite: (id: TimerId) => {
      const next = favorites.includes(id) ? favorites.filter((f) => f !== id) : [...favorites, id];
      save.mutate({ timerFavorites: next });
    },
    /** Saves watches that belong together, such as the combinations of one form. */
    addWatches: (added: readonly NewWatch[]) => {
      const ids = groupIds(added.length, Date.now());
      save.mutate({ fissureWatches: [...watches, ...added.map((watch, i) => ({ ...watch, id: ids[i] }))] });
    },
    removeWatches: (ids: readonly string[]) => {
      save.mutate({ fissureWatches: watches.filter((w) => !ids.includes(w.id)) });
    },
    setNotificationsEnabled: (enabled: boolean) => {
      save.mutate({ fissureNotifications: enabled });
    },
  };
}
