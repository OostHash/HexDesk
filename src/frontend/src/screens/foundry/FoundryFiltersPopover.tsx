import type { FoundryFilters } from "../../domain/foundry";
import type { FilterConceptId } from "../../lib/filterVocabulary";
import { BooleanConceptPair } from "../../patterns/FilterControls";
import type { PageSizeScreen } from "../../patterns/PageSize";
import { ToolbarFilters, type ToolbarFilterGroup } from "../../patterns/ToolbarFilters";
import { Chip } from "../../primitives/display";

const toggle = (values: readonly string[], value: string) =>
  values.includes(value) ? values.filter((entry) => entry !== value) : [...values, value];

export function FoundryFiltersPopover({
  screen,
  filters,
  syndicates,
  onChange,
}: {
  screen: PageSizeScreen;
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
  const pair = (concept: FilterConceptId, positive: keyof FoundryFilters, negative: keyof FoundryFilters) => (
    <BooleanConceptPair
      concept={concept}
      positive={filters[positive] as boolean}
      negative={filters[negative] as boolean}
      onChange={(polarity, value) => {
        onChange({ [polarity === "positive" ? positive : negative]: value });
      }}
    />
  );
  const groups: ToolbarFilterGroup[] = [
    {
      label: "Ownership",
      filters: [
        { id: "owned", label: "Owned", content: pair("owned", "filterOwned", "filterUnowned") },
        { id: "complete", label: "Complete", content: pair("complete", "filterComplete", "filterIncomplete") },
      ],
    },
    {
      label: "Progress",
      filters: [
        { id: "mastered", label: "Mastered", content: pair("mastered", "filterMastered", "filterUnmastered") },
        { id: "building", label: "Building", content: pair("building", "filterBuilding", "filterNotBuilding") },
        {
          id: "level-cap",
          label: "Level cap above 30",
          content: (
            <Chip
              active={filters.filterLvlCap}
              onActiveChange={(filterLvlCap) => {
                onChange({ filterLvlCap });
              }}
            >
              Level cap above 30
            </Chip>
          ),
        },
        {
          id: "forma-kuva-owned",
          label: "Count Forma/Kuva as owned",
          content: (
            <Chip
              active={filters.ignoreFormaKuva}
              onActiveChange={(ignoreFormaKuva) => {
                onChange({ ignoreFormaKuva });
              }}
            >
              Count Forma/Kuva as owned
            </Chip>
          ),
        },
      ],
    },
    {
      label: "Type",
      filters: [
        { id: "prime", label: "Prime", content: pair("prime", "filterPrime", "filterNonPrime") },
        { id: "vaulted", label: "Vaulted", content: pair("vaulted", "filterVaulted", "filterUnvaulted") },
        { id: "tradeable", label: "Tradeable", content: pair("tradeable", "filterTradeable", "filterUntradeable") },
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
  return <ToolbarFilters screen={screen} active={active} groups={groups} className="w-96" />;
}
