import type { ItemUpgrades } from "../domain/foundry";
import { emit, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useRef } from "react";
import { isTauri } from "./env";
import type { CacheStatuses } from "../domain/cache";
import type { LogEntry } from "../domain/console";
import type { ChangeEntry } from "../domain/inventory";
import type { RelicPick } from "../domain/relicPick";
import type { RivenView } from "../domain/rivenOverlay";
import type { OcrModelProgress } from "../domain/settings";
import type { FlowKind } from "../domain/testing";
import type { ListingChanges, TradeCompleted, WfmSessionData, Whisper } from "../domain/trading";

/**
 * Backend → frontend events the frontend uses, with payload types. The names
 * match src/backend/src/app/events.rs. Add an entry when a screen needs a new event.
 */
/** Subset of the backend InventoryUpdate (src/backend/src/monitor.rs) the frontend reads. */
export type InventoryUpdatePayload = {
  quantities: Record<string, number>;
  /** uniqueName to mastery rank; only present in some updates (not on heartbeats). */
  mastery_data: Record<string, number>;
  /** Helminth-consumed warframes; empty when the scanner did not see them this time. */
  consumed_suits: string[];
  /** Mods and arcanes per rank; empty until the scanner has data. */
  mods: Record<string, { total: number; by_rank: Record<string, number> }>;
  /** Items being built in the Foundry. */
  crafting: Array<{ unique_name: string; item_name: string; completion_ms: number }>;
  /** Quantity changes since the previous update. */
  changes: ChangeEntry[];
  warframe_running: boolean;
  /** Account mastery rank; null until the scanner read it. */
  mastery_rank?: number | null;
  /** Logged-in account, when the scanner knows it. */
  player_name?: string | null;
  /** When this update was scanned (unix seconds). */
  scanned_at?: number;
} & ItemUpgrades;

/**
 * Locked relic rewards: uniqueName per slot ("?:text" when OCR did not recognise it), the slot's x (0–1),
 * and per slot whether the match is uncertain (reads disagreed, or only part of the name was read).
 */
export type RelicRewards = { items: string[]; positions: number[]; uncertain?: boolean[] };

