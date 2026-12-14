import { ArrowLeft } from "lucide-react";
import type { Ref } from "react";
import { cycleDetail, type WorldLocation } from "../../../domain/locations";
import { ScreenSection } from "../../../patterns/ScreenSection";
import { TileGrid } from "../../../patterns/TileGrid";
import { Button } from "../../../primitives/actions";
import type { TimersTabProps } from "../tabs.types";
import { WorldstateTimer } from "./WorldstateTimer";

type Props = TimersTabProps & { location: WorldLocation; onBack: () => void; backRef: Ref<HTMLButtonElement> };

/** Details of one location, in place of the cards. */
export function LocationDetails({ location, onBack, backRef, ...props }: Props) {
  const { id, name, cycle, bounties } = location;
  return (
    <ScreenSection
      title={name}
      actions={
        <Button ref={backRef} size="sm" variant="ghost" leadingIcon={ArrowLeft} onClick={onBack}>
          All locations
        </Button>
      }
    >
      <TileGrid>
        {cycle && <WorldstateTimer id={cycle} detail={cycleDetail(cycle, props.ws)} {...(id === "cambion" ? { kind: "cambion" } : {})} {...props} />}
        {bounties && <WorldstateTimer id={bounties} detail="until reset" {...props} />}
      </TileGrid>
    </ScreenSection>
  );
}
