import {
  accentPresets,
  ACCENTS,
  DEFAULT_ACCENT,
  DEFAULT_DENSITY,
  DEFAULT_THEME,
  densities,
  highContrastThemes,
  themes,
  type AccentName,
  type DensityName,
  type ThemeName,
} from "../theme/tokens.ts";
import { accentAdjusted, customAccent, isHexColor, type CustomAccent } from "../theme/customAccent.ts";

/**
 * UI preferences: theme, accent, overlay theme, contrast, colour-blind
 * palette, density and text scale.
 * Source of truth is localStorage, so index.html can apply them before the
 * first paint. Some keys are older than HexDesk (ff-colorblind, ff-text-scale)
 * and are kept, so a saved choice survives after
 * the cutover.
 */

export const PREFERENCE_KEYS = {
  theme: "ff-theme",
  contrast: "ff-contrast",
  cvd: "ff-colorblind",
  density: "ff-density",
  textScale: "ff-text-scale",
  overlayTheme: "hex-overlay-theme",
  accent: "hex-accent",
  /** JSON `{ color, dark, light }`: the chosen colour and its value per theme, so the pre-paint script needs no maths. */
  customAccent: "hex-accent-custom",
} as const;

/** The text-size slider range. */
export const TEXT_SCALE_RANGE = { min: 0.8, max: 2, step: 0.1 } as const;

export const THEME_CHOICES = ["system", "dark", "light"] as const;
export const CONTRAST_CHOICES = ["system", "normal", "high"] as const;
/** "app" follows the app's theme; dark or light pins the overlays to one. */
export const OVERLAY_THEME_CHOICES = ["app", "dark", "light"] as const;

/**
 * URL markers of the in-game overlay windows (see src/backend/src/windows/overlays.rs).
 * The pre-paint script reads them, so it can only use the URL, not the
 * window label.
 */
export const OVERLAY_WINDOW_MARKERS = ["overlay", "rivenoverlay", "relicpickoverlay", "overlaystatus"] as const;

/** Whether this page is one of the in-game overlay windows. */
export function isOverlayLocation(location: Pick<Location, "search" | "hash">): boolean {
  const params = new URLSearchParams(location.search);
  return OVERLAY_WINDOW_MARKERS.some((m) => params.has(m) || location.hash === `#${m}`);
}

export type ThemeChoice = (typeof THEME_CHOICES)[number];
/** A preset, or the player's own colour (`customAccent`). */
export type AccentChoice = AccentName | "custom";
export type ContrastChoice = (typeof CONTRAST_CHOICES)[number];
export type OverlayThemeChoice = (typeof OVERLAY_THEME_CHOICES)[number];

export type Preferences = {
  theme: ThemeChoice;
  contrast: ContrastChoice;
  cvd: boolean;
  density: DensityName;
  textScale: number;
  overlayTheme: OverlayThemeChoice;
  accent: AccentChoice;
  /** The chosen `#rrggbb` colour; kept while a preset is picked, so Custom comes back with it. */
  customAccent: string | null;
};

export const DEFAULT_PREFERENCES: Preferences = {
  // Dark until the user decides otherwise: "system" as default would turn the
  // app light for light-mode Windows users.
  theme: "dark",
  contrast: "system",
  cvd: false,
  density: DEFAULT_DENSITY,
  textScale: 1,
  // A light card over a dark game scene glares, so overlays start dark.
  overlayTheme: "dark",
  accent: DEFAULT_ACCENT,
  customAccent: null,
};

/** Attributes written to <html>. index.html computes the same before first paint. */
export type RootAttributes = {
  "data-theme": ThemeChoice;
  "data-resolved-theme": ThemeName;
  "data-contrast": ContrastChoice;
  "data-resolved-contrast": "normal" | "high";
  "data-cvd": "on" | "off";
  "data-density": DensityName;
  "data-accent": AccentChoice;
};

/** The custom accent per theme as CSS variables on <html>; null removes one. */
export type RootStyle = Readonly<Record<"--hex-custom-accent-dark" | "--hex-custom-accent-light", string | null>>;

export type MediaState = { prefersDark: boolean; prefersMoreContrast: boolean };

export function clampTextScale(value: number): number {
  if (!Number.isFinite(value) || value <= 0) return DEFAULT_PREFERENCES.textScale;
  const stepped = Math.round(value / TEXT_SCALE_RANGE.step) * TEXT_SCALE_RANGE.step;
  return Math.min(TEXT_SCALE_RANGE.max, Math.max(TEXT_SCALE_RANGE.min, Number(stepped.toFixed(2))));
}

const oneOf = <T extends string>(choices: readonly T[], value: string | null, fallback: T): T =>
  value !== null && (choices as readonly string[]).includes(value) ? (value as T) : fallback;

/** The chosen colour from the stored custom accent; null when missing or invalid. */
function storedCustomColor(raw: string | null): string | null {
  if (raw === null) return null;
  try {
    const value: unknown = JSON.parse(raw);
    const color = value !== null && typeof value === "object" ? (value as { color?: unknown }).color : undefined;
    return isHexColor(color) ? color : null;
  } catch {
    return null;
  }
}

