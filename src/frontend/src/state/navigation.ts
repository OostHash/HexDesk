import { useSyncExternalStore } from "react";
import { openScreen } from "./history";

/**
 * Opens a screen of the main window on one thing in it. The target screen
 * reads what to show when it mounts.
 */

let vendorFocus: string | null = null;
const vendorListeners = new Set<() => void>();

const setVendorFocus = (id: string | null) => {
  vendorFocus = id;
  for (const listener of vendorListeners) listener();
};

/** Opens Inventory → Vendors on the vendor with this id ("nightwave"). */
export function openVendor(id: string) {
  setVendorFocus(id);
  openScreen("inventory", { tab: "vendors" });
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
  openScreen("rivens", { tab: "owned" });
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
