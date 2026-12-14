import { Globe } from "lucide-react";
import type { TimerId } from "../../domain/timers";
import { ScreenSection } from "../../patterns/ScreenSection";
import { TileGrid } from "../../patterns/TileGrid";
import { EmptyState } from "../../primitives/display";
import { WorldstateTimer } from "./components/WorldstateTimer";
import type { TimersTabProps } from "./tabs.types";

const BOUNTIES = ["bounty-cetus", "bounty-vallis", "bounty-cambion", "bounty-zariman", "bounty-hex"] as const satisfies readonly TimerId[];

/** World: the cycles of the open worlds and when their bounties reset. */
export function WorldTab(props: TimersTabProps) {
  const { ws } = props;
  const hasCycles = [ws.cetus, ws.vallis, ws.cambion, ws.zariman, ws.duviri].some(Boolean);
  const hasBounties = Object.keys(ws.bounties ?? {}).length > 0;
  if (!hasCycles && !hasBounties) return <EmptyState icon={Globe} title="No world cycles right now." />;

  return (
    <>
      {hasCycles && (
        <ScreenSection title="World Cycles">
          <TileGrid>
            <WorldstateTimer id="cetus-cycle" detail={`until ${ws.cetus?.isDay ? "Night" : "Day"}`} {...props} />
            <WorldstateTimer id="vallis-cycle" detail={`until ${ws.vallis?.isWarm ? "Cold" : "Warm"}`} {...props} />
            <WorldstateTimer id="cambion-cycle" detail="next cycle" kind="cambion" {...props} />
            <WorldstateTimer id="zariman-cycle" detail="until reset" {...props} />
            <WorldstateTimer id="duviri-spiral" detail={`until ${ws.duviri?.next ?? ""}`} {...props} />
          </TileGrid>
        </ScreenSection>
      )}
      {hasBounties && (
        <ScreenSection title="Bounties">
          <TileGrid>
            {BOUNTIES.map((id) => (
              <WorldstateTimer key={id} id={id} detail="until reset" {...props} />
            ))}
          </TileGrid>
        </ScreenSection>
      )}
    </>
  );
}
