/**
 * Credits under the name the user picked. The game calls the same balance
 * Höllars in Höllvania and Bits on Fornax, each with its own icon.
 */

/** The unique name of Credits, whichever name is shown. */
export const CREDITS = "/_currency/Credits";

export const CREDITS_STYLES = ["credits", "hollars", "bits"] as const;
export type CreditsStyle = (typeof CREDITS_STYLES)[number];

/** The name of each style, and the key of its icon on the image server (src/backend/crates/image/src/schema.rs). */
export const CREDITS_STYLE: Readonly<Record<CreditsStyle, { name: string; icon: string }>> = {
  credits: { name: "Credits", icon: CREDITS },
  hollars: { name: "Höllars", icon: "/_currency/Hollars" },
  bits: { name: "Bits", icon: "/_currency/Bits" },
};

/** Every name of Credits, so a search finds them by any of these. "Hollars" is for keyboards without an ö. */
export const CREDITS_NAMES: readonly string[] = [...CREDITS_STYLES.map((style) => CREDITS_STYLE[style].name), "Hollars"];

/** The stored setting, or Credits when it is missing or unknown. */
export const creditsStyleFrom = (v: unknown): CreditsStyle => CREDITS_STYLES.find((style) => style === v) ?? "credits";

/** Whether a lowercase search text is part of any name of Credits. */
export const matchesCredits = (q: string): boolean => CREDITS_NAMES.some((name) => name.toLowerCase().includes(q));

/** The name to look an item up by on the wiki, which describes Credits under that name only. */
export const wikiNameOf = (uniqueName: string, name: string): string => (uniqueName === CREDITS ? CREDITS_STYLE.credits.name : name);

/** The items with Credits under `name`; the same list when nothing changes. */
export function nameCredits<T extends { unique_name: string; name: string }>(items: T[], name: string): T[] {
  const index = items.findIndex((item) => item.unique_name === CREDITS);
  const item = items[index];
  return item === undefined || item.name === name ? items : items.with(index, { ...item, name });
}

/** An icon URL with the Credits icon swapped for that of `style`; other icons come back as they are. */
export function creditsIcon(source: string, style: CreditsStyle): string {
  return source.endsWith(`/icon${CREDITS}`) ? source.slice(0, -CREDITS.length) + CREDITS_STYLE[style].icon : source;
}
