import { ArrowRight, Check, Radio } from "lucide-react";
import { useNightwaveProgress, useNightwaveStanding } from "../../api/worldstate";
import { cacheAge } from "../../domain/cache";
import { formatDuration, sharesExpiry, untilExpiry } from "../../domain/time";
import type { ChallengeProgress, WsChallenge } from "../../domain/worldstate.types";
import { Button } from "../../primitives/actions";
import { Badge, EmptyState } from "../../primitives/display";
import { openVendor } from "../../state/navigation";
import { DetailsCard } from "./components/DetailsCard";
import { ResetSection } from "./components/ResetSection";
import type { TimersTabProps } from "./tabs.types";
import { useClock } from "../../api/statistics";
import { formatDayTime } from "../../domain/changelog";

type ListProps = {
  title: string;
  /** Accessible name of the list. */
  label: string;
  challenges: readonly WsChallenge[];
  now: number;
  /** The reset most of them end at. A challenge shows the time left only when it ends at another time. */
  sharedExpiry: string | undefined;
};

/** "Done", or how far the player is: "116 / 150". Nothing for a challenge not started. */
function Progress({ progress }: { progress: ChallengeProgress | undefined }) {
  if (!progress) return null;
  if (progress.done) {
    return (
      <Badge tone="success" icon={Check}>
        Done
      </Badge>
    );
  }
  const count = progress.progress.toLocaleString("en-US");
  return (
    <span className="text-xs text-muted tabular-nums">
      {progress.required === null ? count : `${count} / ${progress.required.toLocaleString("en-US")}`}
    </span>
  );
}

/** Nightwave challenges with their task, standing and how far the player is. */
function ChallengeList({ title, label, challenges, now, sharedExpiry }: ListProps) {
  const progress = useNightwaveProgress();
  if (challenges.length === 0) return null;
  return (
    <DetailsCard title={title}>
      {() => (
        <ul aria-label={label} className="grid grid-cols-[repeat(auto-fill,minmax(16rem,1fr))] gap-x-6">
          {challenges.map((challenge) => (
            <li key={`${challenge.id}-${challenge.expiry}`} className="flex flex-col gap-1 border-b border-border/60 py-2 text-sm">
              <span className="flex items-center gap-2">
                <span className="min-w-0 truncate font-semibold">{challenge.name}</span>
                {challenge.kind === "elite" && <Badge tone="accent">Elite</Badge>}
                {!sharesExpiry(challenge.expiry, sharedExpiry) && (
                  <span className="ms-auto shrink-0 text-xs text-muted tabular-nums">{formatDuration(untilExpiry(challenge.expiry, now))}</span>
                )}
              </span>
              {challenge.task && <span className="text-xs">{challenge.task}</span>}
              <span className="flex items-center gap-2">
                {challenge.standing !== null && (
                  <span className="text-xs text-muted tabular-nums">{challenge.standing.toLocaleString("en-US")} standing</span>
                )}
                <span className="ms-auto">
                  <Progress progress={progress[challenge.id]} />
                </span>
              </span>
            </li>
          ))}
        </ul>
      )}
    </DetailsCard>
  );
}

/** The player's rank and standing in this season as the last scan read it; nothing without a scan. */
function OwnStanding({ now }: { now: number }) {
  const standing = useNightwaveStanding();
  const { clock, locale } = useClock();
  if (!standing) return null;
  return (
    <p className="text-sm tabular-nums" title={standing.read_at === null ? undefined : `Read ${formatDayTime(standing.read_at, clock, locale)}`}>
      <span className="font-semibold">Rank {standing.rank}</span>
      <span className="text-muted"> · {standing.standing.toLocaleString("en-US")} standing</span>
      {standing.read_at !== null && <span className="text-xs text-muted"> · scanned {cacheAge(Math.floor(standing.read_at / 1000), now)}</span>}
    </p>
  );
}

/** Nightwave: the season, when it ends, the player's rank, and its daily and weekly challenges. */
export function NightwaveTab({ ws, now, pin }: TimersTabProps) {
  const nightwave = ws.nightwave?.active ? ws.nightwave : undefined;
  if (!nightwave) return <EmptyState icon={Radio} title="No Nightwave season right now." />;
  const daily = nightwave.challenges.filter((c) => c.kind === "daily");
  const weekly = nightwave.challenges.filter((c) => c.kind !== "daily");
  return (
    <ResetSection title={`Season ${String(nightwave.season)}`} label="Ends" expiry={nightwave.expiry} showWeekday now={now} pin={pin("nightwave")}>
      <div className="flex max-w-5xl flex-col gap-4">
        <div className="flex flex-wrap items-center gap-3">
          <OwnStanding now={now} />
          <Button
            size="sm"
            variant="ghost"
            trailingIcon={ArrowRight}
            onClick={() => {
              openVendor("nightwave");
            }}
          >
            Nightwave shop
          </Button>
        </div>
        <ChallengeList
          title="Daily challenges"
          label="Daily Nightwave challenges"
          challenges={daily}
          now={now}
          sharedExpiry={ws.dailyReset?.expiry}
        />
        <ChallengeList
          title="Weekly challenges"
          label="Weekly Nightwave challenges"
          challenges={weekly}
          now={now}
          sharedExpiry={ws.weeklyReset?.expiry}
        />
      </div>
    </ResetSection>
  );
}
