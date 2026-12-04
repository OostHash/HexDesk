import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { isTauri } from "../api/env";
import { onEvent } from "../api/events";
import { applyListingChanges, applySession, applyWhispers, handleTradeCompleted, whisperArrived } from "../api/trading";
import { toast } from "../primitives/overlay";

/**
 * warframe.market events for the main window. Screens unmount in this app,
 * so the session, whispers and finished trades are followed here, not in
 * the Trading tab. The backend restores the session and keeps the status.
 */
export function TradeWatcher() {
  const queryClient = useQueryClient();

  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    const keep = (p: Promise<() => void>) => {
      void p.then((unlisten) => {
        if (disposed) unlisten();
        else unlisteners.push(unlisten);
      });
    };
    keep(
      onEvent("wfm-session", (session) => {
        applySession(queryClient, session);
      }),
    );
    keep(
      onEvent("wfm-whisper", () => {
        whisperArrived(queryClient);
      }),
    );
    keep(
      onEvent("whispers-updated", (list) => {
        applyWhispers(queryClient, list);
      }),
    );
    keep(
      onEvent("trade-completed", (trade) => {
        handleTradeCompleted(trade);
      }),
    );
    keep(
      onEvent("wfm-listing-changes", (payload) => {
        applyListingChanges(queryClient, payload);
      }),
    );
    keep(
      onEvent("wfm-listing-failed", (reason) => {
        toast({ title: "Could not update your warframe.market listing", description: reason, tone: "danger" });
      }),
    );
    return () => {
      disposed = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, [queryClient]);

  return null;
}
