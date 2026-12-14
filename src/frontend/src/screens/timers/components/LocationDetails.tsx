import { ArrowLeft } from "lucide-react";
import type { Ref } from "react";
import { cycleDetail, type WorldLocation } from "../../../domain/locations";
import { BOUNTY_KEYS } from "../../../domain/timers";
import { ScreenSection } from "../../../patterns/ScreenSection";
import { TileGrid } from "../../../patterns/TileGrid";
import { Button } from "../../../primitives/actions";
import type { TimersTabProps } from "../tabs.types";
import { BountyList } from "./BountyList";
import { WorldstateTimer } from "./WorldstateTimer";

type Props = TimersTabProps & { location: WorldLocation; onBack: () => void; backRef: Ref<HTMLButtonElement> };

/** Details of one location, in place of the cards. */
export function LocationDetails({ location, onBack, backRef, ...props }: Props) {
  const { name, cycle, bounties } = location;
  const listed = bounties && props.ws.bounties?.[BOUNTY_KEYS[bounties]];
  return (
    <ScreenSection
      title={name}
      actions={
        <Button ref={backRef} size="sm" variant="ghost" leadingIcon={ArrowLeft} onClick={onBack}>
          All locations
        </Button>
      }
    >
      <div className="flex flex-col gap-6">
        <TileGrid>
          {cycle && <WorldstateTimer id={cycle} detail={cycleDetail(cycle, props.ws)} {...props} />}
          {bounties && <WorldstateTimer id={bounties} detail="until reset" {...props} />}
        </TileGrid>
        {listed && listed.jobs.length > 0 && <BountyList bounties={listed} />}
      </div>
    </ScreenSection>
  );
}
