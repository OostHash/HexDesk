import { matchesWatch, sortByTier, type FissureWatch, type MatchedFissure } from "./fissures";
import type { WsFissure, WsStorm } from "./worldstate.types";

/** Modular window rules. */

export const SECTION_IDS = ["tracking", "favorites", "timers", "fissures"] as const;
export type SectionId = (typeof SECTION_IDS)[number];

export const MODULAR_WIDTH = { min: 160, max: 500, initial: 240, reserved: 582 } as const;
export const POPOUT_SIZE = { minWidth: 180, minHeight: 300, height: 700 } as const;

const isSection = (v: unknown): v is SectionId => (SECTION_IDS as readonly unknown[]).includes(v);

/** Stored order, unknown ids dropped, missing sections appended. */
export function sectionOrderFrom(raw: unknown): SectionId[] {
  const stored = Array.isArray(raw) ? raw.filter(isSection) : [];
  const unique = [...new Set(stored)];
  return [...unique, ...SECTION_IDS.filter((id) => !unique.includes(id))];
}

/** Strings from a stored list (tracked, favorites). */
export const idListFrom = (raw: unknown): string[] => (Array.isArray(raw) ? raw.filter((v): v is string => typeof v === "string") : []);

/** Copy with the item at `index` swapped one place up (-1) or down (1); unchanged at the ends. */
export function moveItem<T>(list: readonly T[], index: number, direction: -1 | 1): T[] {
  const target = index + direction;
  const next = [...list];
  const a = next[index];
  const b = next[target];
  if (a === undefined || b === undefined) return next;
  next[index] = b;
  next[target] = a;
  return next;
}

/** Docked width within 160–500 and never wider than the window allows. */
export function clampModularWidth(width: number, windowWidth: number): number {
  const roomy = Math.max(MODULAR_WIDTH.min, windowWidth - MODULAR_WIDTH.reserved);
  return Math.round(Math.max(MODULAR_WIDTH.min, Math.min(MODULAR_WIDTH.max, roomy, width)));
}

export const modularWidthFrom = (v: unknown): number =>
  typeof v === "number" && Number.isFinite(v) ? Math.max(MODULAR_WIDTH.min, Math.min(MODULAR_WIDTH.max, v)) : MODULAR_WIDTH.initial;

// ── Fissures ────────────────────────────────────────────────────────────────

/** Active fissures and storms that match any watch, sorted by tier. */
export function watchedFissures(
  ws: { fissures?: WsFissure[]; spFissures?: WsFissure[]; voidStorms?: WsStorm[] } | undefined,
  watches: readonly FissureWatch[],
): MatchedFissure[] {
  if (!ws || watches.length === 0) return [];
  const pick = (list: ReadonlyArray<WsFissure | WsStorm> | undefined, variant: MatchedFissure["variant"]) =>
    (list ?? []).filter((f) => watches.some((w) => matchesWatch(w, f, variant))).map((fissure) => ({ fissure, variant }));
  const all = [...pick(ws.fissures, "normal"), ...pick(ws.spFissures, "hard"), ...pick(ws.voidStorms, "storm")];
  return sortByTier(all.map((m) => ({ ...m, tierNum: m.fissure.tierNum }))).map(({ fissure, variant }) => ({ fissure, variant }));
}

export const VARIANT_LABEL: Readonly<Record<MatchedFissure["variant"], string>> = { normal: "Normal", hard: "Steel Path", storm: "Storm" };
