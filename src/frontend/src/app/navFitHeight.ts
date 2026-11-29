/**
 * The window height, in CSS pixels, at which the whole navigation fits
 * without scrolling: where the navigation starts in the window, its padding
 * and border, and each part at its natural height with the gaps between
 * them. A part that grows to fill the space, such as the collapse toggle,
 * counts at its minimum height; the list of screens counts at its full
 * content height, also while it scrolls.
 */
export function navFitHeight(nav: HTMLElement): number {
  const style = getComputedStyle(nav);
  const px = (value: string) => parseFloat(value) || 0;
  const parts = [...nav.children].filter((child): child is HTMLElement => {
    if (!(child instanceof HTMLElement)) return false;
    const s = getComputedStyle(child);
    return s.display !== "none" && s.position !== "absolute" && s.position !== "fixed";
  });
  const content = parts.reduce((sum, part) => {
    const s = getComputedStyle(part);
    return sum + (px(s.flexGrow) > 0 ? px(s.minHeight) : part.scrollHeight);
  }, 0);
  const gaps = px(style.rowGap) * Math.max(0, parts.length - 1);
  const frame = px(style.paddingTop) + px(style.paddingBottom) + px(style.borderTopWidth) + px(style.borderBottomWidth);
  // One pixel for heights the layout rounds: without it the list can still scroll by a pixel.
  return Math.ceil(nav.getBoundingClientRect().top + frame + content + gaps) + 1;
}
