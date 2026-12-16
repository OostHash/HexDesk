import { ChevronRight } from "lucide-react";
import type { ReactNode } from "react";
import { useBountyRewards } from "../../../api/worldstate";
import { bountyLabel, cycleDetail, rotationLabel, type WorldLocation } from "../../../domain/locations";
import { countMissing, missingLabel } from "../../../domain/rewards";
import { formatDuration, untilExpiry } from "../../../domain/time";
import { BOUNTY_KEYS, getTimerInfo, type TimerId } from "../../../domain/timers";
import { Badge, Card, Icon } from "../../../primitives/display";
import { stateTone } from "../stateTones";
import type { TimersTabProps } from "../tabs.types";
import { PinButton } from "./TimerTile";

function Row({ id, ws, now, pin, children }: TimersTabProps & { id: TimerId; children: ReactNode }) {
  const info = getTimerInfo(id, ws);
  if (!info) return null;
  return (
    <div className="flex items-center gap-2">
      {children}
      <span className="ms-auto shrink-0 text-sm font-semibold whitespace-nowrap tabular-nums">{formatDuration(untilExpiry(info.expiry, now))}</span>
      <PinButton {...pin(id)} />
    </div>
  );
}

type Props = TimersTabProps & { location: WorldLocation; onOpen: () => void };

/** A location with its cycle and its bounties, each with the time left and a pin. The name opens the details. */
export function LocationCard({ location, onOpen, ...props }: Props) {
  const { id, name, cycle, bounties } = location;
  const state = cycle && getTimerInfo(cycle, props.ws)?.state;
  const tone = stateTone(state ?? "");
  const listed = bounties && props.ws.bounties?.[BOUNTY_KEYS[bounties]];
  const rotation = rotationLabel(listed?.rotation ?? null);
  const rewards = useBountyRewards();
  const missing = countMissing(listed?.jobs.map((job) => rewards[job.id]) ?? []);
  return (
    <li>
      <Card padding="sm" className="h-full">
        <h2 className="flex text-sm font-semibold">
          <button
            type="button"
            data-details={id}
            onClick={onOpen}
            className="flex min-w-0 flex-1 items-center gap-1 rounded-sm text-start hover:text-accent"
          >
            <span className="truncate">{name}</span>
            <Icon icon={ChevronRight} size="xs" className="text-muted" />
          </button>
        </h2>
        {cycle && (
          <Row id={cycle} {...props}>
            <Badge tone={tone.tone} style={tone.style}>
              {state}
            </Badge>
            <span className="min-w-0 truncate text-xs text-muted">{cycleDetail(cycle, props.ws)}</span>
          </Row>
        )}
        {bounties && (
          <Row id={bounties} {...props}>
            <span className="shrink-0 text-xs">{bountyLabel(bounties, props.ws)}</span>
            {rotation && <span className="min-w-0 truncate text-xs text-muted">{rotation}</span>}
          </Row>
        )}
        {missing > 0 && (
          <div>
            <Badge tone="success">{missingLabel(missing)}</Badge>
          </div>
        )}
      </Card>
    </li>
  );
}
