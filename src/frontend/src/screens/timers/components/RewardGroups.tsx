import { useId } from "react";
import type { RewardGroup } from "../../../domain/rewards";
import { cn } from "../../../primitives/cn";
import { RewardList } from "./RewardList";

function Group({ group }: { group: RewardGroup }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex min-w-0 break-inside-avoid flex-col gap-1">
      <h4 id={id} className="text-xs font-semibold text-muted">
        {group.name}
      </h4>
      <RewardList labelledBy={id} rewards={group.rewards} />
    </section>
  );
}

type Props = {
  id?: string;
  groups: readonly RewardGroup[];
  /** Fills columns one after the other instead of rows, for groups of very different lengths. */
  columns?: boolean;
  className?: string;
};

/** Rewards side by side, per stage or table. */
export function RewardGroups({ id, groups, columns = false, className }: Props) {
  return (
    <div
      id={id}
      className={cn(columns ? "columns-3xs gap-x-6 *:mb-4" : "grid grid-cols-[repeat(auto-fit,minmax(13rem,1fr))] gap-x-6 gap-y-4", className)}
    >
      {groups.map((group) => (
        <Group key={group.name} group={group} />
      ))}
    </div>
  );
}
