import { useState } from "react";
import { useItemView } from "../../api/items";
import { wikiNameOf } from "../../domain/credits";
import { isRanked, isTradable, maxRankOf, startRank, type FoundryView, type ItemDetails } from "../../domain/items";
import { wikiUrl } from "../../domain/wiki";
import { cn } from "../../primitives/cn";
import { Skeleton } from "../../primitives/display";
import { FormField, Slider } from "../../primitives/forms";
import type { InfoSection, ItemInfoTarget, SectionContext } from "../../state/itemInfo";
import { SECTIONS } from "./sections";

/** "Rare · Primary mod", "Legendary · Warframe arcane", "Rifle · Mastery rank 7", "Prime set · Rifle", or the category. */
function kindLine(target: ItemInfoTarget, details: ItemDetails | null): string {
  if (target.set) return details && !isRanked(details) ? `Prime set · ${details.type_name}` : target.category;
  if (!details) return target.category;
  const type = details.type_name ? details.type_name.charAt(0) + details.type_name.slice(1).toLowerCase() : target.category;
  if (isRanked(details)) return [details.rarity, type].filter(Boolean).join(" · ");
  if (details.kind === "item") return type;
  const mastery = details.mastery_req ? `Mastery rank ${String(details.mastery_req)}` : null;
  return [type, mastery].filter(Boolean).join(" · ");
}

type InfoTab = InfoSection["tab"];

const NONE: readonly never[] = [];

/** What the item window shows of a catalogue item, split by tab. */
export type ItemInfoData = {
  /** True while the item's details load; the tabs are not known yet. */
  pending: boolean;
  ctx: SectionContext;
  /** What the sections of the Info tab get. */
  infoCtx: SectionContext;
  maxRank: number;
  foundry: FoundryView | null;
  /** True once a rank was picked on the Info tab. */
  rankPicked: boolean;
  /** "Rare · Primary mod", or the category. */
  kind: string;
  /** The set item whose details the Info tab shows, for a set part without details of its own. */
  infoOf: string | null;
  /** Copies owned; null for a set, whose ownership is per part. */
  owned: number | null;
  /** False when the item cannot be traded on warframe.market. */
  tradable: boolean;
  wikiUrl: string;
  byTab: Readonly<Record<InfoTab, readonly InfoSection[]>>;
};

/** The item a part belongs to, such as Ash Prime for its chassis. */
export type PartOf = { uniqueName: string; name: string };

/**
 * Details, relics and sections of one catalogue item. A part of a set without
 * details of its own shows those of `partOf` on the Info tab. Call it in a
 * component keyed by the item, so the rank starts over for each item.
 */
export function useItemInfo(target: ItemInfoTarget, extraSections: readonly InfoSection[], partOf: PartOf | null = null): ItemInfoData {
  // A set shows the details of the item it builds; a set without one has none.
  const viewUnique = target.uniqueName.startsWith("set:") ? null : target.uniqueName;
  const viewQuery = useItemView(viewUnique);
  const view = viewQuery.data;
  const details = view?.details ?? null;
  const parentUnique = partOf && view && !details ? partOf.uniqueName : null;
  const parentQuery = useItemView(parentUnique);
  const parent = parentUnique === null ? undefined : parentQuery.data;
  const copies = view?.copies?.by_rank;
  const maxRank = maxRankOf(details);
  // Until you pick a rank it follows your highest copy, which needs the details to have loaded.
  const [picked, setRank] = useState<number | null>(null);
  const rank = picked ?? startRank(copies, maxRank);
  // A set's relics and ownership are per part, which the set sections list.
  const relics = target.set || !view ? NONE : view.relics;
  const components = view?.components ?? NONE;
  const usedIn = target.set || !view ? NONE : view.usedIn;
  const ctx: SectionContext = { target, details, rank, setRank, copies, relics, components, usedIn };
  // The set's item has nothing to do with the part's market, relics and drops.
  const infoCtx: SectionContext = parent?.details ? { ...ctx, details: parent.details, components: parent.components } : ctx;
  const all = [...SECTIONS, ...extraSections];
  const of = (tab: InfoTab, c: SectionContext) => all.filter((s) => s.tab === tab && s.appliesTo(c));
  return {
    pending: (viewUnique !== null && viewQuery.isPending) || (parentUnique !== null && parentQuery.isPending),
    ctx,
    infoCtx,
    infoOf: parent?.details ? (partOf?.name ?? null) : null,
    maxRank,
    foundry: view?.foundry ?? null,
    rankPicked: picked !== null,
    kind: kindLine(target, details),
    owned: target.set ? null : (view?.owned ?? 0),
    // A prime set is traded as the bundle identified by its own market
    // entry. The catalogue details belong to the item the set builds, which
    // itself is normally not tradable and must not hide the set order book.
    tradable: target.set !== undefined || isTradable(details),
    wikiUrl: details?.wiki_url ?? wikiUrl(target.set ?? wikiNameOf(target.uniqueName, target.name)),
    byTab: {
      market: of("market", ctx),
      info: of("info", infoCtx),
      rewards: of("rewards", ctx),
      relics: of("relics", ctx),
      drops: of("drops", ctx),
    },
  };
}

/**
 * The sections of one tab; the Info tab of a ranked item starts with the rank
 * slider. On a wide window short sections sit two side by side and wide ones
 * (tables, long text) take the full width; a narrow window stacks them.
 */
export function ItemInfoTab({ data, tab }: { data: ItemInfoData; tab: InfoTab }) {
  if (data.pending) return <Skeleton lines={5} />;
  const { maxRank } = data;
  const ctx = tab === "info" ? data.infoCtx : data.ctx;
  return (
    <div className="grid grid-cols-1 gap-x-6 gap-y-4 md:grid-cols-2">
      {tab === "info" && data.infoOf !== null && (
        <p className="text-sm text-muted md:col-span-2">
          Part of {data.infoOf}. The information below is about {data.infoOf}.
        </p>
      )}
      {tab === "info" && maxRank > 0 && (
        <FormField label="Rank" className="md:col-span-2">
          <Slider value={ctx.rank} onValueChange={ctx.setRank} min={0} max={maxRank} formatValue={(r) => `${String(r)} of ${String(maxRank)}`} />
        </FormField>
      )}
      {data.byTab[tab].map((section) => (
        <section
          key={section.id}
          aria-labelledby={`item-info-${section.id}`}
          className={cn("flex min-w-0 flex-col gap-1.5", section.wide && "md:col-span-2")}
        >
          <h3 id={`item-info-${section.id}`} className="text-sm font-semibold">
            {section.title}
          </h3>
          {section.render(ctx)}
        </section>
      ))}
    </div>
  );
}
