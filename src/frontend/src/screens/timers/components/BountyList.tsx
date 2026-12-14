import { useId } from "react";
import { payLabel, rotationLabel } from "../../../domain/locations";
import { levelText } from "../../../domain/rewards";
import type { WsBounty, WsBountyJob } from "../../../domain/worldstate.types";
import { TileGrid } from "../../../patterns/TileGrid";
import { Badge, Card } from "../../../primitives/display";

function BountyCard({ job, currency }: { job: WsBountyJob; currency: string }) {
  const level = levelText(job.minLevel, job.maxLevel);
  const rotation = rotationLabel(job.rotation);
  const pay = payLabel(job.pay, currency);
  return (
    <li>
      <Card padding="sm" className="h-full">
        <span className="text-sm font-semibold">{job.name}</span>
        <div className="flex flex-wrap gap-1">
          {rotation && <Badge tone="accent">{rotation}</Badge>}
          {job.steelPath && <Badge tone="info">Steel Path</Badge>}
          {job.narmer && <Badge tone="warning">Narmer</Badge>}
          {job.vault && <Badge>Vault</Badge>}
        </div>
        <div className="flex flex-col text-xs text-muted">
          <span>{[level, job.masteryReq ? `Mastery Rank ${String(job.masteryReq)}` : null].filter(Boolean).join(" · ")}</span>
          {pay && <span className="tabular-nums">{pay}</span>}
        </div>
      </Card>
    </li>
  );
}

/** The bounties of a location with their levels, rotation and pay. */
export function BountyList({ bounties }: { bounties: WsBounty }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex flex-col gap-3">
      <h3 id={id} className="text-sm font-semibold">
        Bounties
      </h3>
      <TileGrid min="lg">
        {bounties.jobs.map((job) => (
          <BountyCard key={job.id} job={job} currency={bounties.currency} />
        ))}
      </TileGrid>
    </section>
  );
}
