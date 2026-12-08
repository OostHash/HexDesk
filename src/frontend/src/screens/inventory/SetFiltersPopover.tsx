import { activeSetFilterCount, toggleIn, type SetFilters } from "../../domain/market";
import { ConceptChip } from "../../patterns/FilterControls";
import type { PageSizeScreen } from "../../patterns/PageSize";
import { ToolbarFilters, type ToolbarFilterGroup } from "../../patterns/ToolbarFilters";
import { Chip } from "../../primitives/display";

/** Progress, ducat, built-item and vault filters of Prime Sets. */
export function SetFiltersPopover({
  screen,
  filters,
  onChange,
}: {
  screen: PageSizeScreen;
  filters: SetFilters;
  onChange: (patch: Partial<SetFilters>) => void;
}) {
  const active = activeSetFilterCount(filters);
  const groups: ToolbarFilterGroup[] = [
    {
      label: "Parts",
      filters: [
        {
          id: "missing-one",
          label: "Missing one part",
          content: (
            <Chip
              active={filters.missingOne}
              onActiveChange={(missingOne) => {
                onChange({ missingOne });
              }}
            >
              Missing one part
            </Chip>
          ),
        },
        {
          id: "ducat-spares",
          label: "Trade for ducats",
          content: (
            <Chip
              active={filters.ducatSpares}
              onActiveChange={(ducatSpares) => {
                onChange({ ducatSpares });
              }}
            >
              Trade for ducats
            </Chip>
          ),
        },
      ],
    },
    {
      label: "Built item",
      filters: [
        {
          id: "built",
          label: "Built item",
          content: (
            <>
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
            </>
          ),
        },
      ],
    },
    {
      label: "Completion",
      filters: [
        {
          id: "complete",
          label: "Complete",
          content: (
            <>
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
            </>
          ),
        },
      ],
    },
    {
      label: "Vault",
      filters: [
        {
          id: "vaulted",
          label: "Vaulted",
          content: (
            <>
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
            </>
          ),
        },
      ],
    },
    {
      label: "Foundry",
      filters: [
        {
          id: "building",
          label: "Building",
          content: (
            <>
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
            </>
          ),
        },
      ],
    },
  ];
  return <ToolbarFilters screen={screen} active={active} groups={groups} className="w-72" />;
}
