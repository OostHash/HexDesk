import { createLucideIcon, type LucideIcon } from "lucide-react";
import { DISCORD_MARK } from "./DiscordMark";
import bug from "../assets/navigation/bug.svg?raw";
import foundry from "../assets/navigation/foundry.svg?raw";
import inventory from "../assets/navigation/inventory.svg?raw";
import market from "../assets/navigation/market.svg?raw";
import relics from "../assets/navigation/relics.svg?raw";
import rivens from "../assets/navigation/rivens.svg?raw";
import settings from "../assets/navigation/settings.svg?raw";
import timers from "../assets/navigation/timers.svg?raw";

/** The navigation SVGs are drawn on a 256 grid; lucide renders on a 24 grid. */
const SOURCE_GRID = 256;
const LUCIDE_GRID = 24;

/**
 * Turns a single-path, filled 256x256 SVG into a lucide component, so it works
 * everywhere a lucide icon does (Icon, SidebarItem). Lucide icons are
 * stroked; these are filled shapes, so the path swaps fill and stroke.
 */
export function filledIcon(name: string, svg: string): LucideIcon {
  const d = /\sd="([^"]+)"/.exec(svg)?.[1];
  if (!d) throw new Error(`Navigation icon "${name}" has no path`);
  return createLucideIcon(name, [
    [
      "path",
      {
        d,
        transform: `scale(${String(LUCIDE_GRID / SOURCE_GRID)})`,
        fill: "currentColor",
        stroke: "none",
        fillRule: "evenodd",
        key: "glyph",
      },
    ],
  ]);
}

/** Icons for the screens in the main navigation. */
export const NAV_ICONS = {
  inventory: filledIcon("inventory", inventory),
  foundry: filledIcon("foundry", foundry),
  relics: filledIcon("relics", relics),
  rivens: filledIcon("rivens", rivens),
  timers: filledIcon("timers", timers),
  market: filledIcon("market", market),
} as const satisfies Record<string, LucideIcon>;

/** How much of lucide's 24 units a brand mark spans at its longest side, like the filled glyphs. */
const MARK_SPAN = 22;

/**
 * Turns a filled mark drawn on its own `width` by `height` grid, such as a
 * brand symbol, into a lucide component, centred like the navigation glyphs.
 */
export function markIcon(name: string, mark: { width: number; height: number; d: string }): LucideIcon {
  const scale = MARK_SPAN / Math.max(mark.width, mark.height);
  const x = (LUCIDE_GRID - mark.width * scale) / 2;
  const y = (LUCIDE_GRID - mark.height * scale) / 2;
  return createLucideIcon(name, [
    [
      "path",
      { d: mark.d, transform: `translate(${String(x)} ${String(y)}) scale(${String(scale)})`, fill: "currentColor", stroke: "none", key: "glyph" },
    ],
  ]);
}

/** Icons for the support and settings items below the screens, in the same filled style. */
export const FOOTER_ICONS = {
  discord: markIcon("discord", DISCORD_MARK),
  bug: filledIcon("bug", bug),
  settings: filledIcon("settings", settings),
} as const satisfies Record<string, LucideIcon>;
