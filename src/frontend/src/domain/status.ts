/** Header status chips: what each state means in words. */

import type { WfmConnection, WfmStatus } from "./trading";

/** "ingame" is warframe.market's In game, in the site's purple. */
export type ChipState = "online" | "ingame" | "warn" | "offline" | "disabled";
export type ChipStatus = { state: ChipState; detail: string; hint: string };

export type MemoryInput = {
  /** Setting memoryScannerEnabled. */
  enabled: boolean;
  /** get_monitor_status. */
  monitoring: boolean;
  /** inventory-update warframe_running. */
  gameRunning: boolean;
  /** A poke_scan was sent less than 3 s ago. */
  checking: boolean;
};

/** How long "Checking…" shows after poking the scanner. */
export const POKE_MS = 3000;

export function memoryStatus({ enabled, monitoring, gameRunning, checking }: MemoryInput): ChipStatus & { canPoke: boolean } {
  if (!enabled) return { state: "disabled", detail: "OFF", hint: "Memory scanner disabled — enable it in Settings", canPoke: false };
  if (!monitoring) return { state: "offline", detail: "Idle", hint: "Memory scanner is starting", canPoke: false };
  if (gameRunning) return { state: "online", detail: "Scanning", hint: "Warframe detected — scanning memory", canPoke: false };
  return { state: "offline", detail: checking ? "Checking…" : "No Game", hint: "Click to check for Warframe again", canPoke: !checking };
}

/** The session as the WFM chip reads it; null when logged out. */
export type WfmChipInput = { connection: WfmConnection; status: WfmStatus } | null;

const WFM_REPORTED: Readonly<Record<WfmStatus, ChipStatus>> = {
  ingame: { state: "ingame", detail: "In game", hint: "warframe.market shows you In game" },
  online: { state: "online", detail: "Online", hint: "warframe.market shows you Online" },
  invisible: { state: "offline", detail: "Invisible", hint: "warframe.market shows you Invisible" },
  offline: { state: "offline", detail: "Offline", hint: "warframe.market shows you Offline" },
};

/**
 * The WFM chip: the status warframe.market reports, in the site's colours, or the connection while there is no
 * report to show.
 */
export function wfmStatus(session: WfmChipInput): ChipStatus {
  if (session == null) return { state: "offline", detail: "Not logged in", hint: "Not logged in to warframe.market — click to open Trading" };
  switch (session.connection) {
    case "connecting":
      return { state: "warn", detail: "Connecting…", hint: "Waiting for warframe.market to report your status" };
    case "reconnecting":
      return { state: "warn", detail: "Reconnecting…", hint: "The connection to warframe.market was lost; HexDesk is reconnecting" };
    case "closed":
      return { state: "warn", detail: "Not connected", hint: "The connection to warframe.market closed; log in again to set your status" };
    case "idle":
      return { ...WFM_REPORTED[session.status], hint: "Last status reported by warframe.market" };
    case "connected":
      return WFM_REPORTED[session.status];
  }
}

/** Why the status cannot be set right now, or null when it can. */
export function wfmStatusBlocked(connection: WfmConnection): string | null {
  switch (connection) {
    case "connecting":
      return "Waiting for warframe.market to report your status…";
    case "reconnecting":
      return "Reconnecting to warframe.market…";
    case "closed":
      return "The connection to warframe.market closed. Log in again to set your status.";
    case "idle":
    case "connected":
      return null;
  }
}
