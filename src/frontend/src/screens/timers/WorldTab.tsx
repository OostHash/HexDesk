import { Globe } from "lucide-react";
import { activeLocations, type LocationId } from "../../domain/locations";
import { TileGrid } from "../../patterns/TileGrid";
import { EmptyState } from "../../primitives/display";
import { LocationCard } from "./components/LocationCard";
import { LocationDetails } from "./components/LocationDetails";
import type { TimersTabProps } from "./tabs.types";
import { useDetailsFocus } from "./useDetailsFocus";

type Props = TimersTabProps & {
  /** The location whose details are open; null for the cards. */
  selected: LocationId | null;
  onSelect: (id: LocationId | null) => void;
  /** Opens The Circuit in Daily & Weekly. */
  onOpenCircuit: () => void;
};

/** World: a card per location with its cycle and bounties, or the details of one of them. */
export function WorldTab({ selected, onSelect, onOpenCircuit, ...props }: Props) {
  const { listRef, backRef, onUse } = useDetailsFocus(selected);

  const locations = activeLocations(props.ws);
  if (locations.length === 0) return <EmptyState icon={Globe} title="No world cycles right now." />;

  const open = locations.find((location) => location.id === selected);
  if (open) {
    return (
      <LocationDetails
        location={open}
        backRef={backRef}
        onOpenCircuit={onOpenCircuit}
        onBack={() => {
          onUse(open.id);
          onSelect(null);
        }}
        {...props}
      />
    );
  }
  return (
    <div ref={listRef} className="p-4 lg:p-6">
      <TileGrid min="lg">
        {locations.map((location) => (
          <LocationCard
            key={location.id}
            location={location}
            onOpen={() => {
              onUse(location.id);
              onSelect(location.id);
            }}
            {...props}
          />
        ))}
      </TileGrid>
    </div>
  );
}
