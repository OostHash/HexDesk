import { useMemo } from "react";
import { useDropData, useDropRates, useRelicValues } from "../../api/relics";
import { REFINEMENT_LABEL, REFINEMENTS, type DropReward } from "../../domain/relics";
import { ConceptBadge } from "../../patterns/FilterControls";
import { FactList, InfoText } from "../../patterns/InfoBlocks";
import { ItemLink } from "../../patterns/ItemLink";
import { fmt } from "../../patterns/MarketBadges";
import { RarityBadge } from "../../patterns/RarityBadge";
import { Table, type TableColumn } from "../../primitives/data";
import { Badge, Skeleton } from "../../primitives/display";

type Row = DropReward & { plat: number };

/** What a relic gives: each reward with its rarity, chance per refinement, price and whether you have it. `uniqueName` is the relic in any refinement. */
export function RelicRewards({ uniqueName }: { uniqueName: string }) {
  const relics = useDropData();
  const rates = useDropRates();
  const values = useRelicValues();
  const relic = relics.data?.find((r) => r.uniqueName === uniqueName || r.refinements.includes(uniqueName));
  const rows = useMemo((): Row[] => {
    const worth = relic && values.get(relic.uniqueName)?.plat.rewards;
    return (relic?.rewards ?? []).map((reward, i) => ({ ...reward, plat: worth?.[i] ?? 0 }));
  }, [relic, values]);
  const columns = useMemo(
    (): Array<TableColumn<Row>> => [
      { id: "reward", header: "Reward", cell: (r) => <ItemLink uniqueName={r.uniqueName}>{r.itemName}</ItemLink> },
      { id: "rarity", header: "Rarity", width: "sm", cell: (r) => <RarityBadge rarity={r.rarity} /> },
      ...REFINEMENTS.map((refinement): TableColumn<Row> => ({
        id: refinement,
        header: REFINEMENT_LABEL[refinement],
        width: "sm",
        align: "end",
        cell: (r) => (rates ? `${(rates[refinement][r.rarity] * 100).toFixed(1)}%` : "—"),
      })),
      { id: "price", header: "Price", width: "xs", align: "end", cell: (r) => (r.plat > 0 ? `${fmt(r.plat)}p` : "—") },
      {
        id: "have",
        header: "Have",
        width: "sm",
        cell: (r) => (r.parentComplete ? <ConceptBadge concept="complete" /> : r.owned ? <ConceptBadge concept="owned" /> : <Badge>Missing</Badge>),
      },
    ],
    [rates],
  );
  if (relics.isPending) return <Skeleton lines={5} />;
  if (!relic) return <InfoText>The rewards of this relic are not known.</InfoText>;
  const owned = REFINEMENTS.filter((r) => relic.owned[r] > 0).map((r) => `${fmt(relic.owned[r])} ${REFINEMENT_LABEL[r]}`);
  return (
    <div className="flex flex-col gap-3">
      <FactList
        rows={[
          ["You own", owned.length > 0 ? owned.join(" · ") : "None"],
          ["Vaulted", relic.vaulted === null ? null : relic.vaulted ? "Yes" : "No"],
        ]}
      />
      <Table label={`Rewards of ${relic.fullName}`} columns={columns} data={rows} getRowId={(r) => r.uniqueName} />
    </div>
  );
}