export interface EventMap {
  "settings-updated": unknown;
  /** Quit chosen in the tray menu. */
  "tray-quit": unknown;
  /** Check for updates chosen in the tray menu. */
  "tray-check-update": unknown;
  "catalogue-updated": number;
  /** A new worldstate, new names for it or new news was published. */
  "worldstate-updated": unknown;
  /** A new Riven database was published; carries its weapon count. */
  "riven-db-updated": number;
  "inventory-update": InventoryUpdatePayload;
  /** Memory blob capture: "scanning" when it starts, "done" with a summary. */
  "blob-status": { stage: string; detail: string };
  /** Logged-in Warframe account, from EE.log. */
  "player-name": string;
  /** One new log entry for the activity console (main window only). */
  "diag-entry": LogEntry;
  /** All data cache statuses, after any cache changed. */
  "cache-status": CacheStatuses;
  /** The item images were removed, so they have a new address. */
  "images-cleared": unknown;
  /** How much of the OCR models is downloaded, at most once per percent. */
  "ocr-model-progress": OcrModelProgress;
  "bulk-prices-updated": unknown;
  "trades-updated": unknown;
  /** One price from the backend queue (wfm_queue_prices). */
  "wfm-price-update": { url_name: string; sell_median: number | null; tradeable: boolean };
  /** A queued price lookup failed; no price comes for it. */
  "wfm-price-skipped": { url_name: string };
  /** A warframe.market trade whisper from the game log. */
  /** The warframe.market session changed: [username, status], or null when logged out. */
  "wfm-session": WfmSessionData | null;
  /** A trade whisper arrived. */
  "wfm-whisper": Whisper;
  /** The backend's trade whisper inbox changed: every whisper, oldest first. */
  "whispers-updated": Whisper[];
  /** The backend changed sell orders after a sale. */
  "wfm-listing-changes": ListingChanges;
  /** The backend could not update sell orders after a sale; says why. */
  "wfm-listing-failed": string;
  /** Progress of the warframe.market top-items scan. */
  "wfm-top-progress": { completed: number; total: number; refreshing: boolean };
  /** A new top-items ranking. */
  "wfm-top-updated": Array<{
    name: string;
    url_name: string;
    unique_name?: string | null;
    unit_price: number;
    daily_volume: number;
    total_value_7d: number;
  }>;
  /** A riven was unveiled in game (EE.log). */
  "riven-unveiled": unknown;
  /** The riven overlay saved a roll. */
  "riven-roll-saved": unknown;
  /** An in-game trade finished (EE.log). */
  "trade-completed": TradeCompleted;
  /** The fissure reward screen opened: clear the overlay and place it. */
  "relic-trigger": null;
  /** Rewards were read; null or empty closes the overlay. */
  "relic-rewards": RelicRewards | null;
  /** The relic selection screen opened or closed. */
  "relic-screen": boolean;
  /** Overlays were switched off: every overlay window hides. */
  "overlays-disabled": unknown;
  /** Short backend status line for the app header and the in-game status window. */
  "status-line": string;
  /** Scoped Page Up/Page Down prompt after a completed testing flow. */
  /** `timeoutMs`: how long the prompt stays up unanswered. */
  "testing-feedback": { visible: true; flow: FlowKind; timeoutMs: number } | { visible: false };
  /** A short in-game confirmation of a testing answer. */
  "testing-notice": { text: string; tone: "success" | "danger" };
  /** A reported testing flow could not be stored. */
  "test-report": { error: string };
  /** How many reported testing flows wait for an export. */
  "test-report-flows": number;
  /** The relic selection screen opened: which relics to run. */
  "relic-pick-open": RelicPick;
  "relic-pick-close": unknown;
  /** Settings preview of the relic pick overlay. */
  "relic-pick-preview": unknown;
  "relic-pick-preview-close": unknown;
  /** The riven overlay's state, from the backend; null when it hides. */
  "riven-view": RivenView | null;
  /** Settings preview of the riven overlay. */
  "riven-preview": unknown;
  "riven-preview-close": unknown;
  /** Settings preview of the reward overlay. */
  "relic-reward-preview": unknown;
  "relic-reward-preview-close": unknown;
  /** Settings preview of the status line: it stays up and can be dragged. */
  "status-preview": unknown;
  "status-preview-close": unknown;
  /** One item's new quantity after a relic reward was picked up. */
  "inventory-reward": { path: string; qty: number };
  /** The changelog pop-out asks the main window to open Inventory on recent changes (in a category). */
  "changelog-open-inventory": { category?: string };
  /** A pop-out window asks the main window to open the item window on an item, on a tab or (null) the one it picks. */
  "open-item": { uniqueName: string; name: string; category: string; tab: "crafting" | "rewards" | null };
}

export type EventName = keyof EventMap;

/** Typed wrapper around Tauri's listen. The only place the app subscribes to backend events. */
export function onEvent<E extends EventName>(event: E, handler: (payload: EventMap[E]) => void): Promise<UnlistenFn> {
  return listen<EventMap[E]>(event, (e) => {
    handler(e.payload);
  });
}

/**
 * Calls `handler` for every `event` while the component is mounted. The latest `handler` is used, so it may
 * change between renders without subscribing again.
 */
export function useEvent<E extends EventName>(event: E, handler: (payload: EventMap[E]) => void) {
  const latest = useRef(handler);
  useEffect(() => {
    latest.current = handler;
  });
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    let unlisten: UnlistenFn | undefined;
    void onEvent(event, (payload) => {
      latest.current(payload);
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [event]);
}

/** Tells every window something changed (e.g. trades-updated after logging a trade). */
export function emitEvent(
  event:
    | "trades-updated"
    | "overlays-disabled"
    | "relic-reward-preview"
    | "relic-reward-preview-close"
    | "relic-pick-preview"
    | "relic-pick-preview-close"
    | "riven-preview"
    | "riven-preview-close"
    | "status-preview"
    | "status-preview-close"
    | "riven-roll-saved",
): Promise<void> {
  return emit(event, {});
}

/** Window-to-window events that carry data. */
export function emitWith<E extends "relic-screen" | "changelog-open-inventory" | "open-item" | "status-line">(
  event: E,
  payload: EventMap[E],
): Promise<void> {
  return emit(event, payload);
}
