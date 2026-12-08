import { activeModFilterCount, type ModFilters, type ModTrait } from "../../domain/market";
import { BooleanConceptPair, ConceptChip } from "../../patterns/FilterControls";
import type { PageSizeScreen } from "../../patterns/PageSize";
import { ToolbarFilters, type ToolbarFilterGroup } from "../../patterns/ToolbarFilters";
import { Chip } from "../../primitives/display";
import { OwnedRankFilter } from "./OwnedRankFilter";

const RARITIES = ["Common", "Uncommon", "Rare", "Legendary"] as const;
/** WFCD's polarity names, in the order the game's mod screen lists them. */
const POLARITIES = ["madurai", "vazarin", "naramon", "zenurik", "unairu", "penjaga", "umbra", "aura", "universal"] as const;
const TRAITS: ReadonlyArray<{ id: ModTrait; label: string }> = [
  { id: "augment", label: "Augment" },
  { id: "exilus", label: "Exilus" },
];

const capitalize = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const toggle = <T,>(list: readonly T[], value: T): T[] => (list.includes(value) ? list.filter((v) => v !== value) : [...list, value]);

/** The filters menu and separate owned-rank control of Mods & Arcanes. */
export function ModFiltersPopover({
  screen,
  filters,
  ranks,
  onChange,
}: {
  screen: PageSizeScreen;
  filters: ModFilters;
  /** Ranks above 0 that any owned mod has. */
  ranks: readonly number[];
  onChange: (patch: Partial<ModFilters>) => void;
}) {
  const active = activeModFilterCount(filters);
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
              positive={filters.owned}
              negative={filters.notOwned}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { owned: value } : { notOwned: value });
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
              positive={filters.complete}
              negative={filters.incomplete}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { complete: value } : { incomplete: value });
              }}
            />
          ),
        },
      ],
    },
    {
      label: "Availability",
      filters: [
        {
          id: "tradeable",
          label: "Tradeable",
          content: (
            <BooleanConceptPair
              concept="tradeable"
              positive={filters.tradeable}
              negative={filters.notTradeable}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { tradeable: value } : { notTradeable: value });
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
              active={filters.recent}
              onActiveChange={(recent) => {
                onChange({ recent });
              }}
            />
          ),
        },
      ],
    },
    {
      label: "Rarity",
      filters: RARITIES.map((rarity) => ({
        id: `rarity:${rarity}`,
        label: rarity,
        content: (
          <Chip
            active={filters.rarity.includes(rarity)}
            onActiveChange={() => {
              onChange({ rarity: toggle(filters.rarity, rarity) });
            }}
          >
            {rarity}
          </Chip>
        ),
      })),
    },
    {
      label: "Polarity",
      filters: POLARITIES.map((polarity) => ({
        id: `polarity:${polarity}`,
        label: capitalize(polarity),
        content: (
          <Chip
            active={filters.polarity.includes(polarity)}
            onActiveChange={() => {
              onChange({ polarity: toggle(filters.polarity, polarity) });
            }}
          >
            {capitalize(polarity)}
          </Chip>
        ),
      })),
    },
    {
      label: "Type",
      filters: TRAITS.map((trait) => ({
        id: `trait:${trait.id}`,
        label: trait.label,
        content: (
          <Chip
            active={filters.traits.includes(trait.id)}
            onActiveChange={() => {
              onChange({ traits: toggle(filters.traits, trait.id) });
            }}
          >
            {trait.label}
          </Chip>
        ),
      })),
    },
  ];
  return (
    <ToolbarFilters
      screen={screen}
      active={active}
      groups={groups}
      afterFilters={
        <OwnedRankFilter
          ranks={ranks}
          selected={filters.ranks}
          onChange={(next) => {
            onChange({ ranks: next });
          }}
        />
      }
      className="w-80"
    />
  );
}
