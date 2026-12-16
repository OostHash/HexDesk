import { useId } from "react";
import type { FissureRelics } from "../../../domain/fissures";
import { REFINEMENT_LABEL } from "../../../domain/relics";
import { Badge, Card, domainTone } from "../../../primitives/display";
import { ItemLink } from "../../../patterns/ItemLink";

/** The player's relics worth most in a fissure, with the copies owned and the expected platinum. */
export function BestRelics({ relics }: { relics: FissureRelics }) {
  const id = useId();
  return (
    <Card as="section" padding="md" className="max-w-xl">
      <div className="flex flex-col gap-1">
        <h3 id={id} className="text-sm font-semibold">
          Your best relics
        </h3>
        {relics.best.length > 0 && <p className="text-xs text-muted">Expected platinum of one solo run, refined as they are now.</p>}
      </div>
      {relics.best.length === 0 ? (
        <p className="text-sm text-muted">
          {relics.owned === 0 ? "You have no relics for this fissure." : "There are no prices for your relics yet."}
        </p>
      ) : (
        <ol aria-labelledby={id} className="flex flex-col">
          {relics.best.map((relic) => (
            <li
              key={`${relic.unique_name}-${relic.refinement}`}
              className="flex items-center gap-2 border-b border-border/60 py-1.5 text-sm last:border-b-0"
            >
              <ItemLink uniqueName={relic.unique_name} className="truncate">
                {relic.name}
              </ItemLink>
              <Badge>{REFINEMENT_LABEL[relic.refinement]}</Badge>
              <span className="ms-auto shrink-0 text-xs text-muted tabular-nums">{relic.owned.toLocaleString("en-US")} owned</span>
              <span className="w-16 shrink-0 text-end font-semibold text-tone tabular-nums" style={domainTone("price-platinum")}>
                {relic.value.toFixed(1)}p
              </span>
            </li>
          ))}
        </ol>
      )}
    </Card>
  );
}
