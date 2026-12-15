import type { WorldState } from "./worldstate.types.ts";

/**
 * Stable timer ids, persisted in settings as `timerFavorites` and shown in
 * the modular window. Never rename one without an alias below.
 */
export const TIMER_LABELS = {
  "cetus-cycle": "Cetus",
  "vallis-cycle": "Orb Vallis",
  "cambion-cycle": "Cambion Drift",
  "zariman-cycle": "Zariman",
  "duviri-spiral": "Duviri Spiral",
  "bounty-cetus": "Cetus Bounties",
  "bounty-vallis": "Vallis Bounties",
  "bounty-cambion": "Cambion Bounties",
  "bounty-zariman": "Zariman Bounties",
  "bounty-cavia": "Cavia Bounties",
  "bounty-hex": "Hex Bounties",
  sortie: "Sortie",
  "archon-hunt": "Archon Hunt",
  "daily-reset": "Daily Reset",
  "weekly-reset": "Weekly Reset",
  "void-trader": "Void Trader",
  nightwave: "Nightwave",
  "prime-resurgence": "Prime Resurgence",
  circuit: "The Circuit",
  kahl: "Kahl / Break Narmer",
  "deep-archimedea": "Deep Archimedea",
  "temporal-archimedea": "Temporal Archimedea",
  "calendar-1999": "1999 Calendar",
  descendia: "The Descendia",
  incursions: "Steel Path Incursions",
  arbitration: "Arbitration",
} as const;

export type TimerId = keyof typeof TIMER_LABELS;

/**
 * Old ids that may still be saved. An earlier Duviri tile stored
 * "duviri-cycle" while everything else expected "duviri-spiral".
 */
const ALIASES: Readonly<Record<string, TimerId>> = { "duviri-cycle": "duviri-spiral" };

export function normalizeTimerId(id: string): TimerId | null {
  if (Object.hasOwn(TIMER_LABELS, id)) return id as TimerId;
  return ALIASES[id] ?? null;
}

/** Saved favourites, normalised and de-duplicated; unknown ids are dropped. */
export function normalizeFavorites(ids: readonly string[]): TimerId[] {
  const out: TimerId[] = [];
  for (const id of ids) {
    const timer = normalizeTimerId(id);
    if (timer && !out.includes(timer)) out.push(timer);
  }
  return out;
}

/**
 * Where the bounties of a timer are in the worldstate. Zariman, Cavia and Hex
 * have only a reset time while their bounty cycle is not known.
 */
export const BOUNTY_KEYS = {
  "bounty-cetus": "cetus",
  "bounty-vallis": "vallis",
  "bounty-cambion": "cambion",
  "bounty-zariman": "zariman",
  "bounty-cavia": "entrati-lab",
  "bounty-hex": "hex",
} as const satisfies Partial<Record<TimerId, string>>;

export type BountyTimerId = keyof typeof BOUNTY_KEYS;

export type TimerInfo = { state: string; expiry: string };

/** State text and expiry for a timer id, or null when the worldstate has no data for it. */
export function getTimerInfo(id: TimerId, ws: WorldState): TimerInfo | null {
  switch (id) {
    case "cetus-cycle":
      return ws.cetus ? { state: ws.cetus.isDay ? "Day" : "Night", expiry: ws.cetus.expiry } : null;
    case "vallis-cycle":
      return ws.vallis ? { state: ws.vallis.isWarm ? "Warm" : "Cold", expiry: ws.vallis.expiry } : null;
    case "cambion-cycle":
      return ws.cambion ? { state: ws.cambion.active === "fass" ? "Fass" : "Vome", expiry: ws.cambion.expiry } : null;
    case "zariman-cycle":
      return ws.zariman ? { state: ws.zariman.faction ?? "Active", expiry: ws.zariman.expiry } : null;
    case "duviri-spiral":
      return ws.duviri ? { state: ws.duviri.mood, expiry: ws.duviri.expiry } : null;
    case "bounty-cetus":
    case "bounty-vallis":
    case "bounty-cambion":
    case "bounty-zariman":
    case "bounty-cavia":
    case "bounty-hex": {
      const bounty = ws.bounties?.[BOUNTY_KEYS[id]];
      return bounty ? { state: bounty.jobCount > 0 ? `${String(bounty.jobCount)} jobs` : "Active", expiry: bounty.expiry } : null;
    }
    case "sortie":
      return ws.sortie ? { state: ws.sortie.faction, expiry: ws.sortie.expiry } : null;
    case "archon-hunt":
      return ws.archonHunt ? { state: ws.archonHunt.boss, expiry: ws.archonHunt.expiry } : null;
    case "daily-reset":
      return ws.dailyReset ? { state: "UTC 00:00", expiry: ws.dailyReset.expiry } : null;
    case "weekly-reset":
      return ws.weeklyReset ? { state: "Monday", expiry: ws.weeklyReset.expiry } : null;
    case "void-trader":
      return ws.voidTrader
        ? { state: ws.voidTrader.active ? "Here" : "Away", expiry: ws.voidTrader.active ? ws.voidTrader.expiry : ws.voidTrader.activation }
        : null;
    case "nightwave":
      return ws.nightwave?.active ? { state: `Season ${String(ws.nightwave.season)}`, expiry: ws.nightwave.expiry } : null;
    case "prime-resurgence":
      return ws.primeResurgence?.active ? { state: "Active", expiry: ws.primeResurgence.expiry } : null;
    case "circuit":
      return ws.circuit ? { state: "Weekly", expiry: ws.circuit.expiry } : null;
    case "kahl":
      return ws.kahl ? { state: "Weekly", expiry: ws.kahl.expiry } : null;
    case "deep-archimedea":
      return ws.deepArchimedea ? { state: "Weekly", expiry: ws.deepArchimedea.expiry } : null;
    case "temporal-archimedea":
      return ws.temporalArchimedea ? { state: "Weekly", expiry: ws.temporalArchimedea.expiry } : null;
    case "calendar-1999":
      return ws.calendar ? { state: ws.calendar.season, expiry: ws.calendar.expiry } : null;
    case "descendia":
      return ws.descendia ? { state: "Weekly", expiry: ws.descendia.expiry } : null;
    case "arbitration":
      return ws.arbitration ? { state: ws.arbitration.current.type ?? ws.arbitration.current.node, expiry: ws.arbitration.expiry } : null;
    case "incursions":
      return ws.incursions ? { state: "Steel Path", expiry: ws.incursions.expiry } : null;
  }
}
