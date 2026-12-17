import { useQueryClient, type QueryKey } from "@tanstack/react-query";
import { useEffect } from "react";
import { applyGameState, setCacheStatuses, setPlayerName } from "../../api/app";
import { catalogKeys, imageKeys } from "../../api/catalog";
import { isTauri } from "../../api/env";
import { onEvent, type EventName } from "../../api/events";
import { applyInventoryUpdate, quantitiesKeys, recentKeys } from "../../api/inventory";
import { itemKeys } from "../../api/items";
import { applyPriceUpdate, marketKeys, settlePrices } from "../../api/market";
import { worldstateKeys } from "../../api/worldstate";
import { relicKeys } from "../../api/relics";
import { setOcrModelProgress } from "../../api/settings";

/**
 * Which cached queries a backend event makes stale. Queries that do not
 * exist are not affected.
 */
export const EVENT_INVALIDATIONS: Partial<Record<EventName, readonly QueryKey[]>> = {
  "catalogue-updated": [["catalog"], ["inventory"], ["items"], marketKeys.setValues, relicKeys.values],
  "inventory-update": [["items"], marketKeys.setValues],
  "inventory-reward": [["items"], marketKeys.setValues],
  "worldstate-updated": [
    ["worldstate"],
    catalogKeys.vendors,
    worldstateKeys.bountyRewards,
    worldstateKeys.circuit,
    worldstateKeys.activityRewards,
    worldstateKeys.nightwaveStanding,
    worldstateKeys.giftAlerts,
    worldstateKeys.invasionRewards,
  ],
  "riven-db-updated": [
    ["rivens", "weapons"],
    ["rivens", "analysis"],
    // Saved rolls carry the rating the database gives them.
    ["rivens", "saved"],
  ],
  // The item lists carry each item's price, and the best relics are ranked by it.
  "bulk-prices-updated": [["prices"], marketKeys.prices, itemKeys.listed, itemKeys.summaries, relicKeys.fissures],
  "trades-updated": [["trades"]],
  "settings-updated": [["settings"], marketKeys.setValues, recentKeys.all, ["worldstate", "watched"]],
  "riven-roll-saved": [["rivens", "saved"]],
  "images-cleared": [imageKeys.baseUrl],
  "test-report-flows": [["testing", "flows"]],
};

/** Subscribes once per window and invalidates the mapped queries. Renders nothing. */
export function TauriEventBridge() {
  const queryClient = useQueryClient();

  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    // Events that carry data are written into the cache directly.
    void onEvent("inventory-update", (payload) => {
      applyInventoryUpdate(queryClient, payload);
      applyGameState(queryClient, payload);
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    });
    void onEvent("player-name", (name) => {
      setPlayerName(queryClient, name);
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    });
    // A relic reward picked up: one item's quantity, before the next scan.
    void onEvent("inventory-reward", ({ path, qty }) => {
      queryClient.setQueryData<Record<string, number>>(quantitiesKeys.all, (previous) => ({ ...previous, [path]: qty }));
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    });
    void onEvent("cache-status", (statuses) => {
      setCacheStatuses(queryClient, statuses);
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    });
    void onEvent("wfm-price-update", (payload) => {
      applyPriceUpdate(queryClient, payload);
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    });
    void onEvent("wfm-price-skipped", ({ url_name }) => {
      settlePrices(queryClient, [url_name]);
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    });
    void onEvent("ocr-model-progress", (progress) => {
      setOcrModelProgress(queryClient, progress);
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    });
    for (const [event, keys] of Object.entries(EVENT_INVALIDATIONS) as Array<[EventName, readonly QueryKey[]]>) {
      void onEvent(event, () => {
        for (const queryKey of keys) void queryClient.invalidateQueries({ queryKey });
      }).then((unlisten) => {
        if (disposed) unlisten();
        else unlisteners.push(unlisten);
      });
    }
    return () => {
      disposed = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, [queryClient]);

  return null;
}
