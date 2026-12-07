import { DEFAULT_RELIC_FILTERS, ERAS, type RelicFilters } from "../../domain/relics";
import { ConceptChip, FilterGroup, FiltersPopover } from "../../patterns/FilterControls";
import { Button } from "../../primitives/actions";
import { Chip } from "../../primitives/display";

const toggle = <T,>(values: readonly T[], value: T): T[] => (values.includes(value) ? values.filter((entry) => entry !== value) : [...values, value]);

export function RelicFiltersPopover({ filters, onChange }: { filters: RelicFilters; onChange: (patch: Partial<RelicFilters>) => void }) {
  const active = filters.eras.length + filters.ownership.length + filters.vault.length + filters.completion.length + Number(filters.ignoreFormaKuva);
  return (
    <FiltersPopover active={active}>
      <FilterGroup label="Era">
        {ERAS.map((era) => (
          <Chip
            key={era}
            active={filters.eras.includes(era.toLowerCase())}
            onActiveChange={() => {
              onChange({ eras: toggle(filters.eras, era.toLowerCase()) });
            }}
          >
            {era}
          </Chip>
        ))}
      </FilterGroup>
      <FilterGroup label="Ownership">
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
      </FilterGroup>
      <FilterGroup label="Vault">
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
      </FilterGroup>
      <FilterGroup label="Completion">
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
      </FilterGroup>
      <FilterGroup label="Completion rule">
        <Chip
          active={filters.ignoreFormaKuva}
          onActiveChange={(ignoreFormaKuva) => {
            onChange({ ignoreFormaKuva });
          }}
        >
          Count Forma/Kuva as complete
        </Chip>
      </FilterGroup>
      {active > 0 && (
        <Button
          size="sm"
          variant="ghost"
          className="self-start"
          onClick={() => {
            onChange({
              eras: DEFAULT_RELIC_FILTERS.eras,
              ownership: DEFAULT_RELIC_FILTERS.ownership,
              vault: DEFAULT_RELIC_FILTERS.vault,
              completion: DEFAULT_RELIC_FILTERS.completion,
              ignoreFormaKuva: DEFAULT_RELIC_FILTERS.ignoreFormaKuva,
            });
          }}
        >
          Clear filters
        </Button>
      )}
    </FiltersPopover>
  );
}
