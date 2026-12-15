import { useSyncExternalStore } from "react";
import type { ActivityId } from "../domain/activities";
import type { LocationId } from "../domain/locations";
import type { ItemWindowRequest } from "./itemWindow";

/**
 * Where the main window is and where it was: the screen with its tab and open
 * details, and the item window, as a list of places to go back and forward in.
 * Every other window has a page of its own and does not use this.
 */

export type InventoryTab = "items" | "sets" | "mods" | "syndicates" | "labs" | "vendors";
export type RelicsTab = "relics" | "planner";
export type RivensTab = "analyzer" | "owned";
export type TimersTab = "world" | "fissures" | "resets" | "duviri" | "nightwave" | "invasions" | "events";
export type MarketTab = "trading" | "trade-report" | "item-report";
export type SettingsTab = "general" | "appearance" | "overlays" | "market" | "filters" | "data" | "debugging" | "console" | "about";

/**
 * What of a screen belongs to its place in the history. Searching, filtering
 * and sorting stay out: they would take many steps to get past. Null is
 * something that is not open.
 */
export type ScreenViews = {
  inventory: { tab: InventoryTab };
  foundry: Record<string, never>;
  relics: { tab: RelicsTab };
  rivens: { tab: RivensTab };
  timers: {
    tab: TimersTab;
    /** The entries whose details are open. Each tab keeps its own while another one is shown. */
    location: LocationId | null;
    /** The key of a fissure. */
    fissure: string | null;
    activity: ActivityId | null;
  };
  market: { tab: MarketTab };
  settings: { tab: SettingsTab };
};

export type ScreenId = keyof ScreenViews;

type Place = {
  readonly screen: ScreenId;
  readonly view: Readonly<Record<string, unknown>>;
  /** What the item window shows over the screen; null while it is closed. */
  readonly item: ItemWindowRequest | null;
};

/** How a screen opens from the navigation. */
const START: ScreenViews = {
  inventory: { tab: "items" },
  foundry: {},
  relics: { tab: "relics" },
  rivens: { tab: "analyzer" },
  timers: { tab: "world", location: null, fissure: null, activity: null },
  market: { tab: "trading" },
  settings: { tab: "general" },
};

const FIRST: Place = { screen: "inventory", view: START.inventory, item: null };

type History = {
  readonly places: readonly Place[];
  readonly at: number;
  /** How often the player went back or forward. */
  readonly moves: number;
  /** Settings reopens on the category used last. */
  readonly settings: Place["view"];
};

const EMPTY: History = { places: [FIRST], at: 0, moves: 0, settings: START.settings };

let history = EMPTY;
const listeners = new Set<() => void>();

const here = (): Place => history.places[history.at] ?? FIRST;

function change(next: Omit<History, "settings">) {
  const place = next.places[next.at];
  history = { ...next, settings: place?.screen === "settings" ? place.view : history.settings };
  for (const listener of listeners) listener();
}

const startOf = (screen: ScreenId): Place["view"] => (screen === "settings" ? history.settings : START[screen]);

const samePlace = (a: Place, b: Place) =>
  a.screen === b.screen &&
  Object.keys({ ...a.view, ...b.view }).every((key) => Object.is(a.view[key], b.view[key])) &&
  // Every request for an item is a new object.
  JSON.stringify(a.item) === JSON.stringify(b.item);

/** Adds a step after the current one and drops the steps forward. */
function push(place: Place) {
  if (samePlace(here(), place)) return;
  change({ places: [...history.places.slice(0, history.at + 1), place], at: history.at + 1, moves: history.moves });
}

const viewWith = (screen: ScreenId, view: Place["view"] | undefined): Place["view"] => {
  const from = here();
  return { ...(from.screen === screen ? from.view : startOf(screen)), ...view };
};

/**
 * Shows a screen of the main window, on the given tab or the one it starts
 * on. This is a step in the history and drops the steps forward; opening what
 * is already shown is not. The item window closes.
 */
export function openScreen<S extends ScreenId>(screen: S, view?: Partial<ScreenViews[S]>) {
  push({ screen, view: viewWith(screen, view), item: null });
}

/**
 * Closes a part of a screen: back to the place it was opened from when that
 * is the step before, so it can be opened again by going forward.
 */
function closeView(screen: ScreenId, key: string) {
  const place: Place = { ...here(), screen, view: viewWith(screen, { [key]: null }) };
  const before = history.places[history.at - 1];
  if (before && samePlace(before, place)) change({ ...history, at: history.at - 1 });
  else push(place);
}

/** Shows an item in the item window, or closes it with null: back to what it was opened from. */
export function openItem(item: ItemWindowRequest | null) {
  if (item) push({ ...here(), item });
  else change({ ...history, at: history.places.findLastIndex((place, index) => index <= history.at && place.item === null) });
}

/**
 * Takes what is gone out of the history: every place where `key` is not one
 * of `values` shows the screen without it, and is no step when the place
 * beside it already does.
 */
export function keepInHistory(screen: ScreenId, key: string, values: readonly string[]) {
  const gone = ({ screen: at, view }: Place) => at === screen && typeof view[key] === "string" && !values.includes(view[key]);
  if (!history.places.some(gone)) return;
  const places: Place[] = [];
  let at = 0;
  history.places.forEach((old, index) => {
    const place = gone(old) ? { ...old, view: { ...old.view, [key]: null } } : old;
    const last = places.at(-1);
    if (!last || !samePlace(last, place)) places.push(place);
    if (index === history.at) at = places.length - 1;
  });
  change({ ...history, places, at });
}

const move = (by: -1 | 1) => {
  const at = history.at + by;
  if (at in history.places) change({ places: history.places, at, moves: history.moves + 1 });
};

/** Shows the place before this one, if there is one. */
export const goBack = () => {
  move(-1);
};

/** Shows the place that going back left, if there is one. */
export const goForward = () => {
  move(1);
};

/** For tests: the screen that is shown. */
export const currentScreen = (): ScreenId => here().screen;

/** For tests: back to the start, without steps. */
export const resetHistory = () => {
  history = EMPTY;
  for (const listener of listeners) listener();
};

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** The screen the main window shows. */
export const useCurrentScreen = (): ScreenId => useSyncExternalStore(subscribe, here).screen;

/** What the item window shows; null while it is closed. */
export const useOpenItem = (): ItemWindowRequest | null => useSyncExternalStore(subscribe, here).item;

/** Changes every time the player goes back or forward. */
export const useHistoryMoves = (): number => useSyncExternalStore(subscribe, () => history.moves);

/** Like `useState` for a part of a screen that is a step in the history, such as its tab. Null closes it. */
export function useView<S extends ScreenId, K extends keyof ScreenViews[S] & string>(
  screen: S,
  key: K,
): [ScreenViews[S][K], (value: ScreenViews[S][K]) => void] {
  const place = useSyncExternalStore(subscribe, here);
  const view = place.screen === screen ? place.view : startOf(screen);
  return [
    view[key] as ScreenViews[S][K],
    (value) => {
      if (value === null) {
        closeView(screen, key);
        return;
      }
      const part: Partial<ScreenViews[S]> = {};
      part[key] = value;
      openScreen(screen, part);
    },
  ];
}
