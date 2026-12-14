import { formatDuration, untilExpiry } from "../../../domain/time";
import { getTimerInfo, TIMER_LABELS, type TimerId } from "../../../domain/timers";
import { stateTone } from "../stateTones";
import type { TimersTabProps } from "../tabs.types";
import { TimerTile } from "./TimerTile";

type Props = TimersTabProps & {
  id: TimerId;
  /** e.g. "until Night". */
  detail?: string;
  kind?: Parameters<typeof stateTone>[1];
};

/** Tile of a pinnable timer. Nothing when the worldstate has no data for it. */
export function WorldstateTimer({ id, ws, now, pin, detail, kind }: Props) {
  const info = getTimerInfo(id, ws);
  if (!info) return null;
  return (
    <TimerTile
      name={TIMER_LABELS[id]}
      state={info.state}
      tone={stateTone(info.state, kind)}
      countdown={formatDuration(untilExpiry(info.expiry, now))}
      {...(detail ? { detail } : {})}
      pin={pin(id)}
    />
  );
}
