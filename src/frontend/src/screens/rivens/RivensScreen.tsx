import { useEffect, useState } from "react";
import { ScreenTabBar } from "../../patterns/ScreenTabBar";
import { useView } from "../../state/history";
import { clearRivenFocus, useRivenFocus } from "../../state/navigation";
import { Tab, TabList, TabPanel, Tabs } from "../../primitives/navigation";
import { AnalyzerTab } from "./AnalyzerTab";
import { MyRivensTab } from "./MyRivensTab";

/** Rivens: the analyzer and the rivens you own. */
export function RivensScreen() {
  const [tab, setTab] = useView("rivens", "tab");
  // Another screen can open a riven (src/frontend/src/state/navigation.ts): My rivens points it out.
  const focus = useRivenFocus();
  const [focusId, setFocusId] = useState(focus);
  if (focus !== null && focus !== focusId) setFocusId(focus);
  // Taken once: coming back to Rivens later opens it as usual.
  useEffect(() => {
    if (focus !== null) clearRivenFocus();
  }, [focus]);
  return (
    <Tabs selectedKey={tab} onSelectionChange={setTab} className="flex min-h-0 flex-1 flex-col gap-0">
      <ScreenTabBar>
        <TabList label="Rivens" className="border-b-0">
          <Tab id="analyzer">Analyzer</Tab>
          <Tab id="owned">My rivens</Tab>
        </TabList>
      </ScreenTabBar>
      <TabPanel id="analyzer" className="min-h-0 flex-1 overflow-y-auto p-4 lg:p-6">
        <AnalyzerTab />
      </TabPanel>
      <TabPanel id="owned" className="min-h-0 flex-1 overflow-y-auto p-4 lg:p-6">
        <MyRivensTab focusId={focusId} />
      </TabPanel>
    </Tabs>
  );
}
