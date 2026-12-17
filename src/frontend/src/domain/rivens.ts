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
  /** "Rifle", "Pistol", "Melee", "Shotgun", "Arch-gun", "Kitgun", "Zaw", "Companion" or "Riven". */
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

/** How a roll compares with one good roll for its weapon (`AlternativeResult` in src/backend/crates/rivens/src/analysis.rs). */
export type RivenAlternative = {
  label: string;
  matched: string[];
  /** Each a stat, a choice ("Multishot / Heat") or a number of choices ("2 of Multishot / Heat / Cold"). */
  missing: string[];
  /** Positives the good roll has no use for. */
  unneeded: string[];
  /** How many positives the good roll has. */
  wanted: number;
  score: number;
  verdict: string;
  level: VerdictLevel;
};
export type RivenAnalysis = {
  weapon: string;
  safe_negatives_present: string[];
  harmful_negatives: string[];
  /** The negatives that do the weapon no harm, rolled or not. */
  harmless_negatives: string[];
  score: number;
  verdict: string;
  level: VerdictLevel;
  notes: string;
  alternatives: RivenAlternative[];
};

/** The harmless negatives a roll without any negative can still get: a good riven has one. Empty when it has a negative. */
export const wantedNegatives = (a: RivenAnalysis): readonly string[] =>
  a.safe_negatives_present.length + a.harmful_negatives.length > 0 ? [] : a.harmless_negatives;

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
/** One stat of a roll. The analyzer keeps the bare number; the overlay has the text of the card: "+180%", "x1.29", or "x?" when it could not read it. */
export type RollStat = { name: string; value: string; positive: boolean; useMultiplier?: boolean };
// ── Analyzer ────────────────────────────────────────────────────────────────

/** A stat the analyzer offers, named as the riven database names it (get_riven_roll_stats). */
export type RollStatInfo = { name: string; multiplier: boolean };

export const MAX_SAVED = 50;
export const titleCase = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** Up to eight weapons containing the typed text. */
export function weaponSuggestions(weapons: readonly string[], typed: string): string[] {
  const q = typed.trim().toLowerCase();
  return q ? weapons.filter((w) => w.includes(q)).slice(0, 8) : [];
}

/** Adds a stat (positive, as a multiplier when the backend says the game shows it so) or removes it. */
export function toggleRollStat(stats: readonly RollStat[], stat: RollStatInfo): RollStat[] {
  if (stats.some((s) => s.name === stat.name)) return stats.filter((s) => s.name !== stat.name);
  return [...stats, { name: stat.name, value: "", positive: true, useMultiplier: stat.multiplier }];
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

/** The stat with its value as a bare number and the unit apart; "?" for a value the overlay could not read. */
function bareStat({ name, value, positive, useMultiplier = false }: RollStat): RollStat {
  const text = value.trim();
  const number = text.replace(/^[+\-−x×]\s*/i, "").replace(/\s*%$/, "");
  return { name, value: text && !number ? "?" : number, positive, useMultiplier: useMultiplier || /^[x×]/i.test(text) };
}

/** The sign the game shows for a stat. Less recoil is what a weapon wants, so there a positive has a minus. */
export const shownSign = ({ name, positive }: RollStat): "+" | "-" => (positive === (name !== "Recoil") ? "+" : "-");

/** A stat the way the game shows it: "+112% Critical Damage", "-34% Zoom", "x1.29 Damage to Corpus". */
export function rollStatText(stat: RollStat): string {
  const { name, value, useMultiplier } = stat;
  const sign = shownSign(stat);
  if (!value) return `${sign}${name}`;
  return useMultiplier ? `x${value} ${name}` : `${sign}${value}% ${name}`;
}

/** The stats of a saved roll, from the analyzer or the overlay, with bare values. */
export function parseRollStats(json: string): RollStat[] {
  try {
    const v: unknown = JSON.parse(json);
    return Array.isArray(v) ? (v as RollStat[]).map(bareStat) : [];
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

/** A number field as whole platinum; empty or unreadable is 0. */
const wholePlatinum = (text: string) => Math.max(0, Number.parseInt(text, 10) || 0);

/** The sell form's draft as whole platinum. The backend checks the prices and says what is wrong. */
export function auctionPrices(f: AuctionForm): { start: number; buyout: number | null; minRep: number } {
  if (f.type === "direct") {
    const price = wholePlatinum(f.direct);
    return { start: price, buyout: price, minRep: 0 };
  }
  return { start: wholePlatinum(f.start), buyout: f.buyout.trim() ? wholePlatinum(f.buyout) : null, minRep: wholePlatinum(f.minRep) };
}
