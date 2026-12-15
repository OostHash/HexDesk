import { ArrowLeft } from "lucide-react";
import type { ReactNode, Ref } from "react";
import { useActivityRewards } from "../../../api/worldstate";
import type { ActivityId } from "../../../domain/activities";
import { TIMER_LABELS } from "../../../domain/timers";
import type { WorldState } from "../../../domain/worldstate.types";
import { ScreenSection } from "../../../patterns/ScreenSection";
import { TileGrid } from "../../../patterns/TileGrid";
import { Button } from "../../../primitives/actions";
import { Badge, domainTone } from "../../../primitives/display";
import type { TimersTabProps } from "../tabs.types";
import { ArchimedeaDetails } from "./ArchimedeaDetails";
import { CalendarDays } from "./CalendarDays";
import { CircuitTracks } from "./CircuitTracks";
import { DetailsCard } from "./DetailsCard";
import { RewardGroups } from "./RewardGroups";
import { WorldstateTimer } from "./WorldstateTimer";

type Mission = { type: string; place: string; modifier?: string };

function MissionList({ name, missions }: { name: string; missions: readonly Mission[] }) {
  return (
    <DetailsCard title="Missions" className="max-w-xl">
      {() => (
        <ol aria-label={`${name} missions`} className="flex flex-col">
          {missions.map(({ type, place, modifier }, index) => (
            <li key={index} className="flex flex-wrap items-center gap-x-2 border-b border-border/60 py-1.5 text-sm last:border-b-0">
              <span>{type}</span>
              {modifier && (
                <Badge tone="domain" style={domainTone("ducat")}>
                  {modifier}
                </Badge>
              )}
              <span className="ms-auto text-muted">{place}</span>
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
    case "descendia":
      return (
        ws.descendia && (
          <MissionList name={name} missions={ws.descendia.floors.map(({ floor, type }) => ({ type, place: `Infernum ${String(floor)}` }))} />
        )
      );
  }
}

type Props = TimersTabProps & { id: ActivityId; onBack: () => void; backRef: Ref<HTMLButtonElement> };

/** Details of one activity, in place of the cards. */
export function ActivityDetails({ id, onBack, backRef, ...props }: Props) {
  const rewards = useActivityRewards()[id];
  return (
    <ScreenSection
      title={TIMER_LABELS[id]}
      actions={
        <Button ref={backRef} size="sm" variant="ghost" leadingIcon={ArrowLeft} onClick={onBack}>
          All activities
        </Button>
      }
    >
      <div className="flex flex-col gap-6">
        <TileGrid min="lg">
          <WorldstateTimer id={id} detail={id === "sortie" ? (props.ws.sortie?.boss ?? "") : "until reset"} {...props} />
        </TileGrid>
        {content(id, props.ws)}
        {/* The calendar shows its rewards per day. */}
        {rewards && id !== "calendar-1999" && (
          <DetailsCard title="Rewards" className={rewards.length === 1 ? "max-w-xl" : ""}>
            {() => <RewardGroups groups={rewards} />}
          </DetailsCard>
        )}
      </div>
    </ScreenSection>
  );
}
