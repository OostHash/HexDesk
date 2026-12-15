import { useState } from "react";
import { ScreenTabBar } from "../../patterns/ScreenTabBar";
import { Tab, TabList, TabPanel, Tabs } from "../../primitives/navigation";
import { useInventoryFilters } from "../../state/inventoryFilters";
import { openItemWindow } from "../../state/itemWindow";
import { useVendorFocus } from "../../state/navigation";
import { ItemsTab } from "./ItemsTab";
import { ModsTab } from "./ModsTab";
import { SetsTab } from "./SetsTab";
import { StoresTab } from "./StoresTab";
import { VendorsTab } from "./VendorsTab";

type InventoryTab = "items" | "sets" | "mods" | "syndicates" | "labs" | "vendors";

/**
 * Inventory: your items by category, prime sets, mods & arcanes (these open the
 * market item window) and what syndicate stores, research labs and vendors
 * offer (these open the recipe).
 */
export function InventoryScreen() {
  const [tab, setTab] = useState<InventoryTab>("items");

  // The changelog dock opens Inventory on an item by setting the item filters:
  // show the Items tab then, also when another tab was open.
  const [itemFilters] = useInventoryFilters();
  const [seenFilters, setSeenFilters] = useState(itemFilters);
  if (seenFilters !== itemFilters) {
    setSeenFilters(itemFilters);
    setTab("items");
  }
  // Another screen can open a vendor; Vendors shows it and forgets it.
  if (useVendorFocus() !== null && tab !== "vendors") setTab("vendors");

  return (
    <Tabs selectedKey={tab} onSelectionChange={setTab} className="flex min-h-0 flex-1 flex-col gap-0">
      <ScreenTabBar>
        <TabList label="Inventory" className="border-b-0">
          <Tab id="items">Items</Tab>
          <Tab id="sets">Prime Sets</Tab>
          <Tab id="mods">Mods &amp; Arcanes</Tab>
          <Tab id="syndicates">Syndicates</Tab>
          <Tab id="labs">Labs</Tab>
          <Tab id="vendors">Vendors</Tab>
        </TabList>
      </ScreenTabBar>
      <TabPanel id="items" className="flex min-h-0 flex-1 flex-col">
        <ItemsTab />
      </TabPanel>
      <TabPanel id="sets" className="flex min-h-0 flex-1 flex-col">
        <SetsTab />
      </TabPanel>
      <TabPanel id="mods" className="flex min-h-0 flex-1 flex-col">
        <ModsTab onOpen={openItemWindow} />
      </TabPanel>
      <TabPanel id="syndicates" className="flex min-h-0 flex-1 flex-col">
        <StoresTab tab="syndicates" />
      </TabPanel>
      <TabPanel id="labs" className="flex min-h-0 flex-1 flex-col">
        <StoresTab tab="labs" />
      </TabPanel>
      <TabPanel id="vendors" className="flex min-h-0 flex-1 flex-col">
        <VendorsTab />
      </TabPanel>
    </Tabs>
  );
}
