import { useCreditsStyle } from "../../../api/credits";
import { levelText, rewardText, type Reward } from "../../../domain/rewards";
import type { WsAlert } from "../../../domain/worldstate.types";
import { Badge, Card } from "../../../primitives/display";
import { RewardName } from "./RewardList";

type Props = {
  alert: WsAlert;
  /** Absent when the heading above the tile already shows it. */
  countdown?: string | undefined;
  /** The rewards as items, to open them and mark the missing ones. Without them the alert's own names show. */
  rewards?: readonly Reward[] | undefined;
};

/** An alert: mission, location, levels, rewards and the time left. */
export function AlertTile({ alert, countdown, rewards }: Props) {
  const credits = useCreditsStyle();
  const level = levelText(alert.minLevel, alert.maxLevel);
  return (
    <li>
      <Card padding="sm" className="h-full">
        <div className="flex items-center gap-2">
          <span className="min-w-0 flex-1 truncate text-sm font-semibold">{alert.missionType}</span>
          {countdown && <span className="shrink-0 text-sm font-semibold whitespace-nowrap tabular-nums">{countdown}</span>}
        </div>
        <span className="truncate text-xs text-muted">{alert.node}</span>
        <div className="flex items-center gap-2 text-xs">
          <Badge>{alert.faction}</Badge>
          {level && <span className="text-muted">{level}</span>}
        </div>
        <div className="flex flex-col text-xs">
          {rewards
            ? rewards.map((reward) => (
                <span key={reward.unique_name} className="flex flex-wrap items-center gap-2">
                  <RewardName reward={reward} />
                </span>
              ))
            : alert.rewards.length > 0 && <span>{rewardText(alert.rewards)}</span>}
          {alert.rewardCredits > 0 && (
            <span className="text-muted tabular-nums">
              {alert.rewardCredits.toLocaleString("en-US")} {credits.name}
            </span>
          )}
        </div>
      </Card>
    </li>
  );
}
