import { getTimerInfo, type TimerId } from "./timers.ts";
import type { WorldState, WsCalendar } from "./worldstate.types.ts";

/** An activity of Daily & Weekly with details of its own, and the reset it follows. */
type Activity = { id: TimerId; reset: "daily" | "weekly" };

export const ACTIVITIES = [
  { id: "sortie", reset: "daily" },
  { id: "incursions", reset: "daily" },
  { id: "archon-hunt", reset: "weekly" },
  { id: "circuit", reset: "weekly" },
  { id: "deep-archimedea", reset: "weekly" },
  { id: "temporal-archimedea", reset: "weekly" },
  { id: "calendar-1999", reset: "weekly" },
  { id: "descendia", reset: "weekly" },
] as const satisfies readonly Activity[];

export type ActivityId = (typeof ACTIVITIES)[number]["id"];

/** The activities that follow a reset and that the worldstate has now. */
export const activeActivities = (ws: WorldState, reset: Activity["reset"]): ActivityId[] =>
  ACTIVITIES.filter((activity) => activity.reset === reset && getTimerInfo(activity.id, ws)).map(({ id }) => id);

/** "3 challenges · 2 upgrades · 4 rewards": what the days of the calendar hold, counted per day. */
function calendarSummary({ days }: WsCalendar): string {
  const count = (n: number, one: string) => `${String(n)} ${n === 1 ? one : `${one}s`}`;
  return [
    count(days.filter((day) => day.challenge).length, "challenge"),
    count(days.filter((day) => day.upgrades.length > 0).length, "upgrade"),
    count(days.filter((day) => day.rewards > 0).length, "reward"),
  ].join(" · ");
}

/** What an activity is about this time, next to its state: the boss or the missions. */
export function activitySummary(id: ActivityId, ws: WorldState): string {
  switch (id) {
    case "sortie":
      return ws.sortie?.boss ?? "";
    case "archon-hunt":
      return ws.archonHunt?.missions.map((mission) => mission.type).join(" · ") ?? "";
    case "circuit":
      return ws.circuit?.normalFrames.join(" · ") ?? "";
    case "deep-archimedea":
      return ws.deepArchimedea?.missions.map((mission) => mission.type).join(" · ") ?? "";
    case "temporal-archimedea":
      return ws.temporalArchimedea?.missions.map((mission) => mission.type).join(" · ") ?? "";
    case "calendar-1999":
      return ws.calendar ? calendarSummary(ws.calendar) : "";
    case "incursions":
      return ws.incursions?.missions.map((mission) => mission.type ?? mission.node).join(" · ") ?? "";
    case "descendia":
      return ws.descendia ? `${String(ws.descendia.floors.length)} floors` : "";
  }
}
