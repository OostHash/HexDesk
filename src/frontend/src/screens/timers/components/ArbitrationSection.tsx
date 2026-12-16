import { useClock } from "../../../api/statistics";
import { formatClockTime } from "../../../domain/changelog";
import type { WsArbitration } from "../../../domain/worldstate.types";
import { Badge, Card } from "../../../primitives/display";
import { ResetSection } from "./ResetSection";
import type { PinProps } from "./TimerTile";

/** The arbitration of this hour and the ones after it. The schedule is computed by browse.wf, which the card says. */
export function ArbitrationSection({ arbitration, now, pin }: { arbitration: WsArbitration; now: number; pin: PinProps }) {
  const { clock, locale } = useClock();
  const { current, upcoming, expiry } = arbitration;
  return (
    <ResetSection title="Arbitration" label="Changes" expiry={expiry} now={now} pin={pin}>
      <Card padding="md" className="max-w-xl">
        <div className="flex flex-wrap items-center gap-2 text-sm">
          <span className="font-semibold">{current.type ?? "Mission"}</span>
          {current.faction && <Badge>{current.faction}</Badge>}
          <span className="ms-auto text-muted">{current.node}</span>
        </div>
        {upcoming.length > 0 && (
          <ol aria-label="Next arbitrations" className="flex flex-col border-t border-border pt-1">
            {upcoming.map(({ start, node, type, faction }) => (
              <li key={start} className="flex flex-wrap items-center gap-2 border-b border-border/60 py-1.5 text-sm last:border-b-0">
                <time dateTime={start} className="w-16 text-xs text-muted tabular-nums">
                  {formatClockTime(new Date(start).getTime() / 1000, clock, locale)}
                </time>
                <span>{type ?? "Mission"}</span>
                {faction && <Badge>{faction}</Badge>}
                <span className="ms-auto text-muted">{node}</span>
              </li>
            ))}
          </ol>
        )}
        <p className="text-xs text-muted">Schedule from browse.wf. It can differ from the game.</p>
      </Card>
    </ResetSection>
  );
}
