import { ArrowRight } from "lucide-react";
import { useId } from "react";
import { useClock } from "../../../api/statistics";
import { formatClockTime } from "../../../domain/changelog";
import { formatDuration, untilExpiry } from "../../../domain/time";
import { Button } from "../../../primitives/actions";
import { Badge, Card } from "../../../primitives/display";
import { stateTone } from "../stateTones";
import type { TimersTabProps } from "../tabs.types";
import { CircuitChoices } from "./CircuitChoices";
import { DetailsCard } from "./DetailsCard";

type Props = TimersTabProps & {
  /** Opens The Circuit in Daily & Weekly. */
  onOpenCircuit: () => void;
};

/** What Duviri has instead of bounties: the moods to come and what The Circuit offers this week. */
export function DuviriDetails({ ws, now, onOpenCircuit }: Props) {
  const moodsId = useId();
  const { clock, locale } = useClock();
  const moods = ws.duviri?.upcoming ?? [];
  const circuit = ws.circuit;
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
      {circuit && (
        <DetailsCard title="The Circuit" className="max-w-xl">
          {() => (
            <>
              <CircuitChoices circuit={circuit} />
              <div>
                <Button size="sm" variant="ghost" trailingIcon={ArrowRight} onClick={onOpenCircuit}>
                  Tiers and your progress
                </Button>
              </div>
            </>
          )}
        </DetailsCard>
      )}
    </div>
  );
}
