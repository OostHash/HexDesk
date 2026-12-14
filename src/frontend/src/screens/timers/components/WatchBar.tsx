import { Plus } from "lucide-react";
import { useRef, useState } from "react";
import { groupWatches, matchesEverything, type FissureWatch, type NewWatch } from "../../../domain/fissures";
import { Button } from "../../../primitives/actions";
import { Chip } from "../../../primitives/display";
import { WatchForm } from "./WatchForm";

type Props = {
  watches: readonly FissureWatch[];
  onAdd: (watches: NewWatch[]) => void;
  onRemove: (ids: string[]) => void;
};

/** The saved watches as removable chips, and a form to add more. */
export function WatchBar({ watches, onAdd, onRemove }: Props) {
  const [formOpen, setFormOpen] = useState(false);
  const addRef = useRef<HTMLButtonElement>(null);
  const close = () => {
    setFormOpen(false);
    addRef.current?.focus();
  };
  return (
    <section aria-label="Watches" className="mb-4 flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        {watches.length === 0 ? (
          <p className="text-xs text-muted">No watches yet. Select a fissure to be notified of the next one like it.</p>
        ) : (
          <ul aria-label="Saved watches" className="flex flex-wrap gap-1.5">
            {groupWatches(watches).map(({ ids, label, fullLabel }) => (
              <li key={ids.join()} title={fullLabel}>
                <Chip
                  removeLabel={`Remove watch ${fullLabel}`}
                  onRemove={() => {
                    onRemove(ids);
                  }}
                >
                  {label}
                </Chip>
              </li>
            ))}
          </ul>
        )}
        <Button
          ref={addRef}
          size="sm"
          variant={formOpen ? "secondary" : "ghost"}
          leadingIcon={Plus}
          aria-expanded={formOpen}
          onClick={() => {
            setFormOpen(!formOpen);
          }}
        >
          Add watch
        </Button>
      </div>
      {watches.some(matchesEverything) && (
        <p className="text-xs text-muted">
          The watch for every fissure notifies you of each new one. Remove it to be notified only of your other watches.
        </p>
      )}
      {formOpen && (
        <WatchForm
          watches={watches}
          onSave={(added) => {
            onAdd(added);
            close();
          }}
          onClose={close}
        />
      )}
    </section>
  );
}
