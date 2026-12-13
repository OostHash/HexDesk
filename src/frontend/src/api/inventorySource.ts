import { inventoryNotice, type InventoryNoticeKind } from "../domain/status";
import { useGameState } from "./app";
import { useQuantities } from "./inventory";
import { useSettings } from "./settings";

/** Why the inventory is empty or no longer changes; null while it is kept up to date and until that is known. */
export function useInventorySource(): InventoryNoticeKind | null {
  const { data: settings } = useSettings();
  const { data: quantities } = useQuantities();
  const { running } = useGameState();
  if (!settings || !quantities) return null;
  return inventoryNotice({
    enabled: settings.memoryScannerEnabled === true,
    hasInventory: Object.keys(quantities).length > 0,
    gameRunning: running,
  });
}
