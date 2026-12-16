import { Globe } from "lucide-react";
import { activeLocations } from "../../domain/locations";
import { TileGrid } from "../../patterns/TileGrid";
import { EmptyState } from "../../primitives/display";
import { LocationCard } from "./components/LocationCard";
import { LocationDetails } from "./components/LocationDetails";
import type { TimersTabProps } from "./tabs.types";
import { useDetails } from "./useDetails";

/** World: a card per location with its cycle and bounties, or the details of one of them. */
export function WorldTab(props: TimersTabProps) {
  const locations = activeLocations(props.ws);
  const ids = locations.map((location) => location.id);
  const { listRef, backRef, open: openId, onOpen, onBack } = useDetails("location", ids);
  if (locations.length === 0) return <EmptyState icon={Globe} title="No world cycles right now." />;

  const open = locations.find((location) => location.id === openId);
  if (open) {
    return <LocationDetails location={open} backRef={backRef} onBack={onBack} {...props} />;
  }
  return (
    <div ref={listRef} className="p-4 lg:p-6">
      <TileGrid min="lg">
        {locations.map((location) => (
          <LocationCard
            key={location.id}
            location={location}
            onOpen={() => {
              onOpen(location.id);
            }}
            {...props}
          />
        ))}
      </TileGrid>
    </div>
  );
}
