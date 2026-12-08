import type { InventoryFilters } from "../../domain/inventory";
import type { ReactNode } from "react";
import { BooleanConceptPair, ConceptChip } from "../../patterns/FilterControls";
import type { PageSizeScreen } from "../../patterns/PageSize";
import { ToolbarFilters, type ToolbarFilterGroup } from "../../patterns/ToolbarFilters";
import { Chip } from "../../primitives/display";

const toggle = (values: readonly string[], value: string) =>
  values.includes(value) ? values.filter((entry) => entry !== value) : [...values, value];

export function ItemFiltersPopover({
  screen,
  filters,
  syndicates,
  onChange,
  afterFilters,
}: {
  screen: PageSizeScreen;
  filters: InventoryFilters;
  syndicates: readonly string[];
  onChange: (patch: Partial<InventoryFilters>) => void;
  afterFilters?: ReactNode;
}) {
  const active =
    Number(filters.filterOwned) +
    Number(filters.filterUnowned) +
    Number(filters.filterComplete) +
    Number(filters.filterIncomplete) +
    Number(filters.filterRecent) +
    Number(filters.filterPrime) +
    Number(filters.filterNonPrime) +
    Number(filters.filterVaulted) +
    Number(filters.filterUnvaulted) +
    Number(filters.filterTradeable) +
    Number(filters.filterUntradeable) +
    Number(filters.filterMastered) +
    Number(filters.filterUnmastered) +
    Number(filters.filterBuilding) +
    Number(filters.filterNotBuilding) +
    filters.filterSyndicates.length;
  const groups: ToolbarFilterGroup[] = [
    {
      label: "Ownership",
      filters: [
        {
          id: "owned",
          label: "Owned",
          content: (
            <BooleanConceptPair
              concept="owned"
              positive={filters.filterOwned}
              negative={filters.filterUnowned}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { filterOwned: value } : { filterUnowned: value });
              }}
            />
          ),
        },
        {
          id: "complete",
          label: "Complete",
          content: (
            <BooleanConceptPair
              concept="complete"
              positive={filters.filterComplete}
              negative={filters.filterIncomplete}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { filterComplete: value } : { filterIncomplete: value });
              }}
            />
          ),
        },
      ],
    },
    {
      label: "Collection",
      filters: [
        {
          id: "mastered",
          label: "Mastered",
          content: (
            <BooleanConceptPair
              concept="mastered"
              positive={filters.filterMastered}
              negative={filters.filterUnmastered}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { filterMastered: value } : { filterUnmastered: value });
              }}
            />
          ),
        },
        {
          id: "building",
          label: "Building",
          content: (
            <BooleanConceptPair
              concept="building"
              positive={filters.filterBuilding}
              negative={filters.filterNotBuilding}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { filterBuilding: value } : { filterNotBuilding: value });
              }}
            />
          ),
        },
        {
          id: "recent",
          label: "Recent",
          content: (
            <ConceptChip
              concept="recent"
              active={filters.filterRecent}
              onActiveChange={(filterRecent) => {
                onChange({ filterRecent });
              }}
            />
          ),
        },
      ],
    },
    {
      label: "Type",
      filters: [
        {
          id: "prime",
          label: "Prime",
          content: (
            <BooleanConceptPair
              concept="prime"
              positive={filters.filterPrime}
              negative={filters.filterNonPrime}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { filterPrime: value } : { filterNonPrime: value });
              }}
            />
          ),
        },
        {
          id: "vaulted",
          label: "Vaulted",
          content: (
            <BooleanConceptPair
              concept="vaulted"
              positive={filters.filterVaulted}
              negative={filters.filterUnvaulted}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { filterVaulted: value } : { filterUnvaulted: value });
              }}
            />
          ),
        },
        {
          id: "tradeable",
          label: "Tradeable",
          content: (
            <BooleanConceptPair
              concept="tradeable"
              positive={filters.filterTradeable}
              negative={filters.filterUntradeable}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { filterTradeable: value } : { filterUntradeable: value });
              }}
            />
          ),
        },
      ],
    },
    ...(syndicates.length > 0
      ? [
          {
            label: "Syndicate",
            filters: syndicates.map((syndicate) => ({
              id: `syndicate:${syndicate}`,
              label: syndicate,
              content: (
                <Chip
                  active={filters.filterSyndicates.includes(syndicate)}
                  onActiveChange={() => {
                    onChange({ filterSyndicates: toggle(filters.filterSyndicates, syndicate) });
                  }}
                >
                  {syndicate}
                </Chip>
              ),
            })),
          },
        ]
      : []),
  ];
  return <ToolbarFilters screen={screen} active={active} groups={groups} afterFilters={afterFilters} className="w-96" />;
}
