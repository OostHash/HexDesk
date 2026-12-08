import { ChevronDown, SlidersHorizontal } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import { FILTER_CONCEPTS, conceptLabel, type FilterConceptId, type FilterPolarity } from "../lib/filterVocabulary";
import { Button } from "../primitives/actions";
import { cn } from "../primitives/cn";
import { Badge, Chip, Icon } from "../primitives/display";
import { SearchInput } from "../primitives/forms";
import { Popover } from "../primitives/overlay";
import type { PresetBarModel } from "./PresetBar";

/** Search and its filter reset stay together when the toolbar wraps. */
export function FilterSearch({ clear, className, ...search }: ComponentProps<typeof SearchInput> & { clear: PresetBarModel["clear"] }) {
  return (
    <div className="flex min-w-0 max-w-full items-center gap-2">
      <SearchInput {...search} className={cn("min-w-0", className)} />
      <Button size="sm" variant="ghost" disabled={clear.disabled} onClick={clear.run}>
        {clear.label}
      </Button>
    </div>
  );
}

export function FilterGroup({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs font-semibold text-muted">{label}</span>
      <div role="group" aria-label={label} className="flex flex-wrap gap-1">
        {children}
      </div>
    </div>
  );
}

export function FiltersPopover({ active, children, className }: { active: number; children: ReactNode; className?: string | undefined }) {
  return (
    <Popover
      label="Filters"
      placement="bottom"
      className={cn("w-72", className)}
      trigger={(props) => (
        <button
          type="button"
          className={cn(
            "inline-flex h-control-sm items-center gap-1 rounded-md border px-2.5 text-xs hover:bg-hover hover:text-text",
            active === 0 ? "border-border text-muted" : "border-accent text-text",
          )}
          {...props}
        >
          <SlidersHorizontal aria-hidden="true" className="size-3" />
          Filters{active > 0 ? ` (${String(active)})` : ""}
          <ChevronDown aria-hidden="true" className="size-3" />
        </button>
      )}
    >
      <div className="flex flex-col gap-3">{children}</div>
    </Popover>
  );
}

export function ConceptChip({
  concept,
  polarity = "positive",
  active,
  onActiveChange,
}: {
  concept: FilterConceptId;
  polarity?: FilterPolarity;
  active: boolean;
  onActiveChange: (active: boolean) => void;
}) {
  const definition = FILTER_CONCEPTS[concept];
  return (
    <Chip active={active} onActiveChange={onActiveChange}>
      <Icon icon={definition.icon} size="xs" />
      {conceptLabel(concept, polarity)}
    </Chip>
  );
}

export function BooleanConceptPair({
  concept,
  positive,
  negative,
  onChange,
}: {
  concept: FilterConceptId;
  positive: boolean;
  negative?: boolean;
  onChange: (polarity: FilterPolarity, active: boolean) => void;
}) {
  return (
    <>
      <ConceptChip
        concept={concept}
        active={positive}
        onActiveChange={(active) => {
          onChange("positive", active);
        }}
      />
      {FILTER_CONCEPTS[concept].control === "pair" && negative !== undefined && (
        <ConceptChip
          concept={concept}
          polarity="negative"
          active={negative}
          onActiveChange={(active) => {
            onChange("negative", active);
          }}
        />
      )}
    </>
  );
}

export function ConceptBadge({ concept, polarity = "positive" }: { concept: FilterConceptId; polarity?: FilterPolarity }) {
  const definition = FILTER_CONCEPTS[concept];
  return (
    <Badge tone={definition.tone} icon={definition.icon}>
      {conceptLabel(concept, polarity)}
    </Badge>
  );
}
