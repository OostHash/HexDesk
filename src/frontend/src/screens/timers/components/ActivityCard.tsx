import { ChevronRight } from "lucide-react";
import { useActivityRewards } from "../../../api/worldstate";
import { activitySummary, type ActivityId } from "../../../domain/activities";
import { countMissing, missingLabel } from "../../../domain/rewards";
import { formatDuration, sharesExpiry, untilExpiry } from "../../../domain/time";
import { getTimerInfo, TIMER_LABELS } from "../../../domain/timers";
import { Badge, Card, Icon } from "../../../primitives/display";
import { stateTone } from "../stateTones";
import type { TimersTabProps } from "../tabs.types";
import { PinButton } from "./TimerTile";

type Props = TimersTabProps & {
  id: ActivityId;
  /** The reset of the heading above. The card shows the time left only when it ends at another time. */
  sharedExpiry: string | undefined;
  onOpen: () => void;
};

/** An activity with its state and a pin. The name opens the details. */
export function ActivityCard({ id, ws, now, pin, sharedExpiry, onOpen }: Props) {
  const info = getTimerInfo(id, ws);
  const rewards = useActivityRewards();
  const missing = countMissing([rewards[id]]);
  if (!info) return null;
  const tone = stateTone(info.state);
  const summary = activitySummary(id, ws);
  return (
    <li>
      <Card padding="sm" className="h-full">
        <div className="flex items-center gap-2">
          <button
            type="button"
            data-details={id}
            onClick={onOpen}
            className="flex min-w-0 flex-1 items-center gap-1 rounded-sm text-start text-sm font-semibold hover:text-accent"
          >
            <span className="truncate">{TIMER_LABELS[id]}</span>
            <Icon icon={ChevronRight} size="xs" className="text-muted" />
          </button>
          {!sharesExpiry(info.expiry, sharedExpiry) && (
            <span className="shrink-0 text-sm font-semibold whitespace-nowrap tabular-nums">{formatDuration(untilExpiry(info.expiry, now))}</span>
          )}
        </div>
        <div className="flex items-center gap-2">
          {/* Under the heading "This week", "Weekly" says nothing. */}
          {info.state !== "Weekly" && (
            <Badge tone={tone.tone} style={tone.style}>
              {info.state}
            </Badge>
          )}
          {missing > 0 && <Badge tone="success">{missingLabel(missing)}</Badge>}
          <span className="ms-auto">
            <PinButton {...pin(id)} />
          </span>
        </div>
        {summary && <p className="text-xs text-muted">{summary}</p>}
      </Card>
    </li>
  );
}
