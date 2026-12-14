import { Check, ChevronDown } from "lucide-react";
import { useId, useState, type ReactNode } from "react";
import type { CircuitProgress, CircuitTier, CircuitTrack } from "../../../domain/rewards";
import { cn } from "../../../primitives/cn";
import { Badge, Card, Icon, ProgressBar } from "../../../primitives/display";
import { RewardList, RewardName } from "./RewardList";

const tierName = (tier: CircuitTier) => `Tier ${String(tier.tier)}${tier.repeats ? "+" : ""}`;

/** A row of a track: what the tier gives, and its progress with a check once the player has made it. */
function TierRow({ tier, children, details }: { tier: CircuitTier; children: ReactNode; details?: ReactNode }) {
  return (
    <li className="border-b border-border/60 py-1.5 text-sm last:border-b-0">
      <div className="flex items-center gap-2">
        {children}
        <span className="ms-auto flex shrink-0 items-center gap-1 text-xs text-muted tabular-nums">
          {tier.reached && (
            <span className="flex items-center gap-1 text-success">
              <Icon icon={Check} size="xs" />
              Reached
            </span>
          )}{" "}
          <span>
            {tier.repeats && "+"}
            {tier.progress.toLocaleString("en-US")}
          </span>
        </span>
      </div>
      {details}
    </li>
  );
}

/** A tier with what the player gets there. */
function OwnTier({ tier }: { tier: CircuitTier }) {
  return (
    <TierRow tier={tier}>
      <span className="flex min-w-0 items-baseline gap-2">
        <span className="w-14 shrink-0 text-xs text-muted">{tierName(tier)}</span>{" "}
        <span className="flex min-w-0 flex-wrap items-baseline gap-x-2">
          {tier.rewards.map((reward) => (
            <RewardName key={reward.unique_name} reward={reward} />
          ))}
        </span>
      </span>
    </TierRow>
  );
}

/** A tier with what it can give, which opens to its rewards. */
function Tier({ tier }: { tier: CircuitTier }) {
  const [expanded, setExpanded] = useState(false);
  const labelId = useId();
  const bodyId = useId();
  const open = expanded && tier.rewards.length > 0;
  const label = (
    <span id={labelId} className="flex min-w-0 items-baseline gap-2">
      <span className="w-14 shrink-0 text-xs text-muted">{tierName(tier)}</span> <span className="min-w-0">{tier.label}</span>
    </span>
  );
  return (
    <TierRow
      tier={tier}
      details={
        open && (
          <div id={bodyId} className="ps-16 pt-1">
            <RewardList labelledBy={labelId} rewards={tier.rewards} className="max-h-64 overflow-y-auto pe-2" />
          </div>
        )
      }
    >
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
          <Icon icon={ChevronDown} size="xs" className={cn("text-muted transition-transform motion-reduce:transition-none", !open && "-rotate-90")} />
        </button>
      )}
    </TierRow>
  );
}

const TITLE = { normal: "Normal", "steel-path": "Steel Path" } as const;

/** "250 / 400 to tier 2". */
const progressText = ({ earned, next_at: nextAt, next_tier: nextTier }: CircuitProgress) =>
  `${earned.toLocaleString("en-US")} / ${nextAt.toLocaleString("en-US")} to tier ${String(nextTier)}`;

/** One track of The Circuit: the choices of this week, the player's progress, and its tiers with the progress each takes. */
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
            {track.choices.map((choice) => {
              const chosen = track.chosen.includes(choice.unique_name);
              return (
                <Badge key={choice.unique_name} tone={chosen ? "accent" : choice.missing ? "success" : "neutral"}>
                  {choice.name.replace(/ Incarnon Genesis$/, "")}
                  {chosen && " · Chosen"}
                  {choice.missing && " · Missing"}
                </Badge>
              );
            })}
          </div>
        )}
        {track.progress && (
          <ProgressBar
            name={`${TITLE[track.id]} progress`}
            value={track.progress.earned}
            max={track.progress.next_at}
            label={progressText(track.progress)}
            className="py-1"
          />
        )}
        <ol aria-label={`${TITLE[track.id]} tiers`} className="flex flex-col">
          {track.tiers.map((tier) => (tier.own ? <OwnTier key={tier.tier} tier={tier} /> : <Tier key={tier.tier} tier={tier} />))}
        </ol>
      </Card>
    </section>
  );
}
