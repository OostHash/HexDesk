import { RefreshCw } from "lucide-react";
import { useState, type ReactNode } from "react";
import { useWorldState } from "../../api/worldstate";
import type { ActivityId } from "../../domain/activities";
import { NO_FISSURE_FILTER } from "../../domain/fissures";
import type { LocationId } from "../../domain/locations";
import { TIMER_LABELS, type TimerId } from "../../domain/timers";
import type { WorldState } from "../../domain/worldstate.types";
import { ScreenTabBar } from "../../patterns/ScreenTabBar";
import { TileGrid } from "../../patterns/TileGrid";
import { Button } from "../../primitives/actions";
import { Alert, Card, Skeleton, Spinner } from "../../primitives/display";
import { Tab, TabList, TabPanel, Tabs } from "../../primitives/navigation";
import { useNow } from "../../state/useNow";
import { NewsButton } from "./components/NewsButton";
import { DailyWeeklyTab } from "./DailyWeeklyTab";
import { DuviriTab } from "./DuviriTab";
import { InvasionsTab } from "./InvasionsTab";
import { NightwaveTab } from "./NightwaveTab";
import { EventsTab } from "./EventsTab";
import { FissuresTab } from "./FissuresTab";
import type { Disclosure } from "./tabs.types";
import { useTimerPreferences } from "./useTimerPreferences";
import { WorldTab } from "./WorldTab";

type Props = {
  /** False while the screen is hidden: countdowns pause. */
  active?: boolean;
};

type TimersTab = "world" | "fissures" | "resets" | "duviri" | "nightwave" | "invasions" | "events";

function LoadingState() {
  return (
    <div aria-busy="true" className="flex flex-col gap-3 p-4">
      <Spinner label="Loading worldstate…" />
      <TileGrid>
        {Array.from({ length: 8 }, (_, i) => (
          <li key={i}>
            <Card padding="sm">
              <Skeleton lines={2} />
            </Card>
          </li>
        ))}
      </TileGrid>
    </div>
  );
}

/** Timers: the open worlds, void fissures, what follows a reset, Duviri, Nightwave, invasions, and events. */
export function TimersScreen({ active = true }: Props) {
  const [tab, setTab] = useState<TimersTab>("world");
  const [location, setLocation] = useState<LocationId | null>(null);
  const [activity, setActivity] = useState<ActivityId | null>(null);
  const [fissureFilter, setFissureFilter] = useState(NO_FISSURE_FILTER);
  const [fissure, setFissure] = useState<string | null>(null);
  const now = useNow(active);
  const worldstate = useWorldState();
  const prefs = useTimerPreferences();
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());

  const pin = (id: TimerId) => ({
    pinned: prefs.favorites.includes(id),
    onTogglePin: () => {
      prefs.toggleFavorite(id);
    },
    name: TIMER_LABELS[id],
  });
  const disclosure: Disclosure = (key) => ({
    expanded: expanded.has(key),
    onExpandedChange: (open) => {
      setExpanded((current) => {
        const next = new Set(current);
        if (open) next.add(key);
        else next.delete(key);
        return next;
      });
    },
  });

  const panel = (id: TimersTab, content: (ws: WorldState) => ReactNode) => (
    <TabPanel id={id} className="min-h-0 flex-1 overflow-y-auto">
      {worldstate.isError && (
        <div className="p-3">
          <Alert
            tone="danger"
            title="Could not load the worldstate"
            action={
              <Button size="sm" leadingIcon={RefreshCw} onClick={() => void worldstate.refetch()}>
                Retry
              </Button>
            }
          >
            {worldstate.data ? "Showing the last known data." : String(worldstate.error)}
          </Alert>
        </div>
      )}
      {worldstate.isPending && <LoadingState />}
      {worldstate.data && content(worldstate.data)}
    </TabPanel>
  );

  return (
    <Tabs selectedKey={tab} onSelectionChange={setTab} className="flex min-h-0 flex-1 flex-col gap-0">
      <ScreenTabBar>
        <TabList label="Timers" className="border-b-0">
          <Tab id="world">World</Tab>
          <Tab id="fissures">Fissures</Tab>
          <Tab id="resets">Daily &amp; Weekly</Tab>
          <Tab id="duviri">Duviri</Tab>
          <Tab id="nightwave">Nightwave</Tab>
          <Tab id="invasions">Invasions</Tab>
          <Tab id="events">Events</Tab>
        </TabList>
        <div className="ms-auto self-center">
          <NewsButton ws={worldstate.data} now={now} />
        </div>
      </ScreenTabBar>
      {panel("world", (ws) => (
        <WorldTab ws={ws} now={now} pin={pin} selected={location} onSelect={setLocation} />
      ))}
      {panel("fissures", (ws) => (
        <FissuresTab
          ws={ws}
          now={now}
          filter={fissureFilter}
          onFilterChange={setFissureFilter}
          selected={fissure}
          onSelect={setFissure}
          watches={prefs.watches}
          notificationsEnabled={prefs.notificationsEnabled}
          onAddWatches={prefs.addWatches}
          onRemoveWatches={prefs.removeWatches}
          onNotificationsChange={prefs.setNotificationsEnabled}
        />
      ))}
      {panel("resets", (ws) => (
        <DailyWeeklyTab ws={ws} now={now} pin={pin} selected={activity} onSelect={setActivity} />
      ))}
      {panel("duviri", (ws) => (
        <DuviriTab ws={ws} now={now} pin={pin} />
      ))}
      {panel("nightwave", (ws) => (
        <NightwaveTab ws={ws} now={now} pin={pin} />
      ))}
      {panel("invasions", (ws) => (
        <InvasionsTab ws={ws} disclosure={disclosure} />
      ))}
      {panel("events", (ws) => (
        <EventsTab ws={ws} now={now} pin={pin} disclosure={disclosure} />
      ))}
    </Tabs>
  );
}
