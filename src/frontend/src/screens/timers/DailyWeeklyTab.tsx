import { CalendarClock } from "lucide-react";
import { activeActivities, type ActivityId } from "../../domain/activities";
import { TileGrid } from "../../patterns/TileGrid";
import { EmptyState } from "../../primitives/display";
import { ActivityCard } from "./components/ActivityCard";
import { ActivityDetails } from "./components/ActivityDetails";
import { ResetSection } from "./components/ResetSection";
import { WorldstateTimer } from "./components/WorldstateTimer";
import type { TimersTabProps } from "./tabs.types";
import { useDetails } from "./useDetails";

/** Daily & Weekly: what follows the daily reset and what follows the weekly one, or the details of one activity. */
export function DailyWeeklyTab(props: TimersTabProps) {
  const { ws, now, pin } = props;
  const today = activeActivities(ws, "daily");
  const week = activeActivities(ws, "weekly");
  const { listRef, backRef, open, onOpen, onBack } = useDetails("activity", [...today, ...week]);

  if (open) {
    return <ActivityDetails id={open} backRef={backRef} onBack={onBack} {...props} />;
  }

  const hasToday = [ws.dailyReset, today.length].some(Boolean);
  const hasWeek = [ws.weeklyReset, week.length, ws.kahl].some(Boolean);
  if (!hasToday && !hasWeek) return <EmptyState icon={CalendarClock} title="No daily or weekly activities right now." />;

  const card = (id: ActivityId, sharedExpiry: string | undefined) => (
    <ActivityCard
      key={id}
      id={id}
      sharedExpiry={sharedExpiry}
      onOpen={() => {
        onOpen(id);
      }}
      {...props}
    />
  );
  return (
    <div ref={listRef}>
      {hasToday && (
        <ResetSection title="Today" expiry={ws.dailyReset?.expiry} now={now} pin={pin("daily-reset")}>
          <TileGrid min="lg">{today.map((id) => card(id, ws.dailyReset?.expiry))}</TileGrid>
        </ResetSection>
      )}
      {hasWeek && (
        <ResetSection title="This week" expiry={ws.weeklyReset?.expiry} showWeekday now={now} pin={pin("weekly-reset")}>
          <TileGrid min="lg">
            {week.map((id) => card(id, ws.weeklyReset?.expiry))}
            <WorldstateTimer id="kahl" sharedExpiry={ws.weeklyReset?.expiry} {...props} />
          </TileGrid>
        </ResetSection>
      )}
    </div>
  );
}
