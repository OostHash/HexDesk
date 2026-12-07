import type { InventoryFilters } from "../../domain/inventory";
import { BooleanConceptPair, ConceptChip, FilterGroup, FiltersPopover } from "../../patterns/FilterControls";
import { Button } from "../../primitives/actions";
import { Chip } from "../../primitives/display";

const toggle = (values: readonly string[], value: string) =>
  values.includes(value) ? values.filter((entry) => entry !== value) : [...values, value];

export function ItemFiltersPopover({
  filters,
  syndicates,
  onChange,
}: {
  filters: InventoryFilters;
  syndicates: readonly string[];
  onChange: (patch: Partial<InventoryFilters>) => void;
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
  return (
    <FiltersPopover active={active} className="w-96">
      <FilterGroup label="Ownership">
        <BooleanConceptPair
          concept="owned"
          positive={filters.filterOwned}
          negative={filters.filterUnowned}
          onChange={(polarity, value) => {
            onChange(polarity === "positive" ? { filterOwned: value } : { filterUnowned: value });
          }}
        />
        <BooleanConceptPair
          concept="complete"
          positive={filters.filterComplete}
          negative={filters.filterIncomplete}
          onChange={(polarity, value) => {
            onChange(polarity === "positive" ? { filterComplete: value } : { filterIncomplete: value });
          }}
        />
      </FilterGroup>
      <FilterGroup label="Collection">
        <BooleanConceptPair
          concept="mastered"
          positive={filters.filterMastered}
          negative={filters.filterUnmastered}
          onChange={(polarity, value) => {
            onChange(polarity === "positive" ? { filterMastered: value } : { filterUnmastered: value });
          }}
        />
        <BooleanConceptPair
          concept="building"
          positive={filters.filterBuilding}
          negative={filters.filterNotBuilding}
          onChange={(polarity, value) => {
            onChange(polarity === "positive" ? { filterBuilding: value } : { filterNotBuilding: value });
          }}
        />
        <ConceptChip
          concept="recent"
          active={filters.filterRecent}
          onActiveChange={(filterRecent) => {
            onChange({ filterRecent });
          }}
        />
      </FilterGroup>
      <FilterGroup label="Type">
        <BooleanConceptPair
          concept="prime"
          positive={filters.filterPrime}
          negative={filters.filterNonPrime}
          onChange={(polarity, value) => {
            onChange(polarity === "positive" ? { filterPrime: value } : { filterNonPrime: value });
          }}
        />
        <BooleanConceptPair
          concept="vaulted"
          positive={filters.filterVaulted}
          negative={filters.filterUnvaulted}
          onChange={(polarity, value) => {
            onChange(polarity === "positive" ? { filterVaulted: value } : { filterUnvaulted: value });
          }}
        />
        <BooleanConceptPair
          concept="tradeable"
          positive={filters.filterTradeable}
          negative={filters.filterUntradeable}
          onChange={(polarity, value) => {
            onChange(polarity === "positive" ? { filterTradeable: value } : { filterUntradeable: value });
          }}
        />
      </FilterGroup>
      {syndicates.length > 0 && (
        <FilterGroup label="Syndicate">
          {syndicates.map((syndicate) => (
            <Chip
              key={syndicate}
              active={filters.filterSyndicates.includes(syndicate)}
              onActiveChange={() => {
                onChange({ filterSyndicates: toggle(filters.filterSyndicates, syndicate) });
              }}
            >
              {syndicate}
            </Chip>
          ))}
        </FilterGroup>
      )}
      {active > 0 && (
        <Button
          size="sm"
          variant="ghost"
          className="self-start"
          onClick={() => {
            onChange({
              filterOwned: false,
              filterUnowned: false,
              filterComplete: false,
              filterIncomplete: false,
              filterRecent: false,
              filterPrime: false,
              filterNonPrime: false,
              filterVaulted: false,
              filterUnvaulted: false,
              filterTradeable: false,
              filterUntradeable: false,
              filterMastered: false,
              filterUnmastered: false,
              filterBuilding: false,
              filterNotBuilding: false,
              filterSyndicates: [],
            });
          }}
        >
          Clear filters
        </Button>
      )}
    </FiltersPopover>
  );
}
