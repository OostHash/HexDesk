import { X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import {
  EMPTY_SELECTION,
  FISSURE_TIERS,
  matchesEverything,
  missionTypesFor,
  sameWatches,
  WATCH_VARIANTS,
  watchesFor,
  type FissureWatch,
  type NewWatch,
  type WatchSelection,
} from "../../../domain/fissures";
import type { FissureVariant } from "../../../domain/worldstate.types";
import { Button, IconButton } from "../../../primitives/actions";
import { Card, Chip } from "../../../primitives/display";

type ChoicesProps<T extends string> = {
  label: string;
  options: ReadonlyArray<{ value: T; label: string }>;
  selected: readonly T[];
  onChange: (selected: T[]) => void;
};

/** Any number of choices, kept in the order of the options. */
function Choices<T extends string>({ label, options, selected, onChange }: ChoicesProps<T>) {
  return (
    <div role="group" aria-label={label} className="flex flex-col gap-1.5">
      <span aria-hidden className="text-xs font-medium text-muted">
        {label}
      </span>
      <div className="flex flex-wrap gap-1">
        {options.map(({ value, label: text }) => (
          <Chip
            key={value}
            active={selected.includes(value)}
            onActiveChange={(active) => {
              onChange(options.map((o) => o.value).filter((v) => (v === value ? active : selected.includes(v))));
            }}
          >
            {text}
          </Chip>
        ))}
      </div>
    </div>
  );
}

const asOptions = (values: readonly string[]) => values.map((value) => ({ value, label: value }));
const MODE_OPTIONS = WATCH_VARIANTS.filter((v): v is { value: FissureVariant; label: string } => v.value !== "any");

type Props = {
  watches: readonly FissureWatch[];
  onSave: (watches: NewWatch[]) => void;
  onClose: () => void;
};

/** Form for watches of several tiers, missions and modes at once. It closes after saving. */
export function WatchForm({ watches, onSave, onClose }: Props) {
  const [selection, setSelection] = useState<WatchSelection>(EMPTY_SELECTION);
  const firstRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    firstRef.current?.querySelector<HTMLButtonElement>("button[aria-pressed]")?.focus();
  }, []);

  const added = watchesFor(selection);
  const reason = added.some(matchesEverything)
    ? "Choose at least one tier, mission or mode."
    : added.every((watch) => sameWatches(watches, watch).length > 0)
      ? "You already have this watch."
      : null;

  return (
    <form
      aria-label="New watch"
      onSubmit={(event) => {
        event.preventDefault();
        if (reason === null) onSave(added);
      }}
    >
      <Card padding="md" className="bg-surface-sunken">
        <div className="flex items-start justify-between gap-3">
          <p className="text-xs text-muted">Choose as many as you like. Leave a row empty to match any.</p>
          <IconButton icon={X} size="sm" label="Close the form" onClick={onClose} />
        </div>
        <div ref={firstRef} className="flex flex-col gap-3">
          <Choices
            label="Tiers"
            options={asOptions(FISSURE_TIERS)}
            selected={selection.tiers}
            onChange={(tiers) => {
              setSelection({ ...selection, tiers });
            }}
          />
          <Choices
            label="Modes"
            options={MODE_OPTIONS}
            selected={selection.variants}
            onChange={(variants) => {
              // Keep only the missions the chosen modes offer.
              const offered = missionTypesFor(variants);
              setSelection({ ...selection, variants, missionTypes: selection.missionTypes.filter((m) => offered.includes(m)) });
            }}
          />
          <Choices
            label="Missions"
            options={asOptions(missionTypesFor(selection.variants))}
            selected={selection.missionTypes}
            onChange={(missionTypes) => {
              setSelection({ ...selection, missionTypes });
            }}
          />
        </div>
        <div className="flex flex-wrap items-center gap-2 border-t border-border pt-3">
          <Button type="submit" size="sm" variant="primary" disabled={reason !== null}>
            Save watch
          </Button>
          <Button size="sm" variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          {reason && <span className="text-xs text-muted">{reason}</span>}
        </div>
      </Card>
    </form>
  );
}
