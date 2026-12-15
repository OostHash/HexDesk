import { Sparkles } from "lucide-react";
import { useClock } from "../../api/statistics";
import { formatClockTime } from "../../domain/changelog";
import { formatDuration, untilExpiry } from "../../domain/time";
import { Badge, Card, EmptyState } from "../../primitives/display";
import { CircuitTracks } from "./components/CircuitTracks";
import { ResetSection } from "./components/ResetSection";
import { stateTone } from "./stateTones";
import type { TimersTabProps } from "./tabs.types";

/** Duviri: the mood of the Spiral with the moods to come, and The Circuit of this week. */
export function DuviriTab({ ws, now, pin }: TimersTabProps) {
  const { clock, locale } = useClock();
  const { duviri, circuit } = ws;
  if (!duviri && !circuit) return <EmptyState icon={Sparkles} title="No Duviri data right now." />;
  const mood = duviri && stateTone(duviri.mood);
  return (
    <>
      {duviri && mood && (
        <ResetSection title="Duviri Spiral" label="Changes" expiry={duviri.expiry} now={now} pin={pin("duviri-spiral")}>
          <Card padding="md" className="max-w-xl">
            <div className="flex items-center gap-2 text-sm">
              <span className="text-muted">Now</span>
              <Badge tone={mood.tone} style={mood.style}>
                {duviri.mood}
              </Badge>
              <span className="ms-auto text-xs text-muted">until {duviri.next}</span>
            </div>
            <ol aria-label="Upcoming moods" className="flex flex-col border-t border-border pt-1">
              {duviri.upcoming.map(({ mood: next, start }) => {
                const tone = stateTone(next);
                return (
                  <li key={start} className="flex items-center gap-3 border-b border-border/60 py-1.5 text-sm last:border-b-0">
                    <Badge tone={tone.tone} style={tone.style}>
                      {next}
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
        </ResetSection>
      )}
      {circuit && (
        <ResetSection title="The Circuit" expiry={circuit.expiry} showWeekday now={now} pin={pin("circuit")}>
          <div className="max-w-5xl">
            <CircuitTracks circuit={circuit} />
          </div>
        </ResetSection>
      )}
    </>
  );
}
