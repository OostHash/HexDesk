import { Eye } from "lucide-react";
import { useId } from "react";
import { FISSURE_TIERS, tierTone, type BoardFissure } from "../../../domain/fissures";
import { formatDuration, untilExpiry } from "../../../domain/time";
import { cn } from "../../../primitives/cn";
import { Badge, Card, domainTone } from "../../../primitives/display";

type Props = {
  /** The fissures to show, the one that ends first at the top. */
  fissures: readonly BoardFissure[];
  /** Keys of the fissures a watch matches. */
  watched: ReadonlySet<string>;
  now: number;
};

const MODE_BADGE = { normal: null, hard: "Steel Path", storm: "Storm" } as const;

function FissureCard({ fissure, watched, now }: { fissure: BoardFissure; watched: boolean; now: number }) {
  const mode = MODE_BADGE[fissure.variant];
  return (
    <li>
      <Card padding="sm" className={cn("gap-1", watched && "border-s-2 border-accent bg-accent-soft")}>
        <span className="text-sm font-semibold">{fissure.missionType}</span>
        <span className="text-xs text-muted">{fissure.node}</span>
        <span className="text-sm font-semibold whitespace-nowrap tabular-nums">{formatDuration(untilExpiry(fissure.expiry, now))}</span>
        <div className="flex flex-wrap gap-1">
          {watched && (
            <Badge tone="accent" icon={Eye}>
              Watched
            </Badge>
          )}
          {mode && <Badge tone="info">{mode}</Badge>}
          {fissure.enemy && <Badge>{fissure.enemy}</Badge>}
        </div>
      </Card>
    </li>
  );
}

function TierColumn({ tier, fissures, watched, now }: Props & { tier: string }) {
  const id = useId();
  const tone = tierTone(tier);
  return (
    <section aria-labelledby={id} className="flex min-w-0 flex-col gap-2">
      <h3 id={id} className="flex items-center gap-2 border-b border-border pb-2 text-sm font-semibold">
        <span className="text-tone" style={tone ? domainTone(tone) : undefined}>
          {tier}
        </span>
        <span className="text-xs font-normal text-muted tabular-nums">{fissures.length}</span>
      </h3>
      {fissures.length === 0 ? (
        <p className="text-xs text-muted">None</p>
      ) : (
        <ul className="flex flex-col gap-2">
          {fissures.map((fissure) => (
            <FissureCard key={fissure.key} fissure={fissure} watched={watched.has(fissure.key)} now={now} />
          ))}
        </ul>
      )}
    </section>
  );
}

/** The fissures in one column per relic tier. */
export function FissureBoard({ fissures, watched, now }: Props) {
  return (
    <div className="grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] gap-3">
      {FISSURE_TIERS.map((tier) => (
        <TierColumn key={tier} tier={tier} fissures={fissures.filter((f) => f.tier === tier)} watched={watched} now={now} />
      ))}
    </div>
  );
}
