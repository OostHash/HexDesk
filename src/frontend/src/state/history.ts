import { useSyncExternalStore } from "react";

/**
 * Where the main window is and where it was: the screen with its tab, as a
 * list of places to go back and forward in. Every other window has a page of
 * its own and does not use this.
 */

export type InventoryTab = "items" | "sets" | "mods" | "syndicates" | "labs" | "vendors";
export type RelicsTab = "relics" | "planner";
export type RivensTab = "analyzer" | "owned";
export type TimersTab = "world" | "fissures" | "resets" | "duviri" | "nightwave" | "invasions" | "events";
export type MarketTab = "trading" | "trade-report" | "item-report";
export type SettingsTab = "general" | "appearance" | "overlays" | "market" | "filters" | "data" | "debugging" | "console" | "about";

/**
 * What of a screen belongs to its place in the history. Searching, filtering
 * and sorting stay out: they would take many steps to get past.
 */
type ScreenViews = {
  inventory: { tab: InventoryTab };
  foundry: Record<string, never>;
  relics: { tab: RelicsTab };
  rivens: { tab: RivensTab };
  timers: { tab: TimersTab };
  market: { tab: MarketTab };
  settings: { tab: SettingsTab };
};

export type ScreenId = keyof ScreenViews;

type Place = { readonly screen: ScreenId; readonly view: Readonly<Record<string, unknown>> };

/** How a screen opens from the navigation. */
const START: ScreenViews = {
  inventory: { tab: "items" },
  foundry: {},
  relics: { tab: "relics" },
  rivens: { tab: "analyzer" },
  timers: { tab: "world" },
  market: { tab: "trading" },
  settings: { tab: "general" },
};

const FIRST: Place = { screen: "inventory", view: START.inventory };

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
  a.screen === b.screen && Object.keys({ ...a.view, ...b.view }).every((key) => Object.is(a.view[key], b.view[key]));

/**
 * Shows a screen of the main window, on the given tab or the one it starts
 * on. This is a step in the history and drops the steps forward; opening what
 * is already shown is not.
 */
export function openScreen<S extends ScreenId>(screen: S, view?: Partial<ScreenViews[S]>) {
  const from = here();
  const place: Place = { screen, view: { ...(from.screen === screen ? from.view : startOf(screen)), ...view } };
  if (samePlace(from, place)) return;
  change({ places: [...history.places.slice(0, history.at + 1), place], at: history.at + 1, moves: history.moves });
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

/** Changes every time the player goes back or forward. */
export const useHistoryMoves = (): number => useSyncExternalStore(subscribe, () => history.moves);

/** Like `useState` for a part of a screen that is a step in the history, such as its tab. */
export function useView<S extends ScreenId, K extends keyof ScreenViews[S] & string>(
  screen: S,
  key: K,
): [ScreenViews[S][K], (value: ScreenViews[S][K]) => void] {
  const place = useSyncExternalStore(subscribe, here);
  const view = place.screen === screen ? place.view : startOf(screen);
  return [
    view[key] as ScreenViews[S][K],
    (value) => {
      const part: Partial<ScreenViews[S]> = {};
      part[key] = value;
      openScreen(screen, part);
    },
  ];
}
