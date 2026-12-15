import type { WsArchimedea } from "../../../domain/worldstate.types";
import { Badge, Card } from "../../../primitives/display";
import { Condition, ConditionLabel } from "./Condition";
import { DetailsCard } from "./DetailsCard";
import { DetailsSection } from "./DetailsSection";

/** The missions of an Archimedea with their deviation and risks, and the personal modifiers. */
export function ArchimedeaDetails({ name, archimedea }: { name: string; archimedea: WsArchimedea }) {
  return (
    <>
      <DetailsSection title="Missions">
        {() => (
          <ol aria-label={`${name} missions`} className="grid grid-cols-[repeat(auto-fit,minmax(16rem,1fr))] gap-3">
            {archimedea.missions.map((mission, index) => (
              <li key={index}>
                <Card padding="sm" className="h-full">
                  <span className="flex items-center gap-2 text-sm font-semibold">
                    <span className="text-muted tabular-nums">{index + 1}</span>
                    {mission.type}
                    <Badge className="ms-auto">{mission.faction}</Badge>
                  </span>
                  {mission.deviation && (
                    <>
                      <ConditionLabel>Deviation</ConditionLabel>
                      <ul aria-label={`${mission.type} deviation`}>
                        <Condition condition={mission.deviation} />
                      </ul>
                    </>
                  )}
                  {mission.risks.length > 0 && (
                    <>
                      <ConditionLabel>Risks</ConditionLabel>
                      <ul aria-label={`${mission.type} risks`} className="flex flex-col">
                        {mission.risks.map((risk) => (
                          <Condition key={risk.name} condition={risk} elite={risk.elite} />
                        ))}
                      </ul>
                    </>
                  )}
                </Card>
              </li>
            ))}
          </ol>
        )}
      </DetailsSection>
      {archimedea.modifiers.length > 0 && (
        <DetailsCard title="Personal modifiers">
          {(id) => (
            <ul aria-labelledby={id} className="grid grid-cols-[repeat(auto-fit,minmax(16rem,1fr))] gap-x-6">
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
