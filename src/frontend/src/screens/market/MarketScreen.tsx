import { useUnread } from "../../api/trading";
import { ScreenTabBar } from "../../patterns/ScreenTabBar";
import { Tab, TabList, TabPanel, Tabs } from "../../primitives/navigation";
import { useView } from "../../state/history";
import { openItemWindow } from "../../state/itemWindow";
import { TradeReport } from "./TradeReport";
import { TradingTab } from "./trading/TradingTab";

/**
 * Market: Trading and the trade report on it.
 * Prime Sets and Mods & Arcanes live under Inventory.
 */
export function MarketScreen() {
  const [tab, setTab] = useView("market", "tab");
  const unread = useUnread();

  return (
    <Tabs selectedKey={tab} onSelectionChange={setTab} className="flex min-h-0 flex-1 flex-col gap-0">
      <ScreenTabBar>
        <TabList label="Market" appearance="screen">
          <Tab id="trading">{unread > 0 ? `Trading (${String(unread)} new)` : "Trading"}</Tab>
          <Tab id="trade-report">Trade report</Tab>
        </TabList>
      </ScreenTabBar>
      <TabPanel id="trading" className="flex min-h-0 flex-1 flex-col">
        <TradingTab onEdit={openItemWindow} />
      </TabPanel>
      <TabPanel id="trade-report" className="min-h-0 flex-1 overflow-y-auto p-4 lg:p-6">
        <TradeReport />
      </TabPanel>
    </Tabs>
  );
}
