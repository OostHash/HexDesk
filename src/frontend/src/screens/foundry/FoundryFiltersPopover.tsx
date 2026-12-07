import type { FoundryFilters } from "../../domain/foundry";
import { BooleanConceptPair, FilterGroup, FiltersPopover } from "../../patterns/FilterControls";
import { Button } from "../../primitives/actions";
import { Chip } from "../../primitives/display";

const toggle = (values: readonly string[], value: string) =>
  values.includes(value) ? values.filter((entry) => entry !== value) : [...values, value];

export function FoundryFiltersPopover({
  filters,
  syndicates,
  onChange,
}: {
  filters: FoundryFilters;
  syndicates: readonly string[];
  onChange: (patch: Partial<FoundryFilters>) => void;
}) {
  const active =
    Number(filters.filterPrime) +
    Number(filters.filterNonPrime) +
    Number(filters.filterVaulted) +
    Number(filters.filterUnvaulted) +
    Number(filters.filterMastered) +
    Number(filters.filterUnmastered) +
    Number(filters.filterOwned) +
    Number(filters.filterUnowned) +
    Number(filters.filterComplete) +
    Number(filters.filterIncomplete) +
    Number(filters.filterBuilding) +
    Number(filters.filterNotBuilding) +
    Number(filters.filterTradeable) +
    Number(filters.filterUntradeable) +
    Number(filters.filterLvlCap) +
    Number(filters.ignoreFormaKuva) +
    filters.filterSyndicates.length;
  const pair = (
    concept: "owned" | "complete" | "vaulted" | "prime" | "mastered" | "tradeable" | "building",
    positive: keyof FoundryFilters,
    negative: keyof FoundryFilters,
  ) => (
    <BooleanConceptPair
      concept={concept}
      positive={filters[positive] as boolean}
      negative={filters[negative] as boolean}
      onChange={(polarity, value) => {
        onChange({ [polarity === "positive" ? positive : negative]: value });
      }}
    />
  );
  return (
    <FiltersPopover active={active} className="w-96">
      <FilterGroup label="Ownership">
        {pair("owned", "filterOwned", "filterUnowned")}
        {pair("complete", "filterComplete", "filterIncomplete")}
      </FilterGroup>
      <FilterGroup label="Progress">
        {pair("mastered", "filterMastered", "filterUnmastered")}
        {pair("building", "filterBuilding", "filterNotBuilding")}
        <Chip
          active={filters.filterLvlCap}
          onActiveChange={(filterLvlCap) => {
            onChange({ filterLvlCap });
          }}
        >
          Level cap above 30
        </Chip>
        <Chip
          active={filters.ignoreFormaKuva}
          onActiveChange={(ignoreFormaKuva) => {
            onChange({ ignoreFormaKuva });
          }}
        >
          Count Forma/Kuva as owned
        </Chip>
      </FilterGroup>
      <FilterGroup label="Type">
        {pair("prime", "filterPrime", "filterNonPrime")}
        {pair("vaulted", "filterVaulted", "filterUnvaulted")}
        {pair("tradeable", "filterTradeable", "filterUntradeable")}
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
              filterPrime: false,
              filterNonPrime: false,
              filterVaulted: false,
              filterUnvaulted: false,
              filterMastered: false,
              filterUnmastered: false,
              filterOwned: false,
              filterUnowned: false,
              filterComplete: false,
              filterIncomplete: false,
              filterBuilding: false,
              filterNotBuilding: false,
              filterTradeable: false,
              filterUntradeable: false,
              filterLvlCap: false,
              ignoreFormaKuva: false,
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
