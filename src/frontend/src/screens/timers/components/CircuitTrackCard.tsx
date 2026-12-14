import { ChevronDown } from "lucide-react";
import { useId, useState } from "react";
import type { CircuitTier, CircuitTrack } from "../../../domain/rewards";
import { cn } from "../../../primitives/cn";
import { Badge, Card, Icon } from "../../../primitives/display";
import { RewardList } from "./RewardList";

function Tier({ tier }: { tier: CircuitTier }) {
  const [expanded, setExpanded] = useState(false);
  const labelId = useId();
  const bodyId = useId();
  const open = expanded && tier.rewards.length > 0;
  const name = `Tier ${String(tier.tier)}${tier.repeats ? "+" : ""}`;
  const label = (
    <span id={labelId} className="flex min-w-0 items-baseline gap-2">
      <span className="w-14 shrink-0 text-xs text-muted">{name}</span> <span className="min-w-0">{tier.label}</span>
    </span>
  );
  return (
    <li className="border-b border-border/60 py-1.5 text-sm last:border-b-0">
      <div className="flex items-center gap-2">
        {tier.rewards.length === 0 ? (
          label
        ) : (
          <button
            type="button"
            aria-expanded={open}
            aria-controls={bodyId}
            onClick={() => {
              setExpanded(!expanded);
            }}
            className="flex min-w-0 items-center gap-1 rounded-sm text-start hover:text-accent"
          >
            {label}
            <Icon
              icon={ChevronDown}
              size="xs"
              className={cn("text-muted transition-transform motion-reduce:transition-none", !open && "-rotate-90")}
            />
          </button>
        )}
        <span className="ms-auto shrink-0 text-xs text-muted tabular-nums">
          {tier.repeats && "+"}
          {tier.progress.toLocaleString("en-US")}
        </span>
      </div>
      {open && (
        <div id={bodyId} className="ps-16 pt-1">
          <RewardList labelledBy={labelId} rewards={tier.rewards} className="max-h-64 overflow-y-auto pe-2" />
        </div>
      )}
    </li>
  );
}

const TITLE = { normal: "Normal", "steel-path": "Steel Path" } as const;

/** One track of The Circuit: the choices of this week, and its tiers with the progress each takes. */
export function CircuitTrackCard({ track }: { track: CircuitTrack }) {
  const id = useId();
  return (
    <section aria-labelledby={id}>
      <Card padding="md">
        <div className="flex items-center gap-2">
          <h4 id={id} className="text-sm font-semibold">
            {TITLE[track.id]}
          </h4>
          <span className="ms-auto text-xs text-muted">Progress</span>
        </div>
        {track.choices.length > 0 && (
          <div className="flex flex-wrap items-center gap-1">
            {track.choices.map((choice) => (
              <Badge key={choice.unique_name} tone={choice.missing ? "success" : "neutral"}>
                {choice.name.replace(/ Incarnon Genesis$/, "")}
                {choice.missing && " · Missing"}
              </Badge>
            ))}
          </div>
        )}
        <ol aria-label={`${TITLE[track.id]} tiers`} className="flex flex-col">
          {track.tiers.map((tier) => (
            <Tier key={tier.tier} tier={tier} />
          ))}
        </ol>
      </Card>
    </section>
  );
}
