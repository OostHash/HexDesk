import { useMemo } from "react";
import {
  craftingOf,
  dropsOf,
  formatChance,
  formatDrain,
  formatDuration,
  formatNumber,
  formatPercent,
  isRanked,
  maxRankOf,
  polarityName,
  type CompanionDetails,
  type ComponentView,
  type Crafting,
  type Drop,
  type FrameDetails,
  type ModDetails,
  type UseView,
  type WeaponDetails,
} from "../../domain/items";
import { REFINEMENT_LABEL, REFINEMENTS, type RelicSource } from "../../domain/relics";
import { Button } from "../../primitives/actions";
import { Table, type TableColumn } from "../../primitives/data";
import { FactList, InfoText } from "../../patterns/InfoBlocks";
import { Badge } from "../../primitives/display";
import { openItemInfo, type InfoSection } from "../../state/itemInfo";

const fmt = (n: number) => n.toLocaleString("en-US");

const polarityList = (polarities: readonly string[]) => (polarities.length > 0 ? polarities.map(polarityName).join(", ") : null);
const masteryText = (rank: number | null) => (rank === null ? null : rank === 0 ? "None" : `Rank ${String(rank)}`);
const maybe = <T,>(value: T | null, format: (v: T) => string) => (value === null ? null : format(value));

type Gear = WeaponDetails | FrameDetails | CompanionDetails;
const isGear = (d: SectionDetails): d is Gear => d?.kind === "weapon" || d?.kind === "frame" || d?.kind === "companion";
type SectionDetails = Parameters<InfoSection["appliesTo"]>[0]["details"];

function modTraits(mod: ModDetails): string | null {
  const traits = [mod.augment && "Augment", mod.exilus && "Exilus", mod.utility && "Utility"].filter((t): t is string => !!t);
  return traits.length > 0 ? traits.join(", ") : null;
}

const overview: InfoSection = {
  id: "overview",
  title: "Overview",
  tab: "info",
  appliesTo: ({ details }) => details?.kind === "mod",
  render: ({ details, rank }) => {
    if (details?.kind !== "mod") return null;
    const drain = details.drain_by_rank[rank];
    return (
      <FactList
        rows={[
          ["Polarity", details.polarity ? polarityName(details.polarity) : null],
          [
            drain !== undefined && drain < 0 ? `Capacity at rank ${String(rank)}` : `Drain at rank ${String(rank)}`,
            maybe(drain ?? null, formatDrain),
          ],
          ["Max rank", String(details.max_rank)],
          ["Fits", details.compat],
          ["Type", modTraits(details)],
        ]}
      />
    );
  },
};

/** The facts that frame an item at a glance: type, mastery and slots. */
const keyFacts: InfoSection = {
  id: "key-facts",
  title: "Overview",
  tab: "info",
  appliesTo: ({ details }) => isGear(details),
  render: ({ details }) => {
    if (!isGear(details)) return null;
    return (
      <FactList
        rows={[
          ["Type", details.type_name],
          ["Mastery rank", masteryText(details.mastery_req)],
          ["Trigger", details.kind === "weapon" ? details.trigger : null],
          ["Riven disposition", details.kind === "weapon" ? maybe(details.disposition, (d) => `${String(d)} of 5`) : null],
          ["Aura", details.kind === "frame" ? polarityList(details.aura) : null],
          ["Polarities", polarityList(details.polarities)],
          ["Exilus polarity", details.kind === "weapon" ? maybe(details.exilus_polarity, polarityName) : null],
        ]}
      />
    );
  },
};

/** What a plain item is and where to find it. */
const itemFacts: InfoSection = {
  id: "item-facts",
  title: "Overview",
  tab: "info",
  wide: true,
  appliesTo: ({ details }) => details?.kind === "item" && (details.type_name !== "" || details.location !== null),
  render: ({ details }) => {
    if (details?.kind !== "item") return null;
    return (
      <FactList
        rows={[
          ["Type", details.type_name || null],
          ["Location", details.location],
        ]}
      />
    );
  },
};

const rankStats: InfoSection = {
  id: "stats",
  title: "Stats",
  tab: "info",
  appliesTo: ({ details }) => isRanked(details) && details.stats_by_rank.length > 0,
  render: ({ details, rank }) => {
    if (!isRanked(details)) return null;
    const entry = details.stats_by_rank[Math.min(rank, details.stats_by_rank.length - 1)];
    if (!entry) return null;
    const note =
      entry.text_rank === null ? "Description, the same at every rank" : entry.text_rank !== rank ? `Text for rank ${String(entry.text_rank)}` : null;
    return (
      <div className="flex flex-col gap-1">
        <ul className="flex flex-col gap-0.5 text-sm">
          {entry.lines.map((line, i) => (
            <li key={i}>{line}</li>
          ))}
        </ul>
        {note && <p className="text-xs text-muted">{note}</p>}
      </div>
    );
  },
};

