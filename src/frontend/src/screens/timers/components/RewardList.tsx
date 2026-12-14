import { chanceText, type Reward } from "../../../domain/rewards";
import { cn } from "../../../primitives/cn";
import { Badge } from "../../../primitives/display";
import { openItemInfo } from "../../../state/itemInfo";

/** "3 Forma", marked when it is missing. A reward the catalogue lists opens its item window. */
export function RewardName({ reward }: { reward: Reward }) {
  const { unique_name: uniqueName, name, category, count, missing } = reward;
  const label = count > 1 ? `${count.toLocaleString("en-US")} ${name}` : name;
  return (
    <>
      {category === null ? (
        <span className="min-w-0">{label}</span>
      ) : (
        <button
          type="button"
          onClick={() => {
            openItemInfo({ uniqueName, name, category });
          }}
          className="min-w-0 rounded-sm text-start hover:text-accent"
        >
          {label}
        </button>
      )}
      {missing && <Badge tone="success">Missing</Badge>}
    </>
  );
}

function RewardRow({ reward }: { reward: Reward }) {
  const { chance } = reward;
  return (
    <li className="flex items-baseline gap-2 border-b border-border/60 py-1 text-sm last:border-b-0">
      <RewardName reward={reward} />
      {chance !== null && <span className="ms-auto shrink-0 text-xs text-muted tabular-nums">{chanceText(chance)}</span>}
    </li>
  );
}

type Props = {
  /** The id of the heading that names the list. */
  labelledBy: string;
  rewards: readonly Reward[];
  className?: string;
};

/** Rewards with their chance, the missing ones marked. */
export function RewardList({ labelledBy, rewards, className }: Props) {
  return (
    <ul aria-labelledby={labelledBy} className={cn(className)}>
      {rewards.map((reward) => (
        <RewardRow key={`${reward.unique_name}-${String(reward.count)}`} reward={reward} />
      ))}
    </ul>
  );
}
