import { formatDuration, sharesExpiry, untilExpiry } from "../../../domain/time";
import type { WsChallenge } from "../../../domain/worldstate.types";
import { Badge, Card } from "../../../primitives/display";
import { PinButton, type PinProps } from "./TimerTile";

type Props = {
  /** Accessible name of the list. */
  label: string;
  challenges: readonly WsChallenge[];
  now: number;
  /** The reset of the heading above. A challenge shows the time left only when it ends at another time. */
  sharedExpiry: string | undefined;
  /** The season and when it ends. */
  season?: { name: string; expiry: string; pin: PinProps };
};

/** Nightwave challenges with their task and standing, across the full row. */
export function NightwaveCard({ label, challenges, now, sharedExpiry, season }: Props) {
  const countdown = (expiry: string) => formatDuration(untilExpiry(expiry, now));
  return (
    <li className="col-span-full">
      <Card padding="sm">
        <div className="flex items-center gap-2">
          <span className="text-sm font-semibold">Nightwave</span>
          {season && (
            <>
              <Badge>{season.name}</Badge>
              <span className="ms-auto min-w-0 truncate text-xs text-muted">season ends</span>
              <span className="shrink-0 text-sm font-semibold whitespace-nowrap tabular-nums">{countdown(season.expiry)}</span>
              <PinButton {...season.pin} />
            </>
          )}
        </div>
        {challenges.length > 0 && (
          <ul aria-label={label} className="grid grid-cols-[repeat(auto-fill,minmax(16rem,1fr))] gap-x-6 border-t border-border pt-1">
            {challenges.map((challenge) => (
              <li key={`${challenge.id}-${challenge.expiry}`} className="flex flex-col gap-1 py-2 text-sm">
                <span className="flex items-center gap-2">
                  <span className="min-w-0 truncate font-semibold">{challenge.name}</span>
                  {challenge.kind === "elite" && <Badge tone="accent">Elite</Badge>}
                  {!sharesExpiry(challenge.expiry, sharedExpiry) && (
                    <span className="ms-auto shrink-0 text-xs text-muted tabular-nums">{countdown(challenge.expiry)}</span>
                  )}
                </span>
                {challenge.task && <span className="text-xs">{challenge.task}</span>}
                {challenge.standing !== null && (
                  <span className="text-xs text-muted tabular-nums">{challenge.standing.toLocaleString("en-US")} standing</span>
                )}
              </li>
            ))}
          </ul>
        )}
      </Card>
    </li>
  );
}