const weaponStats: InfoSection = {
  id: "weapon-stats",
  title: "Stats",
  tab: "info",
  appliesTo: ({ details }) => details?.kind === "weapon",
  render: ({ details }) => {
    if (details?.kind !== "weapon") return null;
    return (
      <FactList
        rows={[
          ["Critical chance", maybe(details.critical_chance, formatPercent)],
          ["Critical multiplier", maybe(details.critical_multiplier, (m) => `${formatNumber(m)}×`)],
          ["Status chance", maybe(details.status_chance, formatPercent)],
          [details.melee ? "Attack speed" : "Fire rate", maybe(details.fire_rate, formatNumber)],
          ["Magazine", maybe(details.magazine_size, fmt)],
          ["Reload", maybe(details.reload_time, (s) => `${formatNumber(s)} s`)],
          ["Multishot", maybe(details.multishot, formatNumber)],
          ["Total damage", maybe(details.total_damage, formatNumber)],
        ]}
      />
    );
  },
};

const damage: InfoSection = {
  id: "damage",
  title: "Damage",
  tab: "info",
  appliesTo: ({ details }) => details?.kind === "weapon" && details.damage.length > 0,
  render: ({ details }) => {
    if (details?.kind !== "weapon") return null;
    return <FactList rows={details.damage.map((d) => [d.damage_type, formatNumber(d.amount)])} />;
  },
};

const bodyStats: InfoSection = {
  id: "body-stats",
  title: "Stats",
  tab: "info",
  appliesTo: ({ details }) => details?.kind === "frame" || details?.kind === "companion",
  render: ({ details }) => {
    if (details?.kind !== "frame" && details?.kind !== "companion") return null;
    return (
      <FactList
        rows={[
          ["Health", maybe(details.health, fmt)],
          ["Shield", maybe(details.shield, fmt)],
          ["Armor", maybe(details.armor, fmt)],
          ["Energy", maybe(details.energy, fmt)],
          ["Sprint speed", details.kind === "frame" ? maybe(details.sprint_speed, formatNumber) : null],
        ]}
      />
    );
  },
};

const copies: InfoSection = {
  id: "copies",
  title: "Your copies",
  tab: "info",
  appliesTo: ({ details, copies }) => isRanked(details) && Object.values(copies ?? {}).some((n) => n > 0),
  render: ({ details, copies, rank, setRank }) => {
    const maxRank = maxRankOf(details);
    const ranks = Object.entries(copies ?? {})
      .filter(([, n]) => n > 0)
      .map(([r, n]) => ({ rank: Number(r), count: n }))
      .sort((a, b) => a.rank - b.rank);
    return (
      <ul aria-label="Copies per rank" className="flex flex-wrap gap-1">
        {ranks.map((r) => {
          const label = r.rank === 0 ? "Unranked" : r.rank === maxRank ? `Rank ${String(r.rank)} (max)` : `Rank ${String(r.rank)}`;
          return (
            <li key={r.rank}>
              <Button
                size="sm"
                variant={r.rank === rank ? "primary" : "secondary"}
                aria-pressed={r.rank === rank}
                onClick={() => {
                  setRank(r.rank);
                }}
              >
                {label} ×{fmt(r.count)}
              </Button>
            </li>
          );
        })}
      </ul>
    );
  },
};

const about: InfoSection = {
  id: "about",
  title: "About",
  tab: "info",
  wide: true,
  appliesTo: ({ details }) => (isGear(details) || details?.kind === "item") && details.description !== null,
  render: ({ details }) => (isGear(details) || details?.kind === "item" ? <InfoText>{details.description}</InfoText> : null),
};

const abilities: InfoSection = {
  id: "abilities",
  title: "Abilities",
  tab: "info",
  wide: true,
  appliesTo: ({ details }) => details?.kind === "frame" && (details.abilities.length > 0 || details.passive !== null),
  render: ({ details }) => {
    if (details?.kind !== "frame") return null;
    return (
      <FactList
        rows={[["Passive", details.passive], ...details.abilities.map((ability): [string, string] => [ability.name, ability.description ?? "—"])]}
      />
    );
  },
};

type ComponentRow = { uniqueName: string; name: string; count: number; owned: number; open: (() => void) | null };

function CraftingTable({ crafting, components }: { crafting: Crafting; components: readonly ComponentView[] }) {
  const rows = useMemo<ComponentRow[]>(
    () =>
      components.map((c) => {
        const { name, category } = c;
        return {
          uniqueName: c.uniqueName,
          // Without a catalogue entry the path's last part is the only name there is.
          name: name ?? c.uniqueName.split("/").pop() ?? c.uniqueName,
          count: c.count,
          owned: c.owned,
          open:
            name !== null && category !== null
              ? () => {
                  openItemInfo({ uniqueName: c.uniqueName, name, imageName: c.imageName, category });
                }
              : null,
        };
      }),
    [components],
  );
  const columns: Array<TableColumn<ComponentRow>> = [
    {
      id: "name",
      header: "Component",
      cell: (r) =>
        r.open ? (
          <button type="button" onClick={r.open} className="rounded-sm text-start hover:text-accent hover:underline">
            {r.name}
          </button>
        ) : (
          r.name
        ),
    },
    { id: "count", header: "Needed", width: "sm", align: "end", cell: (r) => fmt(r.count) },
    {
      id: "owned",
      header: "Owned",
      width: "sm",
      align: "end",
      cell: (r) => <span className={r.owned >= r.count ? "text-success" : "text-muted"}>{fmt(r.owned)}</span>,
    },
  ];
  return (
    <div className="flex flex-col gap-2">
      <Table label="Components" columns={columns} data={rows} getRowId={(r) => r.uniqueName} />
      <FactList
        rows={[
          ["Credits", maybe(crafting.build_price, fmt)],
          ["Build time", maybe(crafting.build_time, formatDuration)],
          ["Makes", maybe(crafting.build_quantity, fmt)],
        ]}
      />
    </div>
  );
}

