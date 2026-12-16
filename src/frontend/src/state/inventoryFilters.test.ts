import { expect, it } from "vitest";
import { DEFAULT_INVENTORY_FILTERS } from "../domain/inventory";
import { getInventoryFilters, recentPatch, setInventoryFilters, showRecent } from "./inventoryFilters";

it("showRecent shows Changed recently in a category, in the order of the changelog", () => {
  setInventoryFilters({ ...DEFAULT_INVENTORY_FILTERS, filterPrime: true, search: "x", sortMode: "name-asc" });
  showRecent("Mods");
  expect(getInventoryFilters()).toEqual({ ...DEFAULT_INVENTORY_FILTERS, filterRecent: true, category: "Mods", sortMode: "recent" });
  showRecent();
  expect(getInventoryFilters().category).toBe("all");
  expect(recentPatch(getInventoryFilters(), false)).toEqual({ filterRecent: false, sortMode: "name-asc" });
});

it("keeps a sort chosen while Changed recently is on", () => {
  setInventoryFilters({ ...DEFAULT_INVENTORY_FILTERS, sortMode: "name-asc" });
  expect(recentPatch(getInventoryFilters(), true)).toEqual({ filterRecent: true, sortMode: "recent" });
  expect(recentPatch({ ...getInventoryFilters(), filterRecent: true, sortMode: "plat-desc" }, false).sortMode).toBe("plat-desc");
});
