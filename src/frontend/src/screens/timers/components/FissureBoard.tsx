import { ChevronRight, Eye } from "lucide-react";
import { useId } from "react";
import { FISSURE_TIERS, tierTone, type BoardFissure, type FissureRelics } from "../../../domain/fissures";
import { formatDuration, untilExpiry } from "../../../domain/time";
import { cn } from "../../../primitives/cn";
import { Badge, Card, Icon, domainTone } from "../../../primitives/display";

type Props = {
  /** The fissures to show, the one that ends first at the top. */
  fissures: readonly BoardFissure[];
  /** Keys of the fissures a watch matches. */
  watched: ReadonlySet<string>;
  now: number;
  /** The player's relics by tier; empty without inventory data. */
  relics: ReadonlyMap<string, FissureRelics>;
  onOpen: (key: string) => void;
};

const MODE_BADGE = { normal: null, hard: "Steel Path", storm: "Storm" } as const;

type CardProps = { fissure: BoardFissure; watched: boolean; now: number; onOpen: (key: string) => void };

function FissureCard({ fissure, watched, now, onOpen }: CardProps) {
  const mode = MODE_BADGE[fissure.variant];
  return (
    <li>
      <Card padding="sm" className={cn("gap-1", watched && "border-s-2 border-accent bg-accent-soft")}>
        <button
          type="button"
          data-details={fissure.key}
          onClick={() => {
            onOpen(fissure.key);
          }}
          className="flex items-center gap-1 rounded-sm text-start text-sm font-semibold hover:text-accent"
        >
          {fissure.missionType}
          <Icon icon={ChevronRight} size="xs" className="text-muted" />
        </button>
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

function TierColumn({ tier, fissures, watched, now, relics, onOpen }: Props & { tier: string }) {
  const id = useId();
  const tone = tierTone(tier);
  const owned = relics.get(tier)?.owned;
  return (
    <section aria-labelledby={id} className="flex min-w-0 flex-col gap-2">
      <div className="flex items-center justify-between gap-2 border-b border-border pb-2">
        <h3 id={id} className="flex items-center gap-2 text-sm font-semibold">
          <span className="text-tone" style={tone ? domainTone(tone) : undefined}>
            {tier}
          </span>
          <span className="text-xs font-normal text-muted tabular-nums">{fissures.length}</span>
        </h3>
        {owned !== undefined && (
          <span className="text-xs text-muted tabular-nums">{owned === 1 ? "1 relic" : `${owned.toLocaleString("en-US")} relics`}</span>
        )}
      </div>
      {fissures.length === 0 ? (
        <p className="text-xs text-muted">None</p>
      ) : (
        <ul className="flex flex-col gap-2">
          {fissures.map((fissure) => (
            <FissureCard key={fissure.key} fissure={fissure} watched={watched.has(fissure.key)} now={now} onOpen={onOpen} />
          ))}
        </ul>
      )}
    </section>
  );
}

/** The fissures in one column per relic tier, with how many relics of that tier the player has. */
export function FissureBoard({ fissures, watched, now, relics, onOpen }: Props) {
  return (
    <div className="grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] gap-3">
      {FISSURE_TIERS.map((tier) => (
        <TierColumn
          key={tier}
          tier={tier}
          fissures={fissures.filter((f) => f.tier === tier)}
          watched={watched}
          now={now}
          relics={relics}
          onOpen={onOpen}
        />
      ))}
    </div>
  );
}
