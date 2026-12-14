import { ChevronDown } from "lucide-react";
import { useId, useState } from "react";
import { useBountyRewards } from "../../../api/worldstate";
import { payLabel, rotationLabel } from "../../../domain/locations";
import { chanceText, countMissing, levelText, missingLabel, type BountyReward, type BountyStage } from "../../../domain/rewards";
import type { WsBounty, WsBountyJob } from "../../../domain/worldstate.types";
import { TileGrid } from "../../../patterns/TileGrid";
import { cn } from "../../../primitives/cn";
import { Badge, Card, Icon } from "../../../primitives/display";
import { openItemInfo } from "../../../state/itemInfo";

function Reward({ reward }: { reward: BountyReward }) {
  const { unique_name: uniqueName, name, category, count, chance, missing } = reward;
  const label = count > 1 ? `${count.toLocaleString("en-US")} ${name}` : name;
  return (
    <li className="flex items-baseline gap-2 border-b border-border/60 py-1 text-sm last:border-b-0">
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
      <span className="ms-auto shrink-0 text-xs text-muted tabular-nums">{chanceText(chance)}</span>
    </li>
  );
}

function Stage({ stage }: { stage: BountyStage }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex min-w-0 flex-col gap-1">
      <h4 id={id} className="text-xs font-semibold text-muted">
        {stage.name}
      </h4>
      <ul aria-labelledby={id}>
        {stage.rewards.map((reward) => (
          <Reward key={`${reward.unique_name}-${String(reward.count)}`} reward={reward} />
        ))}
      </ul>
    </section>
  );
}

type CardProps = {
  job: WsBountyJob;
  currency: string;
  /** Absent when the reward table is not known. */
  stages: readonly BountyStage[] | undefined;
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
        {open && (
          <div id={bodyId} className="grid grid-cols-[repeat(auto-fit,minmax(13rem,1fr))] gap-x-6 gap-y-4 border-t border-border pt-3">
            {stages.map((stage) => (
              <Stage key={stage.name} stage={stage} />
            ))}
          </div>
        )}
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
