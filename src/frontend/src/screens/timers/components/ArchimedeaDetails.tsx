import type { WsArchimedea, WsCondition } from "../../../domain/worldstate.types";
import { Badge } from "../../../primitives/display";
import { DetailsCard } from "./DetailsCard";

function Condition({ condition, elite = false }: { condition: WsCondition; elite?: boolean }) {
  return (
    <li className="flex flex-col py-1">
      <span className="flex items-center gap-2 text-sm">
        {condition.name}
        {elite && <Badge tone="accent">Elite</Badge>}
      </span>
      {condition.description && <span className="text-xs text-muted">{condition.description}</span>}
    </li>
  );
}

/** The missions of an Archimedea with their deviation and risks, and the personal modifiers. */
export function ArchimedeaDetails({ name, archimedea }: { name: string; archimedea: WsArchimedea }) {
  return (
    <>
      <DetailsCard title="Missions">
        {() => (
          <ol aria-label={`${name} missions`} className="grid grid-cols-[repeat(auto-fit,minmax(16rem,1fr))] gap-x-6 gap-y-4">
            {archimedea.missions.map((mission, index) => (
              <li key={index} className="flex flex-col gap-1">
                <span className="flex items-baseline gap-2 text-sm font-semibold">
                  {mission.type}
                  <span className="text-xs font-normal text-muted">{mission.faction}</span>
                </span>
                {mission.deviation && (
                  <>
                    <span className="text-xs text-muted">Deviation</span>
                    <ul aria-label={`${mission.type} deviation`}>
                      <Condition condition={mission.deviation} />
                    </ul>
                  </>
                )}
                {mission.risks.length > 0 && (
                  <>
                    <span className="text-xs text-muted">Risks</span>
                    <ul aria-label={`${mission.type} risks`} className="flex flex-col">
                      {mission.risks.map((risk) => (
                        <Condition key={risk.name} condition={risk} elite={risk.elite} />
                      ))}
                    </ul>
                  </>
                )}
              </li>
            ))}
          </ol>
        )}
      </DetailsCard>
      {archimedea.modifiers.length > 0 && (
        <DetailsCard title="Personal modifiers" className="max-w-xl">
          {(id) => (
            <ul aria-labelledby={id} className="flex flex-col">
              {archimedea.modifiers.map((modifier) => (
                <Condition key={modifier.name} condition={modifier} />
              ))}
            </ul>
          )}
        </DetailsCard>
      )}
    </>
  );
}
