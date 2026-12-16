import { ChevronDown } from "lucide-react";
import { useId, useState } from "react";
import { useBountyRewards } from "../../../api/worldstate";
import { payLabel, rotationLabel } from "../../../domain/locations";
import { countMissing, levelText, missingLabel, type RewardGroup } from "../../../domain/rewards";
import type { WsBounty, WsBountyJob } from "../../../domain/worldstate.types";
import { TileGrid } from "../../../patterns/TileGrid";
import { cn } from "../../../primitives/cn";
import { Badge, Card, Icon } from "../../../primitives/display";
import { RewardGroups } from "./RewardGroups";

type CardProps = {
  job: WsBountyJob;
  currency: string;
  /** Absent when the reward table is not known. */
  stages: readonly RewardGroup[] | undefined;
};

function BountyCard({ job, currency, stages }: CardProps) {
  const [expanded, setExpanded] = useState(false);
  const bodyId = useId();
  const open = expanded && stages !== undefined;
  const level = levelText(job.minLevel, job.maxLevel);
  const rotation = rotationLabel(job.rotation);
  const pay = payLabel(job.pay, currency);
  const missing = countMissing([stages]);
  return (
    <li className={cn(open && "col-span-full")}>
      <Card padding="sm" className={cn("h-full", open && "border-accent/40")}>
        {stages ? (
          <button
            type="button"
            aria-expanded={open}
            aria-controls={bodyId}
            onClick={() => {
              setExpanded(!expanded);
            }}
            className="flex items-center gap-1 rounded-sm text-start text-sm font-semibold hover:text-accent"
          >
            {job.name}
            <Icon
              icon={ChevronDown}
              size="xs"
              className={cn("text-muted transition-transform motion-reduce:transition-none", !open && "-rotate-90")}
            />
          </button>
        ) : (
          <span className="text-sm font-semibold">{job.name}</span>
        )}
        <div className="flex flex-wrap gap-1 empty:hidden">
          {rotation && <Badge tone="accent">{rotation}</Badge>}
          {job.steelPath && <Badge tone="info">Steel Path</Badge>}
          {job.narmer && <Badge tone="warning">Narmer</Badge>}
          {job.vault && <Badge>Vault</Badge>}
          {job.ally && <Badge tone="info">With {job.ally}</Badge>}
          {missing > 0 && <Badge tone="success">{missingLabel(missing)}</Badge>}
        </div>
        {job.task && <p className="text-xs">{job.task}</p>}
        <div className="flex flex-col text-xs text-muted">
          {job.mission && <span>{job.mission}</span>}
          <span>{[level, job.masteryReq ? `Mastery Rank ${String(job.masteryReq)}` : null].filter(Boolean).join(" · ")}</span>
          {pay && <span className="tabular-nums">{pay}</span>}
        </div>
        {open && <RewardGroups id={bodyId} groups={stages} className="border-t border-border pt-3" />}
      </Card>
    </li>
  );
}

/** The bounties of a location with their levels, rotation and pay. A bounty opens to its rewards per stage. */
export function BountyList({ bounties }: { bounties: WsBounty }) {
  const id = useId();
  const rewards = useBountyRewards();
  return (
    <section aria-labelledby={id} className="flex flex-col gap-3">
      <h3 id={id} className="text-sm font-semibold">
        Bounties
      </h3>
      <TileGrid min="lg">
        {bounties.jobs.map((job) => (
          <BountyCard key={job.id} job={job} currency={bounties.currency} stages={rewards[job.id]} />
        ))}
      </TileGrid>
    </section>
  );
}
