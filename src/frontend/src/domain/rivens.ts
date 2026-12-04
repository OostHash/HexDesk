/**
 * Rivens: the analyzer's helpers and the owned rivens as the backend shows
 * them (get_rivens, src/backend/crates/rivens/src/owned.rs).
 */

// ── Types ───────────────────────────────────────────────────────────────────

/** Where a riven is in being unlocked. */
export type RivenStage = "unrevealed" | "revealed" | "unlocked";

/** One stat as warframe.market lists it. */
export type WfmRivenAttribute = { url_name: string; positive: boolean; value: number };

/** One owned riven with everything the screens show of it. */
export type RivenView = {
  item_id: string;
  item_type: string;
  stage: RivenStage;
  /** "Rifle", "Pistol", "Melee", "Shotgun", "Arch-gun", "Zaw" or "Riven". */
  category: string;
  /** "Soma Critacron" for an unlocked riven, else "Rifle Riven Mod". */
  name: string;
  weapon: string | null;
  /** The weapon as warframe.market names it in riven auctions. */
  weapon_slug: string | null;
  /** Lower case, as warframe.market writes it; empty when not known. */
  mod_name: string;
  /** "Madurai"; null without a polarity. */
  polarity: string | null;
  /** The polarity as warframe.market writes it. */
  wfm_polarity: string;
  lvl_req: number | null;
  rank: number;
  /** The rank it can reach. */
  max_rank: number;
  /** Revealed or unlocked and below its max rank; never for an unrevealed riven. */
  incomplete: boolean;
  rerolls: number;
  count: number;
  disposition: number;
  /** The challenge of a revealed riven. */
  challenge: string | null;
  /** Buffs first, then curses: "+85.3% Critical Chance". */
  stats: Array<{ label: string; positive: boolean }>;
  /** The stats warframe.market has an attribute for. */
  attributes: WfmRivenAttribute[];
  /** Stats left out of `attributes`. */
  unmapped: number;
  /** The warframe.market item for an unrevealed riven of this class. */
  veiled_slug: string | null;
};

/** How many rivens the Rivens entry of Mods & Arcanes lists and how many you own. */
export type RivenCounts = { owned: number; total: number };

/** The unrevealed rivens of one type: rank 0 and never incomplete, as they cannot be ranked. */
export type VeiledRivens = { count: number; rank: number; incomplete: boolean };

/**
 * The rivens the player owns (get_rivens), unlocked first, and the unrevealed
 * rivens of each type, including every veiled placeholder of the catalogue.
 */
export type OwnedRivens = {
  rivens: RivenView[];
  veiled: Record<string, VeiledRivens>;
  counts: RivenCounts;
  /** Unrevealed rivens in `rivens`, every copy counted. */
  unrevealed: number;
};

/** How good a roll is (`VerdictLevel` in src/backend/crates/rivens/src/analysis.rs). */
export type VerdictLevel = "great" | "good" | "mediocre" | "bad";

export type RivenAlternative = { label: string; matched: string[]; missing: string[]; score: number; verdict: string; level: VerdictLevel };
export type RivenAnalysis = {
  weapon: string;
  safe_negatives_present: string[];
  harmful_negatives: string[];
  score: number;
  verdict: string;
  level: VerdictLevel;
  notes: string;
  alternatives: RivenAlternative[];
};

export type SavedRiven = {
  id: string;
  weapon: string;
  label: string;
  stats_json: string;
  verdict: string;
  level: VerdictLevel;
  score: number;
  saved_at: string;
};
export type RollStat = { name: string; value: string; positive: boolean; useMultiplier?: boolean };
// ── Analyzer ────────────────────────────────────────────────────────────────

/** Every stat a roll can have; the sign is chosen per roll. */
export const ALL_STATS = [
  "Critical Damage",
  "Critical Chance",
  "Multishot",
  "Base Damage",
  "Fire Rate",
  "Status Chance",
  "Toxicity",
  "Heat",
  "Electricity",
  "Cold",
  "Punch Through",
  "Reload Speed",
  "Magazine Size",
  "Projectile Flight Speed",
  "Status Duration",
  "Damage to Infested",
  "Damage to Grineer",
  "Damage to Corpus",
  "Attack Speed",
  "Range",
  "Combo Count Chance",
  "Initial Combo",
  "Heavy Attack Efficiency",
  "Slide Critical Chance",
  "Zoom",
  "Recoil",
  "Puncture",
  "Impact",
  "Slash",
  "Ammo Maximum",
] as const;

export const MAX_SAVED = 50;
export const titleCase = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** Up to eight weapons containing the typed text. */
export function weaponSuggestions(weapons: readonly string[], typed: string): string[] {
  const q = typed.trim().toLowerCase();
  return q ? weapons.filter((w) => w.includes(q)).slice(0, 8) : [];
}

/** Adds a stat (positive; "Damage to …" as a multiplier) or removes it. */
export function toggleRollStat(stats: readonly RollStat[], name: string): RollStat[] {
  if (stats.some((s) => s.name === name)) return stats.filter((s) => s.name !== name);
  return [...stats, { name, value: "", positive: true, useMultiplier: name.startsWith("Damage to") }];
}

export const splitSigns = (stats: readonly RollStat[]) => ({
  positives: stats.filter((s) => s.positive).map((s) => s.name),
  negatives: stats.filter((s) => !s.positive).map((s) => s.name),
});

/** "GOOD — usable" → "GOOD". */
export const verdictShort = (verdict: string) => (verdict.split("—")[0] ?? verdict).trim();

/** Default label of a new roll: "Soma · 13 Nov 2026". */
export function rollLabel(weapon: string, now: Date): string {
  return `${titleCase(weapon)} · ${String(now.getDate())} ${now.toLocaleString("en", { month: "short" })} ${String(now.getFullYear())}`;
}

export function parseRollStats(json: string): RollStat[] {
  try {
    const v: unknown = JSON.parse(json);
    return Array.isArray(v) ? (v as RollStat[]) : [];
  } catch {
    return [];
  }
}

export const filledStats = (stats: readonly RollStat[]) => stats.filter((s) => s.value.trim() !== "");

/** Selecting for comparison: at most two. */
export function toggleCompare(ids: ReadonlySet<string>, id: string): Set<string> {
  const next = new Set(ids);
  if (next.has(id)) next.delete(id);
  else if (next.size < 2) next.add(id);
  return next;
}

// ── Selling ─────────────────────────────────────────────────────────────────

export type AuctionForm = { type: "auction" | "direct"; start: string; buyout: string; direct: string; minRep: string };

/** Validates the sell form; returns prices or an error message. */
export function auctionPrices(f: AuctionForm): { start: number; buyout: number | null; minRep: number } | { error: string } {
  if (f.type === "direct") {
    const p = Number.parseInt(f.direct, 10);
    if (!p || p < 1) return { error: "Selling price must be at least 1 platinum." };
    return { start: p, buyout: p, minRep: 0 };
  }
  const start = Number.parseInt(f.start, 10);
  if (!start || start < 1) return { error: "Starting price must be at least 1 platinum." };
  const buyout = f.buyout.trim() ? Number.parseInt(f.buyout, 10) : null;
  if (buyout !== null && buyout < start) return { error: "Buyout price must be at least the starting price." };
  return { start, buyout, minRep: Number.parseInt(f.minRep, 10) || 0 };
}
