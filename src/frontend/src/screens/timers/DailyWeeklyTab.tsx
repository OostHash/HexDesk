import { CalendarClock } from "lucide-react";
import { activeActivities, type ActivityId } from "../../domain/activities";
import { TileGrid } from "../../patterns/TileGrid";
import { EmptyState } from "../../primitives/display";
import { ActivityCard } from "./components/ActivityCard";
import { ActivityDetails } from "./components/ActivityDetails";
import { NightwaveCard } from "./components/NightwaveCard";
import { ResetSection } from "./components/ResetSection";
import { WorldstateTimer } from "./components/WorldstateTimer";
import type { TimersTabProps } from "./tabs.types";
import { useDetailsFocus } from "./useDetailsFocus";

type Props = TimersTabProps & {
  /** The activity whose details are open; null for the cards. */
  selected: ActivityId | null;
  onSelect: (id: ActivityId | null) => void;
  /** Moves the focus to the details when they open with the tab, for a link from another tab. */
  focusOnOpen?: boolean;
};

/** Daily & Weekly: what follows the daily reset and what follows the weekly one, or the details of one activity. */
export function DailyWeeklyTab({ selected, onSelect, focusOnOpen = false, ...props }: Props) {
  const { ws, now, pin } = props;
  const { listRef, backRef, onUse } = useDetailsFocus(selected, focusOnOpen);
  const today = activeActivities(ws, "daily");
  const week = activeActivities(ws, "weekly");

  if (selected && [...today, ...week].includes(selected)) {
    return (
      <ActivityDetails
        id={selected}
        backRef={backRef}
        onBack={() => {
          onUse(selected);
          onSelect(null);
        }}
        {...props}
      />
    );
  }

  const nightwave = ws.nightwave?.active ? ws.nightwave : undefined;
  const dailyChallenges = nightwave?.challenges.filter((c) => c.kind === "daily") ?? [];
  const weeklyChallenges = nightwave?.challenges.filter((c) => c.kind !== "daily") ?? [];
  const hasToday = [ws.dailyReset, today.length, dailyChallenges.length].some(Boolean);
  const hasWeek = [ws.weeklyReset, week.length, ws.kahl, nightwave].some(Boolean);
  if (!hasToday && !hasWeek) return <EmptyState icon={CalendarClock} title="No daily or weekly activities right now." />;

  const card = (id: ActivityId, sharedExpiry: string | undefined) => (
    <ActivityCard
      key={id}
      id={id}
      sharedExpiry={sharedExpiry}
      onOpen={() => {
        onUse(id);
        onSelect(id);
      }}
      {...props}
    />
  );
  return (
    <div ref={listRef}>
      {hasToday && (
        <ResetSection title="Today" expiry={ws.dailyReset?.expiry} now={now} pin={pin("daily-reset")}>
          <TileGrid min="lg">
            {today.map((id) => card(id, ws.dailyReset?.expiry))}
            {dailyChallenges.length > 0 && (
              <NightwaveCard label="Daily Nightwave challenges" challenges={dailyChallenges} now={now} sharedExpiry={ws.dailyReset?.expiry} />
            )}
          </TileGrid>
        </ResetSection>
      )}
      {hasWeek && (
        <ResetSection title="This week" expiry={ws.weeklyReset?.expiry} showWeekday now={now} pin={pin("weekly-reset")}>
          <TileGrid min="lg">
            {week.map((id) => card(id, ws.weeklyReset?.expiry))}
            <WorldstateTimer id="kahl" sharedExpiry={ws.weeklyReset?.expiry} {...props} />
            {nightwave && (
              <NightwaveCard
                label="Weekly Nightwave challenges"
                challenges={weeklyChallenges}
                now={now}
                sharedExpiry={ws.weeklyReset?.expiry}
                season={{ name: `Season ${String(nightwave.season)}`, expiry: nightwave.expiry, pin: pin("nightwave") }}
              />
            )}
          </TileGrid>
        </ResetSection>
      )}
    </div>
  );
}
