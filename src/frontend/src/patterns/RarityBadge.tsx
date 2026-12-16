import { Badge, domainTone } from "../primitives/display";

type RelicRarity = "Common" | "Uncommon" | "Rare";

/** The colour of a relic reward's rarity. */
export const RARITY_TONE: Readonly<Record<RelicRarity, Parameters<typeof domainTone>[0]>> = {
  Common: "rarity-bronze",
  Uncommon: "rarity-silver",
  Rare: "rarity-gold",
};

/** The rarity of a relic reward. */
export function RarityBadge({ rarity }: { rarity: RelicRarity }) {
  return (
    <Badge tone="domain" style={domainTone(RARITY_TONE[rarity])} variant="outline">
      {rarity}
    </Badge>
  );
}
