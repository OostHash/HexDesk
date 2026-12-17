/** "Meso Y2 Intact" and "Requiem IV Relic": a relic with its refinement, or as warframe.market names it. */
const RELIC = /^(\w+ (?:[A-Z]\d+|[IVX]+)) (?:Intact|Exceptional|Flawless|Radiant|Relic)$/;

/** Warframe wiki search link for an item. The wiki has one page per relic, such as "Meso Y2", for every refinement. */
export function wikiUrl(name: string): string {
  return `https://wiki.warframe.com/w/Special:Search?search=${encodeURIComponent(name.replace(RELIC, "$1"))}`;
}
