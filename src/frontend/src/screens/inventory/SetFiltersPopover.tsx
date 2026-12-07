import { ChevronDown, SlidersHorizontal } from "lucide-react";
import type { ReactNode } from "react";
import { activeSetFilterCount, DEFAULT_SET_FILTERS, toggleIn, type SetFilters } from "../../domain/market";
import { Button } from "../../primitives/actions";
import { cn } from "../../primitives/cn";
import { Chip } from "../../primitives/display";
import { Popover } from "../../primitives/overlay";
import { ConceptChip } from "../../patterns/FilterControls";

function Group({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs font-semibold text-muted">{label}</span>
      <div role="group" aria-label={label} className="flex flex-wrap gap-1">
        {children}
      </div>
    </div>
  );
}

/** Progress, ducat, built-item and vault filters of Prime Sets. */
export function SetFiltersPopover({ filters, onChange }: { filters: SetFilters; onChange: (patch: Partial<SetFilters>) => void }) {
  const active = activeSetFilterCount(filters);
  return (
    <Popover
      label="Filters"
      placement="bottom"
      className="w-72"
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
      <div className="flex flex-col gap-3">
        <Group label="Parts">
          <Chip
            active={filters.missingOne}
            onActiveChange={(missingOne) => {
              onChange({ missingOne });
            }}
          >
            Missing one part
          </Chip>
          <Chip
            active={filters.ducatSpares}
            onActiveChange={(ducatSpares) => {
              onChange({ ducatSpares });
            }}
          >
            Trade for ducats
          </Chip>
        </Group>
        <Group label="Built item">
          <ConceptChip
            concept="owned"
            active={filters.built.includes("owned")}
            onActiveChange={() => {
              onChange({ built: toggleIn(filters.built, "owned") });
            }}
          />
          <ConceptChip
            concept="owned"
            polarity="negative"
            active={filters.built.includes("notowned")}
            onActiveChange={() => {
              onChange({ built: toggleIn(filters.built, "notowned") });
            }}
          />
        </Group>
        <Group label="Completion">
          <ConceptChip
            concept="complete"
            active={filters.complete}
            onActiveChange={(complete) => {
              onChange({ complete });
            }}
          />
          <ConceptChip
            concept="complete"
            polarity="negative"
            active={filters.incomplete}
            onActiveChange={(incomplete) => {
              onChange({ incomplete });
            }}
          />
        </Group>
        <Group label="Vault">
          <ConceptChip
            concept="vaulted"
            active={filters.vault.includes("vaulted")}
            onActiveChange={() => {
              onChange({ vault: toggleIn(filters.vault, "vaulted") });
            }}
          />
          <ConceptChip
            concept="vaulted"
            polarity="negative"
            active={filters.vault.includes("unvaulted")}
            onActiveChange={() => {
              onChange({ vault: toggleIn(filters.vault, "unvaulted") });
            }}
          />
        </Group>
        <Group label="Foundry">
          <ConceptChip
            concept="building"
            active={filters.building.includes("building")}
            onActiveChange={() => {
              onChange({ building: toggleIn(filters.building, "building") });
            }}
          />
          <ConceptChip
            concept="building"
            polarity="negative"
            active={filters.building.includes("notbuilding")}
            onActiveChange={() => {
              onChange({ building: toggleIn(filters.building, "notbuilding") });
            }}
          />
        </Group>
        {active > 0 && (
          <Button
            size="sm"
            variant="ghost"
            className="self-start"
            onClick={() => {
              onChange({
                missingOne: DEFAULT_SET_FILTERS.missingOne,
                ducatSpares: DEFAULT_SET_FILTERS.ducatSpares,
                complete: DEFAULT_SET_FILTERS.complete,
                incomplete: DEFAULT_SET_FILTERS.incomplete,
                built: DEFAULT_SET_FILTERS.built,
                vault: DEFAULT_SET_FILTERS.vault,
                building: DEFAULT_SET_FILTERS.building,
              });
            }}
          >
            Clear filters
          </Button>
        )}
      </div>
    </Popover>
  );
}
