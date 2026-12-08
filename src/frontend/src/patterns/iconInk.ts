/**
 * The ink for glyphs: icons drawn in one light or dark tone on transparency,
 * such as sigils, which the image server draws in the colour asked for
 * (src/backend/crates/image/src/glyph.rs) so they show on the page.
 */

import { useSyncExternalStore } from "react";

/** The page's text colour as six hex digits, or undefined when it is not a plain hex colour. */
export function readIconInk(root: Element = document.documentElement): string | undefined {
  const value = getComputedStyle(root).getPropertyValue("--hex-text").trim();
  return /^#[0-9a-f]{6}$/i.test(value) ? value.slice(1).toLowerCase() : undefined;
}

/** The theme attributes on the root element that change the text colour. */
const INK_ATTRIBUTES = ["data-resolved-theme", "data-resolved-contrast", "data-cvd"];

function subscribeInk(onChange: () => void): () => void {
  const observer = new MutationObserver(onChange);
  observer.observe(document.documentElement, { attributes: true, attributeFilter: INK_ATTRIBUTES });
  return () => {
    observer.disconnect();
  };
}

/** The page's text colour, kept current when the theme changes. */
export const useIconInk = (): string | undefined => useSyncExternalStore(subscribeInk, () => readIconInk());

/** An icon URL that asks the image server to draw a glyph in `ink`; other icons come back as they are. */
export function withInk(src: string, ink: string | undefined): string {
  return ink && src.includes("/icon/") ? `${src}?ink=${ink}` : src;
}
