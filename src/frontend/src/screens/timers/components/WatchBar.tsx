import { Plus } from "lucide-react";
import { useId, useState, type ReactNode } from "react";
import {
  describeWatch,
  matchesEverything,
  MISSION_TYPES_BY_VARIANT,
  sameWatch,
  WATCH_TIERS,
  WATCH_VARIANTS,
  type FissureWatch,
} from "../../../domain/fissures";
import { Button } from "../../../primitives/actions";
import { Card, Chip } from "../../../primitives/display";
import { Select } from "../../../primitives/forms";

type NewWatch = Omit<FissureWatch, "id">;

type Props = {
  watches: readonly FissureWatch[];
  onAdd: (watch: NewWatch) => void;
  onRemove: (id: string) => void;
};

const EMPTY: NewWatch = { tier: "Any", missionType: "Any", variant: "any" };

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="flex min-w-36 flex-1 flex-col gap-1 text-xs text-muted">
      {label}
      {children}
    </label>
  );
}

/** Form for a combination that has no fissure on the board now. */
function WatchForm({ watches, onAdd }: Omit<Props, "onRemove">) {
  const [watch, setWatch] = useState(EMPTY);
  const reason = matchesEverything(watch) ? "Choose a tier, mission or mode." : sameWatch(watches, watch) ? "You already have this watch." : null;

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (reason) return;
        onAdd(watch);
        setWatch(EMPTY);
      }}
    >
      <Card padding="sm" className="max-w-3xl bg-surface-sunken">
        <div className="flex flex-wrap gap-3">
          <Field label="Tier">
            <Select
              size="sm"
              value={watch.tier}
              onChange={(event) => {
                setWatch({ ...watch, tier: event.target.value });
              }}
            >
              {WATCH_TIERS.map((tier) => (
                <option key={tier}>{tier}</option>
              ))}
            </Select>
          </Field>
          <Field label="Mission">
            <Select
              size="sm"
              value={watch.missionType}
              onChange={(event) => {
                setWatch({ ...watch, missionType: event.target.value });
              }}
            >
              {MISSION_TYPES_BY_VARIANT[watch.variant].map((missionType) => (
                <option key={missionType}>{missionType}</option>
              ))}
            </Select>
          </Field>
          <Field label="Mode">
            <Select
              size="sm"
              value={watch.variant}
              onChange={(event) => {
                const variant = event.target.value as FissureWatch["variant"];
                // Keep the mission only if the new mode offers it.
                const missionType = MISSION_TYPES_BY_VARIANT[variant].includes(watch.missionType) ? watch.missionType : "Any";
                setWatch({ ...watch, variant, missionType });
              }}
            >
              {WATCH_VARIANTS.map(({ value, label }) => (
                <option key={value} value={value}>
                  {label}
                </option>
              ))}
            </Select>
          </Field>
        </div>
        <div className="flex items-center gap-3">
          <Button type="submit" size="sm" variant="primary" disabled={reason !== null}>
            Save watch
          </Button>
          {reason && <span className="text-xs text-muted">{reason}</span>}
        </div>
      </Card>
    </form>
  );
}

/** The saved watches as removable chips, and a small form to add one. */
export function WatchBar({ watches, onAdd, onRemove }: Props) {
  const [formOpen, setFormOpen] = useState(false);
  const formId = useId();
  return (
    <section aria-label="Watches" className="mb-4 flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        {watches.length === 0 ? (
          <p className="text-xs text-muted">No watches yet. Select a fissure to be notified of the next one like it.</p>
        ) : (
          <ul aria-label="Saved watches" className="flex flex-wrap gap-1.5">
            {watches.map((watch) => (
              <li key={watch.id}>
                <Chip
                  removeLabel={`Remove watch ${describeWatch(watch)}`}
                  onRemove={() => {
                    onRemove(watch.id);
                  }}
                >
                  {describeWatch(watch)}
                </Chip>
              </li>
            ))}
          </ul>
        )}
        <Button
          size="sm"
          variant="ghost"
          leadingIcon={Plus}
          aria-expanded={formOpen}
          aria-controls={formId}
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
      <div id={formId} hidden={!formOpen}>
        {formOpen && <WatchForm watches={watches} onAdd={onAdd} />}
      </div>
    </section>
  );
}
