import { useId } from "react";
import { useClock } from "../../../api/statistics";
import { useCircuit } from "../../../api/worldstate";
import { formatClockTime } from "../../../domain/changelog";
import { formatDuration, untilExpiry } from "../../../domain/time";
import { Badge, Card } from "../../../primitives/display";
import { stateTone } from "../stateTones";
import type { TimersTabProps } from "../tabs.types";
import { CircuitChoices } from "./CircuitChoices";
import { CircuitTrackCard } from "./CircuitTrackCard";
import { PinButton } from "./TimerTile";

/** What Duviri has instead of bounties: the moods to come and the tiers of The Circuit. */
export function DuviriDetails({ ws, now, pin }: TimersTabProps) {
  const moodsId = useId();
  const circuitId = useId();
  const { clock, locale } = useClock();
  const moods = ws.duviri?.upcoming ?? [];
  const tracks = useCircuit();
  return (
    <div className="flex flex-col gap-6">
      {moods.length > 0 && (
        <section aria-labelledby={moodsId} className="max-w-xl">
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
        <section aria-labelledby={circuitId} className="flex flex-col gap-3">
          <div className="flex items-center gap-2">
            <h3 id={circuitId} className="text-sm font-semibold">
              The Circuit
            </h3>
            <span className="text-xs text-muted">this week</span>
            <span className="ms-auto text-sm font-semibold tabular-nums">{formatDuration(untilExpiry(ws.circuit.expiry, now))}</span>
            <PinButton {...pin("circuit")} />
          </div>
          {tracks.length === 0 ? (
            <CircuitChoices circuit={ws.circuit} />
          ) : (
            <div className="grid items-start gap-3 md:grid-cols-2">
              {tracks.map((track) => (
                <CircuitTrackCard key={track.id} track={track} />
              ))}
            </div>
          )}
        </section>
      )}
    </div>
  );
}