/** What to store for a custom colour: the colour and its value per theme. */
export const storedCustomAccent = (color: string): string => JSON.stringify(customAccent(color));

export function parsePreferences(read: (key: string) => string | null): Preferences {
  const customColor = storedCustomColor(read(PREFERENCE_KEYS.customAccent));
  const accent = read(PREFERENCE_KEYS.accent);
  return {
    theme: oneOf(THEME_CHOICES, read(PREFERENCE_KEYS.theme), DEFAULT_PREFERENCES.theme),
    contrast: oneOf(CONTRAST_CHOICES, read(PREFERENCE_KEYS.contrast), DEFAULT_PREFERENCES.contrast),
    cvd: read(PREFERENCE_KEYS.cvd) === "true",
    density: oneOf(Object.keys(densities) as DensityName[], read(PREFERENCE_KEYS.density), DEFAULT_PREFERENCES.density),
    textScale: clampTextScale(parseFloat(read(PREFERENCE_KEYS.textScale) ?? "")),
    overlayTheme: oneOf(OVERLAY_THEME_CHOICES, read(PREFERENCE_KEYS.overlayTheme), DEFAULT_PREFERENCES.overlayTheme),
    // Custom without a valid colour falls back like an unknown preset.
    accent: accent === "custom" && customColor !== null ? "custom" : oneOf(ACCENTS, accent, DEFAULT_PREFERENCES.accent),
    customAccent: customColor,
  };
}

/** The custom accent's CSS variables, set only while Custom is chosen. */
export function resolveStyle(prefs: Preferences): RootStyle {
  const accent: CustomAccent | null = prefs.accent === "custom" && prefs.customAccent !== null ? customAccent(prefs.customAccent) : null;
  return {
    "--hex-custom-accent-dark": accent?.dark ?? null,
    "--hex-custom-accent-light": accent?.light ?? null,
  };
}

/**
 * Picks the theme that is actually rendered. A choice whose token set does
 * not exist falls back to the default theme.
 */
export function resolveAttributes(prefs: Preferences, media: MediaState, overlay = false): RootAttributes {
  const appTheme = prefs.theme === "system" ? (media.prefersDark ? "dark" : "light") : prefs.theme;
  const wanted = overlay && prefs.overlayTheme !== "app" ? prefs.overlayTheme : appTheme;
  const resolvedTheme: ThemeName = Object.hasOwn(themes, wanted) ? wanted : DEFAULT_THEME;
  const resolvedContrast = prefs.contrast === "system" ? (media.prefersMoreContrast ? "high" : "normal") : prefs.contrast;
  return {
    "data-theme": prefs.theme,
    "data-resolved-theme": resolvedTheme,
    "data-contrast": prefs.contrast,
    "data-resolved-contrast": resolvedContrast,
    "data-cvd": prefs.cvd ? "on" : "off",
    "data-density": prefs.density,
    "data-accent": prefs.accent,
  };
}

/**
 * The theme and contrast choices that do something with the token sets that
 * exist. "system" needs both sides; a list of one is
 * no choice, so Settings hides it.
 */
export function availableChoices(
  themeNames: readonly string[] = Object.keys(themes),
  highContrast: readonly string[] = Object.keys(highContrastThemes),
): { themes: ThemeChoice[]; contrasts: ContrastChoice[] } {
  const hasTheme = (name: string) => themeNames.includes(name);
  const themeList = THEME_CHOICES.filter((c) => (c === "system" ? hasTheme("dark") && hasTheme("light") : hasTheme(c)));
  const allHigh = themeNames.length > 0 && themeNames.every((name) => highContrast.includes(name));
  const contrastList = CONTRAST_CHOICES.filter((c) => c === "normal" || allHigh);
  return { themes: themeList, contrasts: contrastList };
}

export const THEME_LABEL: Readonly<Record<ThemeChoice, string>> = { system: "System", dark: "Dark", light: "Light" };
export const ACCENT_LABEL: Readonly<Record<AccentName, string>> = {
  amber: "Amber",
  teal: "Teal",
  violet: "Violet",
  rose: "Rose",
  steel: "Steel blue",
};
export const ACCENT_CHOICES = ACCENTS;
export { accentAdjusted, customAccent };

/** The colour Custom starts from: the preset in use, so the first pick is a small step. */
export const customAccentStart = (accent: AccentChoice): string => accentPresets[accent === "custom" ? DEFAULT_ACCENT : accent].dark;
export type { AccentName, CustomAccent };
export const OVERLAY_THEME_LABEL: Readonly<Record<OverlayThemeChoice, string>> = { app: "Same as app", dark: "Dark", light: "Light" };
export const CONTRAST_LABEL: Readonly<Record<ContrastChoice, string>> = { system: "System", normal: "Normal", high: "High" };
export const DENSITY_LABEL: Readonly<Record<DensityName, string>> = { normal: "Normal", comfortable: "Comfortable" };
export const DENSITY_CHOICES = Object.keys(densities) as DensityName[];
export type { DensityName };
