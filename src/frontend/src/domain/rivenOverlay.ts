import type { RivenAnalysis, RollStat, VerdictLevel } from "./rivens";

/** Riven overlay rules. Pure functions. */

/** The roll's analysis in the overlay: alternatives come best fit first. analyze_riven also reports the matched and missing stats. */
export type OverlayAnalysis = RivenAnalysis & { matched_positives?: string[]; missing_positives?: string[] };

/** The overlay's state, as the backend sends it (riven-view); `view` numbers a live view. */
export type RivenView = (
  | { kind: "scanning"; rollCount: number }
  | {
      kind: "result";
      /** A Settings preview, which live data replaces. */
      preview: boolean;
      rollCount: number;
      analysis: OverlayAnalysis | null;
      weapon: string;
      rolledStats: JudgedStat[];
      originalStats: JudgedStat[];
      isComparison: boolean;
      /** The new roll against the original one; null outside a comparison or without an analysis. */
      comparison: RollComparison | null;
      ocrRaw: string;
    }
) & { view?: number };

/** One line for the log: what the overlay shows. */
export function rivenSummary(view: RivenView): string {
  if (view.kind === "scanning") return `scanning, roll ${String(view.rollCount)}`;
  const verdict = view.analysis?.verdict ?? "no analysis";
  return `${view.weapon || "no weapon"}: ${String(view.rolledStats.length)} stats, ${verdict}`;
}

/** What a stat means for the weapon (`StatClass` in src/backend/crates/rivens/src/judge.rs). */
export type StatClass = "wanted" | "neutral" | "safe" | "harmful";
/** A stat of a read card with its class for the weapon. */
export type JudgedStat = RollStat & { class: StatClass };
/** How good one roll of a comparison is. */
export type RollRating = { level: VerdictLevel; score: number };
/** The new roll against the original one, each with the rating the analyzer gives it. */
export type RollComparison = { verdict: "better" | "same" | "worse"; rolled: RollRating; original: RollRating };
/** "good, 67%". */
export const ratingText = ({ level, score }: RollRating) => `${level}, ${String(Math.round(score * 100))}%`;
/** What a stat means for this weapon, in words: a negative that does no harm is harmless. */
export const STAT_LABEL: Readonly<Record<StatClass, string>> = { wanted: "good", neutral: "not needed", safe: "harmless", harmful: "harmful" };

/** "GOOD — usable" → "Good — usable": the verdict as a sentence, not a shout. */
export function verdictText(verdict: string): string {
  const [head = "", ...rest] = verdict.split("—");
  const word = head.trim();
  const tail = rest.join("—").trim();
  const nice = word.charAt(0) + word.slice(1).toLowerCase();
  return tail ? `${nice} — ${tail}` : nice;
}

/** A stat combination in words: "Multishot + Base Damage / Status Chance". */
export const comboName = (alt: { matched: readonly string[]; missing: readonly string[] }) => [...alt.matched, ...alt.missing].join(" + ");

/** "tenora prime" → "Tenora Prime"; "Riven Analyzer" without a weapon. */
export function weaponTitle(weapon: string): string {
  if (!weapon) return "Riven Analyzer";
  return weapon
    .split(" ")
    .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
    .join(" ");
}

/** "Tenora prime · Roll #4 · 12 Nov". */
export function savedRollLabel(weapon: string, rollCount: number, date: Date): string {
  const month = date.toLocaleString("en", { month: "short" });
  return `${weapon.charAt(0).toUpperCase()}${weapon.slice(1)} · Roll #${String(rollCount)} · ${String(date.getDate())} ${month}`;
}

// ── Window ──────────────────────────────────────────────────────────────────

/** The window's width at overlay size 100 %; its height follows the content. */
export const RIVEN_WIDTH = 300;

// ── Preview ─────────────────────────────────────────────────────────────────

export const PREVIEW_VIEW: RivenView = {
  kind: "result",
  preview: true,
  rollCount: 4,
  weapon: "Tenora Prime",
  isComparison: false,
  ocrRaw: "TENORA PRIME\n+180% Critical Chance",
  analysis: {
    weapon: "Tenora Prime",
    matched_positives: ["Critical Chance", "Damage to Grineer"],
    missing_positives: ["Toxin"],
    safe_negatives_present: ["Zoom"],
    harmful_negatives: ["Damage to Corpus"],
    harmless_negatives: ["Zoom", "Recoil"],
    score: 0.78,
    verdict: "GOOD — usable",
    level: "good",
    notes: "Preview",
    alternatives: [
      {
        label: "Crit build",
        matched: ["Critical Chance", "Damage to Grineer"],
        missing: ["Toxin"],
        unneeded: ["Multi-shot"],
        wanted: 3,
        score: 0.78,
        verdict: "GOOD — usable",
        level: "good",
      },
    ],
  },
  rolledStats: [
    { name: "Critical Chance", value: "+180%", positive: true, class: "wanted" },
    { name: "Damage to Grineer", value: "+145%", positive: true, class: "wanted" },
    { name: "Multi-shot", value: "+85%", positive: true, class: "neutral" },
    { name: "Damage to Corpus", value: "-20%", positive: false, class: "harmful" },
  ],
  originalStats: [],
  comparison: null,
};
