import type { TimerId } from "../../domain/timers";
import type { WorldState } from "../../domain/worldstate.types";
import type { PinProps } from "./components/TimerTile";

/** What every tab of the Timers screen gets from the screen. */
export type TimersTabProps = {
  ws: WorldState;
  now: number;
  pin: (id: TimerId) => PinProps;
};

/** Open state of the expandable tiles. The screen keeps it, so it survives a switch to another tab. */
export type Disclosure = (key: string) => { expanded: boolean; onExpandedChange: (open: boolean) => void };
