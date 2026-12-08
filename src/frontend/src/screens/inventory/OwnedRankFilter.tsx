import { toggleRank, type ModRankFilter } from "../../domain/inventory";
import { RankFilter } from "../../patterns/RankFilter";

/** Owned copies are a multi-select and distinguish unranked items from ranked copies. */
export function OwnedRankFilter({
  ranks,
  selected,
  onChange,
}: {
  ranks: readonly number[];
  selected: readonly ModRankFilter[];
  onChange: (value: readonly ModRankFilter[]) => void;
}) {
  if (ranks.length === 0 && selected.length === 0) return null;
  return (
    <RankFilter<ModRankFilter>
      label="Mod rank"
      options={[
        { value: "unranked", label: "Unranked", shortLabel: "Unranked" },
        ...ranks.map((rank) => ({ value: rank, label: `Rank ${String(rank)}` })),
      ]}
      selected={selected}
      onSelect={(rank) => {
        onChange(toggleRank(selected, rank));
      }}
      onClear={() => {
        onChange([]);
      }}
    />
  );
}
