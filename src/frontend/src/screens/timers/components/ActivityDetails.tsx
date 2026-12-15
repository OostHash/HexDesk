import { ArrowLeft } from "lucide-react";
import type { ReactNode, Ref } from "react";
import { useActivityRewards } from "../../../api/worldstate";
import type { ActivityId } from "../../../domain/activities";
import { formatDuration, untilExpiry } from "../../../domain/time";
import { getTimerInfo, TIMER_LABELS } from "../../../domain/timers";
import type { WorldState } from "../../../domain/worldstate.types";
import { ScreenSection } from "../../../patterns/ScreenSection";
import { Button } from "../../../primitives/actions";
import { Badge, domainTone } from "../../../primitives/display";
import { stateTone } from "../stateTones";
import type { TimersTabProps } from "../tabs.types";
import { ArchimedeaDetails } from "./ArchimedeaDetails";
import { CalendarDays } from "./CalendarDays";
import { CircuitTracks } from "./CircuitTracks";
import { DetailsCard } from "./DetailsCard";
import { RewardGroups } from "./RewardGroups";
import { RewardList } from "./RewardList";
import { PinButton } from "./TimerTile";

type Mission = { type: string; place: string; modifier?: string; faction?: string | null };

function MissionList({ name, missions }: { name: string; missions: readonly Mission[] }) {
  return (
    <DetailsCard title="Missions">
      {() => (
        <ol aria-label={`${name} missions`} className="flex flex-col">
          {missions.map(({ type, place, modifier, faction }, index) => (
            <li key={index} className="flex flex-wrap items-center gap-x-2 border-b border-border/60 py-1.5 text-sm last:border-b-0">
              <span className="w-4 text-muted tabular-nums">{index + 1}</span>
              <span>{type}</span>
              {modifier && (
                <Badge tone="domain" style={domainTone("ducat")}>
                  {modifier}
                </Badge>
              )}
              {faction && <Badge>{faction}</Badge>}
              <span className="ms-auto text-muted">{place}</span>
            </li>
          ))}
        </ol>
      )}
    </DetailsCard>
  );
}

function FloorList({ name, floors }: { name: string; floors: NonNullable<WorldState["descendia"]>["floors"] }) {
  return (
    <DetailsCard title="Floors">
      {() => (
        <ol aria-label={`${name} floors`} className="grid grid-cols-[repeat(auto-fill,minmax(12rem,1fr))] gap-x-6">
          {floors.map(({ floor, type }) => (
            <li key={floor} className="flex items-center gap-2 border-b border-border/60 py-1.5 text-sm">
              <span className="w-5 text-end text-muted tabular-nums">{floor}</span>
              <span>{type}</span>
            </li>
          ))}
        </ol>
      )}
    </DetailsCard>
  );
}

function content(id: ActivityId, ws: WorldState): ReactNode {
  const name = TIMER_LABELS[id];
  switch (id) {
    case "sortie":
      return (
        ws.sortie && (
          <MissionList
            name={name}
            missions={ws.sortie.variants.map(({ missionType, modifier, node }) => ({ type: missionType, place: node, modifier }))}
          />
        )
      );
    case "archon-hunt":
      return ws.archonHunt && <MissionList name={name} missions={ws.archonHunt.missions.map(({ type, node }) => ({ type, place: node }))} />;
    case "circuit":
      return ws.circuit && <CircuitTracks circuit={ws.circuit} />;
    case "deep-archimedea":
      return ws.deepArchimedea && <ArchimedeaDetails name={name} archimedea={ws.deepArchimedea} />;
    case "temporal-archimedea":
      return ws.temporalArchimedea && <ArchimedeaDetails name={name} archimedea={ws.temporalArchimedea} />;
    case "calendar-1999":
      return ws.calendar && <CalendarDays calendar={ws.calendar} />;
    case "incursions":
      return (
        ws.incursions && (
          <MissionList
            name={name}
            missions={ws.incursions.missions.map(({ node, type, faction }) => ({ type: type ?? "Mission", place: node, faction }))}
          />
        )
      );
    case "descendia":
      return ws.descendia && <FloorList name={name} floors={ws.descendia.floors} />;
  }
}

type Props = TimersTabProps & { id: ActivityId; onBack: () => void; backRef: Ref<HTMLButtonElement> };

/** Details of one activity, in place of the cards. The heading holds its state, time left and pin. */
export function ActivityDetails({ id, onBack, backRef, ...props }: Props) {
  const { ws, now, pin } = props;
  const rewards = useActivityRewards()[id];
  const info = getTimerInfo(id, ws);
  const tone = info && stateTone(info.state, id === "circuit" ? "circuit" : undefined);
  const boss = id === "sortie" ? ws.sortie?.boss : undefined;
  const single = rewards?.length === 1 ? rewards[0] : undefined;
  return (
    <ScreenSection
      title={TIMER_LABELS[id]}
      actions={
        <>
          {boss && <span className="text-xs text-muted">{boss}</span>}
          {info && tone && info.state !== "Weekly" && (
            <Badge tone={tone.tone} style={tone.style}>
              {info.state}
            </Badge>
          )}
          {info && <span className="text-sm font-semibold whitespace-nowrap tabular-nums">{formatDuration(untilExpiry(info.expiry, now))}</span>}
          <PinButton {...pin(id)} />
          <Button ref={backRef} size="sm" variant="ghost" leadingIcon={ArrowLeft} onClick={onBack}>
            All activities
          </Button>
        </>
      }
    >
      <div className="flex max-w-5xl flex-col gap-4">
        {content(id, ws)}
        {/* The calendar shows its rewards per day. */}
        {rewards &&
          id !== "calendar-1999" &&
          (single ? (
            <DetailsCard title={single.name}>{(titleId) => <RewardList labelledBy={titleId} rewards={single.rewards} />}</DetailsCard>
          ) : (
            <DetailsCard title="Rewards">{() => <RewardGroups groups={rewards} />}</DetailsCard>
          ))}
      </div>
    </ScreenSection>
  );
}
