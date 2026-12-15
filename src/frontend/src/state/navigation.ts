import { useSyncExternalStore } from "react";

/**
 * Lets a screen send the main window to another screen. The app shell
 * listens and switches; the target screen reads what to show when it mounts.
 */

type ScreenListener = (screen: string) => void;
const screenListeners = new Set<ScreenListener>();

/** Shows a screen of the main window by its id ("rivens", "foundry"…). */
export function openScreen(screen: string) {
  for (const listener of screenListeners) listener(screen);
}

/** Calls `listener` for every `openScreen`; returns the unsubscribe function. */
export function onOpenScreen(listener: ScreenListener): () => void {
  screenListeners.add(listener);
  return () => {
    screenListeners.delete(listener);
  };
}

let vendorFocus: string | null = null;
const vendorListeners = new Set<() => void>();

const setVendorFocus = (id: string | null) => {
  vendorFocus = id;
  for (const listener of vendorListeners) listener();
};

/** Opens Inventory → Vendors on the vendor with this id ("nightwave"). */
export function openVendor(id: string) {
  setVendorFocus(id);
  openScreen("inventory");
}

/** Forgets the vendor to open, once Vendors shows it. */
export const clearVendorFocus = () => {
  setVendorFocus(null);
};

function subscribeVendor(listener: () => void) {
  vendorListeners.add(listener);
  return () => {
    vendorListeners.delete(listener);
  };
}

/** The id of the vendor to open, or null. */
export function useVendorFocus(): string | null {
  return useSyncExternalStore(subscribeVendor, () => vendorFocus);
}

let rivenFocus: string | null = null;
const focusListeners = new Set<() => void>();

const setRivenFocus = (id: string | null) => {
  rivenFocus = id;
  for (const listener of focusListeners) listener();
};

/** Opens the Rivens screen on My rivens at the riven with this item id. */
export function openRiven(itemId: string) {
  setRivenFocus(itemId);
  openScreen("rivens");
}

/** Forgets the riven to open, so the Rivens screen opens as usual next time. */
export const clearRivenFocus = () => {
  setRivenFocus(null);
};

function subscribeFocus(listener: () => void) {
  focusListeners.add(listener);
  return () => {
    focusListeners.delete(listener);
  };
}

/** The item id of the riven to open, or null. */
export function useRivenFocus(): string | null {
  return useSyncExternalStore(subscribeFocus, () => rivenFocus);
}
