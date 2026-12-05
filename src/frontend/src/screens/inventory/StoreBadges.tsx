import { Store } from "lucide-react";
import type { ItemStatus } from "../../domain/completionist";
import { Badge } from "../../primitives/display";
import { StatusBadge } from "./StatusBadge";

/** Standing rank needed to buy, like the changelog's rank badge (R3). */
export function RankBadge({ rankNo, rank }: { rankNo: number; rank: string }) {
  return (
    <Badge tone="accent" title={`Requires rank ${String(rankNo)}: ${rank}`}>
      R{rankNo}
      <span className="sr-only"> ({rank})</span>
    </Badge>
  );
}

type Props = {
  status: ItemStatus;
  merchant: string | null;
  rank: string;
  rankNo: number | null;
};

/**
 * What a store adds to an item card: the rank it needs, the merchant, and the
 * status when the count does not say it (a blueprint you have not built, a
 * warframe the Helminth took).
 */
export function StoreBadges({ status, merchant, rank, rankNo }: Props) {
  return (
    <>
      {(status === "blueprint" || status === "subsumed") && <StatusBadge status={status} />}
      {rankNo !== null && <RankBadge rankNo={rankNo} rank={rank} />}
      {merchant && (
        <Badge variant="outline" icon={Store}>
          {merchant}
        </Badge>
      )}
    </>
  );
}
