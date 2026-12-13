import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useState } from "react";
import {
  clockFormatFrom,
  periodDays,
  type ClockFormat,
  type Period,
  type Timeframe,
  type TopItem,
  type TopProgress,
  type TrackedItem,
} from "../domain/statistics";
import { CREDITS } from "../domain/credits";
import { useCreditsStyle } from "./credits";
import { useEvent } from "./events";
import { invoke } from "./invoke";
import { useSettings } from "./settings";

/** trades-updated invalidates ["trades"] (TauriEventBridge). */
export const statsKeys = {
  trades: ["trades"] as const,
  top: ["stats", "top-items"] as const,
  tracked: ["stats", "tracked"] as const,
  /** Without `days`, every timeframe of the item. */
  snapshots: (id: string, days?: number | null) =>
    days === undefined ? (["stats", "snapshots", id] as const) : (["stats", "snapshots", id, days] as const),
  report: (days: number | null) => ["trades", "report", days] as const,
  locale: ["stats", "locale"] as const,
};

/** The trade report of a period; trades-updated refreshes it (under ["trades"]). */
export function useTradeReport(period: Period) {
  const days = periodDays(period);
  return useQuery({ queryKey: statsKeys.report(days), queryFn: () => invoke("get_trade_report", { days }) });
}

/** The 7-day top list plus scan progress (events from the backend scan). */
export function useTopItems(): { items: TopItem[] | undefined; isPending: boolean; error: Error | null; progress: TopProgress | null } {
  const queryClient = useQueryClient();
  const query = useQuery({ queryKey: statsKeys.top, queryFn: () => invoke("get_wfm_top_items"), staleTime: 10 * 60_000 });
  const [progress, setProgress] = useState<TopProgress | null>(null);
  useEvent("wfm-top-progress", setProgress);
  useEvent("wfm-top-updated", (items) => {
    queryClient.setQueryData(statsKeys.top, items);
    setProgress(null);
  });
  return { items: query.data, isPending: query.isPending, error: query.error, progress };
}

/** Clock setting and the OS locale, for dates and times. */
export function useClock(): { clock: ClockFormat; locale: string } {
  const { data: settings } = useSettings();
  const { data: locale } = useQuery({ queryKey: statsKeys.locale, queryFn: () => invoke("get_system_locale"), staleTime: Infinity });
  return { clock: clockFormatFrom(settings?.clockFormat), locale: locale || "en-US" };
}

/** The items you follow. They keep the name they were added under, except Credits, which get the chosen name. */
export function useTrackedItems() {
  const { name } = useCreditsStyle();
  const select = useCallback(
    (items: TrackedItem[]) => items.map((item) => (item.unique_name === CREDITS ? { ...item, display_name: name } : item)),
    [name],
  );
  return useQuery({ queryKey: statsKeys.tracked, queryFn: () => invoke("get_tracked_items"), select });
}

/** A tracked item's quantities over a timeframe, with their figures. */
export function useSnapshotReport(uniqueName: string, timeframe: Timeframe) {
  const days = timeframe === "all" ? null : timeframe;
  return useQuery({ queryKey: statsKeys.snapshots(uniqueName, days), queryFn: () => invoke("get_snapshot_report", { uniqueName, days }) });
}

export function useTrackActions() {
  const queryClient = useQueryClient();
  const refresh = () => queryClient.invalidateQueries({ queryKey: statsKeys.tracked });
  const add = useMutation({
    mutationFn: (item: { uniqueName: string; displayName: string }) => invoke("add_tracked_item", item),
    onSettled: refresh,
  });
  const remove = useMutation({
    mutationFn: (uniqueName: string) => invoke("remove_tracked_item", { uniqueName }),
    onSuccess: (_r, id) => {
      queryClient.removeQueries({ queryKey: statsKeys.snapshots(id) });
    },
    onSettled: refresh,
  });
  return { add, remove };
}

const ORDER_KEY = "ff-item-report-order";

/** Card order. */
export function useCardOrder(): [string[], (order: string[]) => void] {
  const [order, setOrder] = useState<string[]>(() => {
    try {
      const v: unknown = JSON.parse(localStorage.getItem(ORDER_KEY) ?? "[]");
      return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
    } catch {
      return [];
    }
  });
  return [
    order,
    (next) => {
      setOrder(next);
      localStorage.setItem(ORDER_KEY, JSON.stringify(next));
    },
  ];
}
