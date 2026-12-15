import { useId } from "react";
import { useActivityRewards } from "../../../api/worldstate";
import type { RewardGroup } from "../../../domain/rewards";
import type { WsCalendar } from "../../../domain/worldstate.types";
import { Badge, Card } from "../../../primitives/display";
import { Condition, ConditionLabel } from "./Condition";
import { DetailsSection } from "./DetailsSection";
import { RewardList } from "./RewardList";

type Day = WsCalendar["days"][number];

/** What a day of the calendar holds, for its badge. */
const kinds = (day: Day, rewards: number): string[] =>
  [day.challenge && "Challenge", day.upgrades.length > 0 && "Upgrade", rewards > 0 && "Reward"].filter((kind): kind is string => Boolean(kind));

function DayCard({ day, rewards }: { day: Day; rewards: readonly RewardGroup[] | undefined }) {
  const id = useId();
  const name = `Day ${String(day.day)}`;
  const offered = rewards?.find((group) => group.name === name)?.rewards ?? [];
  return (
    <li>
      <Card padding="sm" className="h-full">
        <span className="flex items-center gap-2">
          <span id={id} className="text-sm font-semibold">
            {name}
          </span>
          {kinds(day, offered.length).map((kind) => (
            <Badge key={kind} tone={kind === "Reward" ? "success" : kind === "Upgrade" ? "info" : "neutral"}>
              {kind}
            </Badge>
          ))}
        </span>
        {day.challenge && (
          <ul aria-label={`${name} challenge`}>
            <Condition condition={day.challenge} />
          </ul>
        )}
        {day.upgrades.length > 0 && (
          <>
            <ConditionLabel>Choose one</ConditionLabel>
            <ul aria-label={`${name} upgrades`} className="flex flex-col">
              {day.upgrades.map((upgrade) => (
                <Condition key={upgrade.name} condition={upgrade} />
              ))}
            </ul>
          </>
        )}
        {offered.length > 0 && (
          <>
            <ConditionLabel>Choose one</ConditionLabel>
            <RewardList labelledBy={id} rewards={offered} />
          </>
        )}
      </Card>
    </li>
  );
}

/** The days of the 1999 calendar of this week that hold a challenge, upgrades or rewards. */
export function CalendarDays({ calendar }: { calendar: WsCalendar }) {
  const rewards = useActivityRewards()["calendar-1999"];
  return (
    <DetailsSection title={`${calendar.season} days`}>
      {(id) => (
        <ol aria-labelledby={id} className="grid grid-cols-[repeat(auto-fill,minmax(15rem,1fr))] gap-3">
          {calendar.days.map((day) => (
            <DayCard key={day.day} day={day} rewards={rewards} />
          ))}
        </ol>
      )}
    </DetailsSection>
  );
}
