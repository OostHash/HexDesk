import { useId } from "react";
import { useClock } from "../../../api/statistics";
import { formatClockTime } from "../../../domain/changelog";
import { formatDuration, untilExpiry } from "../../../domain/time";
import { Badge, Card } from "../../../primitives/display";
import { stateTone } from "../stateTones";
import type { TimersTabProps } from "../tabs.types";
import { CircuitChoices } from "./CircuitChoices";
import { PinButton } from "./TimerTile";

/** What Duviri has instead of bounties: the moods to come and The Circuit of this week. */
export function DuviriDetails({ ws, now, pin }: TimersTabProps) {
  const moodsId = useId();
  const circuitId = useId();
  const { clock, locale } = useClock();
  const moods = ws.duviri?.upcoming ?? [];
  return (
    <div className="grid items-start gap-3 md:grid-cols-2">
      {moods.length > 0 && (
        <section aria-labelledby={moodsId}>
          <Card padding="md">
            <h3 id={moodsId} className="text-sm font-semibold">
              Upcoming moods
            </h3>
            <ol aria-labelledby={moodsId} className="flex flex-col">
              {moods.map(({ mood, start }) => {
                const tone = stateTone(mood);
                return (
                  <li key={start} className="flex items-center gap-3 border-b border-border/60 py-1.5 text-sm last:border-b-0">
                    <Badge tone={tone.tone} style={tone.style}>
                      {mood}
                    </Badge>
                    <time dateTime={start} className="ms-auto text-xs text-muted tabular-nums">
                      {formatClockTime(new Date(start).getTime() / 1000, clock, locale)}
                    </time>
                    <span className="w-24 text-end font-semibold tabular-nums">{formatDuration(untilExpiry(start, now))}</span>
                  </li>
                );
              })}
            </ol>
          </Card>
        </section>
      )}
      {ws.circuit && (
        <section aria-labelledby={circuitId}>
          <Card padding="md">
            <div className="flex items-center gap-2">
              <h3 id={circuitId} className="text-sm font-semibold">
                The Circuit
              </h3>
              <span className="ms-auto text-sm font-semibold tabular-nums">{formatDuration(untilExpiry(ws.circuit.expiry, now))}</span>
              <PinButton {...pin("circuit")} />
            </div>
            <CircuitChoices circuit={ws.circuit} />
          </Card>
        </section>
      )}
    </div>
  );
}
