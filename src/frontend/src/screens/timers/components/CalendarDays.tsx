import { useId } from "react";
import { useActivityRewards } from "../../../api/worldstate";
import type { RewardGroup } from "../../../domain/rewards";
import type { WsCalendar } from "../../../domain/worldstate.types";
import { Condition } from "./Condition";
import { DetailsCard } from "./DetailsCard";
import { RewardList } from "./RewardList";

function Day({ day, rewards }: { day: WsCalendar["days"][number]; rewards: readonly RewardGroup[] | undefined }) {
  const id = useId();
  const name = `Day ${String(day.day)}`;
  const offered = rewards?.find((group) => group.name === name)?.rewards ?? [];
  return (
    <li className="flex flex-col gap-1 border-b border-border/60 py-2 last:border-b-0">
      <span id={id} className="text-sm font-semibold">
        {name}
      </span>
      {day.challenge && (
        <ul aria-label={`${name} challenge`}>
          <Condition condition={day.challenge} />
        </ul>
      )}
      {day.upgrades.length > 0 && (
        <>
          <span className="text-xs text-muted">Choose one upgrade</span>
          <ul aria-label={`${name} upgrades`} className="flex flex-col">
            {day.upgrades.map((upgrade) => (
              <Condition key={upgrade.name} condition={upgrade} />
            ))}
          </ul>
        </>
      )}
      {offered.length > 0 && (
        <>
          <span className="text-xs text-muted">Choose one reward</span>
          <RewardList labelledBy={id} rewards={offered} />
        </>
      )}
    </li>
  );
}

/** The days of the 1999 calendar of this week that hold a challenge, upgrades or rewards. */
export function CalendarDays({ calendar }: { calendar: WsCalendar }) {
  const rewards = useActivityRewards()["calendar-1999"];
  return (
    <DetailsCard title={`${calendar.season} days`} className="max-w-2xl">
      {(id) => (
        <ol aria-labelledby={id} className="flex flex-col">
          {calendar.days.map((day) => (
            <Day key={day.day} day={day} rewards={rewards} />
          ))}
        </ol>
      )}
    </DetailsCard>
  );
}
