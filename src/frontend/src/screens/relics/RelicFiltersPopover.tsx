import { ERAS, type RelicFilters } from "../../domain/relics";
import { ConceptChip } from "../../patterns/FilterControls";
import type { PageSizeScreen } from "../../patterns/PageSize";
import { ToolbarFilters, type ToolbarFilterGroup } from "../../patterns/ToolbarFilters";
import { Chip } from "../../primitives/display";

const toggle = <T,>(values: readonly T[], value: T): T[] => (values.includes(value) ? values.filter((entry) => entry !== value) : [...values, value]);

export function RelicFiltersPopover({
  screen,
  filters,
  onChange,
}: {
  screen: PageSizeScreen;
  filters: RelicFilters;
  onChange: (patch: Partial<RelicFilters>) => void;
}) {
  const active = filters.eras.length + filters.ownership.length + filters.vault.length + filters.completion.length + Number(filters.ignoreFormaKuva);
  const groups: ToolbarFilterGroup[] = [
    {
      label: "Era",
      filters: ERAS.map((era) => ({
        id: `era:${era.toLowerCase()}`,
        label: era,
        content: (
          <Chip
            active={filters.eras.includes(era.toLowerCase())}
            onActiveChange={() => {
              onChange({ eras: toggle(filters.eras, era.toLowerCase()) });
            }}
          >
            {era}
          </Chip>
        ),
      })),
    },
    {
      label: "Ownership",
      filters: [
        {
          id: "owned",
          label: "Owned",
          content: (
            <>
              <ConceptChip
                concept="owned"
                active={filters.ownership.includes("owned")}
                onActiveChange={() => {
                  onChange({ ownership: toggle(filters.ownership, "owned") });
                }}
              />
              <ConceptChip
                concept="owned"
                polarity="negative"
                active={filters.ownership.includes("notowned")}
                onActiveChange={() => {
                  onChange({ ownership: toggle(filters.ownership, "notowned") });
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
                  onChange({ vault: toggle(filters.vault, "vaulted") });
                }}
              />
              <ConceptChip
                concept="vaulted"
                polarity="negative"
                active={filters.vault.includes("unvaulted")}
                onActiveChange={() => {
                  onChange({ vault: toggle(filters.vault, "unvaulted") });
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
                active={filters.completion.includes("complete")}
                onActiveChange={() => {
                  onChange({ completion: toggle(filters.completion, "complete") });
                }}
              />
              <ConceptChip
                concept="complete"
                polarity="negative"
                active={filters.completion.includes("incomplete")}
                onActiveChange={() => {
                  onChange({ completion: toggle(filters.completion, "incomplete") });
                }}
              />
            </>
          ),
        },
      ],
    },
    {
      label: "Completion rule",
      filters: [
        {
          id: "forma-kuva-complete",
          label: "Count Forma/Kuva as complete",
          content: (
            <Chip
              active={filters.ignoreFormaKuva}
              onActiveChange={(ignoreFormaKuva) => {
                onChange({ ignoreFormaKuva });
              }}
            >
              Count Forma/Kuva as complete
            </Chip>
          ),
        },
      ],
    },
  ];
  return <ToolbarFilters screen={screen} active={active} groups={groups} />;
}
