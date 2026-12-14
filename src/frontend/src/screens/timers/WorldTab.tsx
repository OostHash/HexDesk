import { Globe } from "lucide-react";
import { useEffect, useRef } from "react";
import { activeLocations, type LocationId } from "../../domain/locations";
import { TileGrid } from "../../patterns/TileGrid";
import { EmptyState } from "../../primitives/display";
import { LocationCard } from "./components/LocationCard";
import { LocationDetails } from "./components/LocationDetails";
import type { TimersTabProps } from "./tabs.types";

type Props = TimersTabProps & {
  /** The location whose details are open; null for the cards. */
  selected: LocationId | null;
  onSelect: (id: LocationId | null) => void;
};

/** World: a card per location with its cycle and bounties, or the details of one of them. */
export function WorldTab({ selected, onSelect, ...props }: Props) {
  const gridRef = useRef<HTMLDivElement>(null);
  const backRef = useRef<HTMLButtonElement>(null);
  // The button that was used disappears with its view. Only a click moves the
  // focus: coming back from another tab must leave it on the tab bar.
  const moveFocus = useRef<LocationId | null>(null);
  useEffect(() => {
    const from = moveFocus.current;
    if (!from) return;
    moveFocus.current = null;
    if (selected) backRef.current?.focus();
    else gridRef.current?.querySelector<HTMLButtonElement>(`[data-location="${from}"]`)?.focus();
  }, [selected]);

  const locations = activeLocations(props.ws);
  if (locations.length === 0) return <EmptyState icon={Globe} title="No world cycles right now." />;

  const open = locations.find((location) => location.id === selected);
  if (open) {
    return (
      <LocationDetails
        location={open}
        backRef={backRef}
        onBack={() => {
          moveFocus.current = open.id;
          onSelect(null);
        }}
        {...props}
      />
    );
  }
  return (
    <div ref={gridRef} className="p-4 lg:p-6">
      <TileGrid min="lg">
        {locations.map((location) => (
          <LocationCard
            key={location.id}
            location={location}
            onOpen={() => {
              moveFocus.current = location.id;
              onSelect(location.id);
            }}
            {...props}
          />
        ))}
      </TileGrid>
    </div>
  );
}