const crafting: InfoSection = {
  id: "crafting",
  title: "Crafting",
  tab: "info",
  wide: true,
  appliesTo: ({ details }) => craftingOf(details) !== null,
  render: ({ details, components }) => {
    const recipe = craftingOf(details);
    return recipe ? <CraftingTable crafting={recipe} components={components} /> : null;
  },
};

/** Tall lists scroll inside the table, so the window keeps its header and tabs. */
const LIST_TABLE = "max-h-[60vh]";

const useColumns: Array<TableColumn<UseView>> = [
  {
    id: "name",
    header: "Item",
    sortValue: (u) => u.name,
    cell: (u) => (
      <button
        type="button"
        onClick={() => {
          openItemInfo({ uniqueName: u.uniqueName, name: u.name, imageName: u.imageName, category: u.category });
        }}
        className="rounded-sm text-start hover:text-accent hover:underline"
      >
        {u.name}
      </button>
    ),
  },
  { id: "category", header: "Category", width: "md", sortValue: (u) => u.category, cell: (u) => u.category },
  { id: "count", header: "Needed", width: "sm", align: "end", sortValue: (u) => u.count, cell: (u) => fmt(u.count) },
];

const usedIn: InfoSection = {
  id: "used-in",
  title: "Used in",
  tab: "info",
  wide: true,
  appliesTo: ({ usedIn }) => usedIn.length > 0,
  render: ({ usedIn }) => <Table label="Used in" columns={useColumns} data={usedIn} getRowId={(u) => u.uniqueName} className={LIST_TABLE} />,
};

const dropColumns: Array<TableColumn<Drop & { key: string }>> = [
  {
    id: "source",
    header: "Source",
    sortValue: (d) => d.location,
    cell: (d) => (
      <>
        {d.location}
        {d.variant && <span className="text-muted"> · {d.variant}</span>}
      </>
    ),
  },
  { id: "rarity", header: "Rarity", width: "md", sortValue: (d) => d.rarity ?? "", cell: (d) => d.rarity ?? "—" },
  { id: "chance", header: "Chance", width: "sm", align: "end", sortValue: (d) => d.chance, cell: (d) => formatChance(d.chance) },
];

function DropTable({ drops }: { drops: readonly Drop[] }) {
  const rows = useMemo(() => drops.map((d, i) => ({ ...d, key: `${d.location}-${String(i)}` })), [drops]);
  return <Table label="Where to get it" columns={dropColumns} data={rows} getRowId={(d) => d.key} className={LIST_TABLE} />;
}

const drops: InfoSection = {
  id: "drops",
  title: "Where to get it",
  tab: "drops",
  wide: true,
  appliesTo: ({ details }) => dropsOf(details).length > 0,
  render: ({ details }) => <DropTable drops={dropsOf(details)} />,
};

function ownedText(owned: RelicSource["owned"]): string {
  if (owned.total === 0) return "None owned";
  return REFINEMENTS.filter((r) => owned[r] > 0)
    .map((r) => `${fmt(owned[r])} ${REFINEMENT_LABEL[r]}`)
    .join(" · ");
}

const relicColumns: Array<TableColumn<RelicSource>> = [
  {
    id: "relic",
    header: "Relic",
    sortValue: (s) => s.relic.fullName,
    cell: (s) => (
      <>
        {s.relic.fullName}
        {s.vaulted === true && (
          <Badge className="ms-2" size="sm">
            Vaulted
          </Badge>
        )}
      </>
    ),
  },
  { id: "rarity", header: "Rarity", width: "md", sortValue: (s) => s.rarity, cell: (s) => s.rarity },
  {
    id: "owned",
    header: "Owned",
    width: "lg",
    align: "end",
    sortValue: (s) => s.owned.total,
    cell: (s) => <span className={s.owned.total > 0 ? "text-success" : "text-muted"}>{ownedText(s.owned)}</span>,
  },
];

const relics: InfoSection = {
  id: "relics",
  title: "Relics",
  tab: "relics",
  wide: true,
  appliesTo: ({ relics }) => relics.length > 0,
  render: ({ relics }) => (
    <Table label="Relics that drop it" columns={relicColumns} data={relics} getRowId={(s) => s.relic.fullName} className={LIST_TABLE} />
  ),
};

export const SECTIONS: readonly InfoSection[] = [
  overview,
  keyFacts,
  itemFacts,
  rankStats,
  weaponStats,
  bodyStats,
  damage,
  copies,
  about,
  abilities,
  crafting,
  usedIn,
  relics,
  drops,
];
