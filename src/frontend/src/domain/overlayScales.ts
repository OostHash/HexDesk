/**
 * Size per overlay: the zoom of its window, apart from the app's text size.
 * 1 is the size the overlays are designed at. Stored in the settings file
 * next to the position offsets, keyed like them. Pure functions.
 */

import type { OffsetTarget } from "./overlayOffsets";

export type OverlayScales = Readonly<Record<OffsetTarget, number>>;

/** The size slider's range. */
export const OVERLAY_SCALE_RANGE = { min: 0.75, max: 1.5, step: 0.05 } as const;

export const DEFAULT_SCALES: OverlayScales = { relic: 1, relicPick: 1, riven: 1, status: 1 };

/** A size within the range, on a step; anything unreadable is 1. */
export function clampOverlayScale(value: number): number {
  if (!Number.isFinite(value) || value <= 0) return 1;
  const { min, max, step } = OVERLAY_SCALE_RANGE;
  const stepped = Number((Math.round(value / step) * step).toFixed(2));
  return Math.min(max, Math.max(min, stepped));
}

/** Saved sizes; missing or unreadable ones are 1. */
export function scalesFrom(value: unknown): OverlayScales {
  const saved = (value && typeof value === "object" ? value : {}) as Record<string, unknown>;
  const scale = (target: OffsetTarget) => (saved[target] === undefined ? 1 : clampOverlayScale(Number(saved[target])));
  return { relic: scale("relic"), relicPick: scale("relicPick"), riven: scale("riven"), status: scale("status") };
}

/** The sizes with one overlay's size changed; the others keep theirs. */
export function withScale(scales: OverlayScales, target: OffsetTarget, value: number): OverlayScales {
  return { ...scales, [target]: clampOverlayScale(value) };
}
