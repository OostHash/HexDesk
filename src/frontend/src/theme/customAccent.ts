import { contrast } from "./contrast.ts";
import { contrastPairs, themes, type SemanticToken, type ThemeName } from "./tokens.ts";

/**
 * A custom accent: the colour the player chose, and the value used on each
 * theme. A value differs from the chosen colour when that colour would not
 * meet the accent contrast pairs on the theme.
 */
export type CustomAccent = Readonly<{ color: string } & Record<ThemeName, string>>;

const HEX = /^#[0-9a-f]{6}$/;

export const isHexColor = (value: unknown): value is string => typeof value === "string" && HEX.test(value);

/** `#rgb`, `rgb`, `#rrggbb` or `rrggbb` (any case) as `#rrggbb`; null otherwise. */
export function parseHexColor(input: string): string | null {
  const raw = input.trim().replace(/^#/, "").toLowerCase();
  if (/^[0-9a-f]{3}$/.test(raw)) return `#${raw.replace(/./g, "$&$&")}`;
  return /^[0-9a-f]{6}$/.test(raw) ? `#${raw}` : null;
}

/** The pairs an accent takes part in, read from the theme's own token list. */
const ACCENT_TOKENS: ReadonlySet<SemanticToken> = new Set(["accent", "focus-ring"]);
const accentPairs = contrastPairs.filter((p) => ACCENT_TOKENS.has(p.fg) || ACCENT_TOKENS.has(p.bg));

/** The other side of a pair as a plain colour of the theme; the accent itself is `accent`. */
function colourOf(theme: ThemeName, token: SemanticToken, accent: string): string {
  if (ACCENT_TOKENS.has(token)) return accent;
  return themes[theme][token];
}

/** Whether `accent` meets every accent contrast pair on `theme`. */
export function accentFits(theme: ThemeName, accent: string): boolean {
  return accentPairs.every(({ fg, bg, min }) => contrast(colourOf(theme, fg, accent), colourOf(theme, bg, accent)) >= min);
}

function mix(hex: string, toward: number, amount: number): string {
  const channel = (offset: number) => {
    const c = parseInt(hex.slice(offset, offset + 2), 16);
    return Math.round(c + (toward - c) * amount)
      .toString(16)
      .padStart(2, "0");
  };
  return `#${channel(1)}${channel(3)}${channel(5)}`;
}

/**
 * The accent to use on `theme` for `color`: the colour itself when it fits,
 * else the first step towards white (dark theme) or black (light theme) that
 * does, so it keeps its hue and changes no more than needed.
 */
export function accentFor(theme: ThemeName, color: string): string {
  const toward = theme === "dark" ? 255 : 0;
  for (let step = 0; step <= 100; step++) {
    const candidate = mix(color, toward, step / 100);
    if (accentFits(theme, candidate)) return candidate;
  }
  return mix(color, toward, 1);
}

/** The custom accent for a chosen `#rrggbb` colour. */
export function customAccent(color: string): CustomAccent {
  return { color, dark: accentFor("dark", color), light: accentFor("light", color) };
}

/** Whether the chosen colour had to change on any theme to stay readable. */
export const accentAdjusted = (accent: CustomAccent): boolean => accent.dark !== accent.color || accent.light !== accent.color;
