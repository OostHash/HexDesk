import { useRelicValues } from "../../api/relics";
import { ScreenTabBar } from "../../patterns/ScreenTabBar";
import { Tab, TabList, TabPanel, Tabs } from "../../primitives/navigation";
import { useView } from "../../state/history";
import { PlannerTab } from "./PlannerTab";
import { RelicsTab } from "./RelicsTab";

/** Relics: owned relics with their rewards, and the refinement planner. */
export function RelicsScreen() {
  const [tab, setTab] = useView("relics", "tab");
  const values = useRelicValues();

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <Tabs selectedKey={tab} onSelectionChange={setTab} className="min-h-0 flex-1 gap-0">
        <ScreenTabBar>
          <TabList label="Relics" className="border-b-0">
            <Tab id="relics">Relics</Tab>
            <Tab id="planner">Planner</Tab>
          </TabList>
        </ScreenTabBar>
        {/* Each tab scrolls on its own, under the tab bar. */}
        <TabPanel id="relics" className="flex min-h-0 flex-1 flex-col">
          <RelicsTab values={values} />
        </TabPanel>
        <TabPanel id="planner" className="flex min-h-0 flex-1 flex-col">
          <PlannerTab values={values} />
        </TabPanel>
      </Tabs>
    </div>
  );
}
