import { PackageOpen } from "lucide-react";
import { useMemo, useState } from "react";
import { useImageBaseUrl } from "../../api/catalog";
import { prioritisePrice, useLivePrices, useQueuePrices } from "../../api/market";
import { DEFAULT_MOD_FILTERS, modPresetCodec, priceOf, visibleMods, type ModFilters } from "../../domain/market";
import { useFilterPresets } from "../../api/presets";
import { PresetBar } from "../../patterns/PresetBar";
import { FilterSearch } from "../../patterns/FilterControls";
import { cardSubline, limitRows, MOD_GROUPS, modDisplayName, rankRows } from "../../domain/items";
import { summariesOf, useCardMeta, useInventoryCounts, useItemSummaries, useModGroupCounts } from "../../api/items";
import { useOwnedRivens } from "../../api/rivens";
import { ownRivenCards, rivenRows, visibleRivens, type RivenEntry } from "../../domain/rivenCards";
import type { OwnedRivens } from "../../domain/rivens";
import type { CatalogItem } from "../../domain/relics";
import { openRiven } from "../../state/navigation";
import { useSaveSettings, useSettings } from "../../api/settings";
import { openItemInfo } from "../../state/itemInfo";
import { ChangeBadge, ItemCard, recentChangeOf } from "./ItemCard";
import { ModFiltersPopover } from "./ModFiltersPopover";
import { type ItemSummary, type ModGroupCounts } from "../../domain/inventory";
import { matchMod } from "../../domain/modSearch";
import { Card, EmptyState, Skeleton } from "../../primitives/display";
import { Select } from "../../primitives/forms";
import { Pagination } from "../../primitives/navigation";
import { CARD_GRID, cardGridStyle, useCardScale } from "../../patterns/CardScale";
import { InventorySidebar } from "../../patterns/InventorySidebar";
import { ItemImagesContext } from "../../patterns/ItemImage";
import { useShowImages, ViewControls } from "../../patterns/ViewControls";
import { pageAfterResize, usePageSize, useScrollTopOn } from "../../patterns/PageSize";
import { fmt } from "../../patterns/MarketBadges";
import type { MarketTarget } from "../../domain/market";
import { useRecentChanges } from "../../api/inventory";
import { createFilterStore, type Update } from "../../state/filterStore";
import { createRecentSort } from "../../state/recentSort";
import { useMinuteNow } from "../../state/useNow";

const filterStore = createFilterStore<ModFilters>(DEFAULT_MOD_FILTERS);
const recentSort = createRecentSort<ModFilters["sort"]>();

const NO_RIVENS: OwnedRivens = { rivens: [], veiled: {}, counts: { owned: 0, total: 0 }, unrevealed: 0 };

const SECTION_LABEL = { mods: "All mods", arcanes: "All arcanes" } as const;

const RIVEN_GROUP = "mod-riven";

/** A card on the page: a catalogue mod or arcane, or an entry of the Rivens group. */
type Entry = { kind: "mod"; item: ItemSummary } | RivenEntry;

const SORT_LABEL: Readonly<Record<ModFilters["sort"], string>> = {
  qty: "Most owned",
  plat: "Most platinum",
  recent: "Recently changed",
  az: "Name, A–Z",
  za: "Name, Z–A",
};

/** Mods and arcanes with copies per rank and prices. */
export function ModsTab({ onOpen }: { onOpen: (target: MarketTarget) => void }) {
  const summaries = useItemSummaries();
  const { prices } = useLivePrices();
  const baseUrl = useImageBaseUrl();
  const cardMeta = useCardMeta();
  const recent = useRecentChanges();
  const nowSec = Math.floor(useMinuteNow() / 1000);
  const { data: settings } = useSettings();
  const saveSettings = useSaveSettings();
  const favoriteList = settings?.favorites;
  const favorites = useMemo(() => new Set(Array.isArray(favoriteList) ? (favoriteList as string[]) : []), [favoriteList]);
  const toggleFavorite = (id: string) => {
    const next = favorites.has(id) ? [...favorites].filter((f) => f !== id) : [...favorites, id];
    saveSettings.mutate({ favorites: next });
  };
  const [filters, setFilters] = filterStore.useFilters();
  const [page, setPage] = useState(0);
  const [pageSize, setPageSize] = usePageSize("mods");
  const [cardScale, setCardScale] = useCardScale("mods");
  const [showImages, setShowImages] = useShowImages("mods");
  const replaceFilters = (next: Update<ModFilters>) => {
    setFilters(next);
    setPage(0);
  };
  const set = (patch: Partial<ModFilters>) => {
    replaceFilters((previous) => ({ ...previous, ...patch }));
  };
  const presets = useFilterPresets(modPresetCodec, filters, replaceFilters, DEFAULT_MOD_FILTERS);

  const all = summariesOf(summaries.data);
  const byId = useMemo(() => new Map(all.map((i) => [i.unique_name, i])), [all]);
  const ownedRivens = useOwnedRivens();
  const rivenCards = useMemo(() => ownRivenCards(ownedRivens.data ?? NO_RIVENS), [ownedRivens.data]);
  const veiled = useMemo(() => new Map(Object.entries(ownedRivens.data?.veiled ?? {})), [ownedRivens.data]);
  const rivenCtx = useMemo(
    () => ({
      meta: cardMeta,
      price: (i: CatalogItem) => priceOf(prices, byId.get(i.unique_name)?.market_slug ?? null) ?? 0,
      recent,
    }),
    [cardMeta, prices, byId, recent],
  );
  const isRivens = filters.group === RIVEN_GROUP;
  // Rivens are listed from the inventory, not the catalogue: see src/frontend/src/domain/rivenCards.ts.
  const rows = useMemo(
    (): Entry[] =>
      isRivens
        ? visibleRivens(all, rivenCards, veiled, filters, rivenCtx)
        : visibleMods(all, filters, { prices, meta: cardMeta, recent }).map((item) => ({ kind: "mod", item })),
    [isRivens, all, rivenCards, veiled, filters, rivenCtx, prices, cardMeta, recent],
  );
  const ranks = useInventoryCounts().ranks;
  const modCounts = useModGroupCounts();
  const rivenCounts = (ownedRivens.data ?? NO_RIVENS).counts;
  const counts = useMemo(
    (): ModGroupCounts => ({
      owned: { ...modCounts.owned, [RIVEN_GROUP]: rivenCounts.owned },
      total: { ...modCounts.total, [RIVEN_GROUP]: rivenCounts.total },
    }),
    [modCounts, rivenCounts],
  );
  const ownedCount = counts.owned[filters.group] ?? 0;
  const totalCount = counts.total[filters.group] ?? 0;
  const pageCount = Math.ceil(rows.length / pageSize);
  const current = Math.min(page, Math.max(0, pageCount - 1));
  const scroller = useScrollTopOn(current);
  const pageItems = rows.slice(current * pageSize, (current + 1) * pageSize);
  useQueuePrices(
    useMemo(() => pageItems.flatMap((e) => (e.kind === "riven" ? [] : (byId.get(e.item.unique_name)?.market_slug ?? []))), [pageItems, byId]),
  );

  const open = (t: MarketTarget) => {
    prioritisePrice(t.slug);
    onOpen(t);
  };

  return (
    <ItemImagesContext value={showImages}>
      <div className="flex min-h-0 flex-1">
        <InventorySidebar
          label="Mods & Arcanes"
          all={(() => {
            const group = MOD_GROUPS.find((entry) => entry.id === "all");
            if (!group) return undefined;
            const owned = counts.owned[group.id] ?? 0;
            const total = counts.total[group.id] ?? 0;
            return {
              id: group.id,
              label: group.label,
              active: filters.group === group.id,
              badge: <span className="text-xs text-muted tabular-nums">{owned > 0 ? `${fmt(owned)} / ${fmt(total)}` : fmt(total)}</span>,
              onSelect: () => {
                set({ group: group.id });
              },
            };
          })()}
          branches={(["mods", "arcanes"] as const).map((section) => ({
            id: section,
            label: SECTION_LABEL[section],
            active: filters.group === section,
            defaultExpanded: true,
            onSelect: () => {
              set({ group: section });
            },
            badge: (
              <span className="text-xs text-muted tabular-nums">
                {fmt(counts.owned[section] ?? 0)} / {fmt(counts.total[section] ?? 0)}
              </span>
            ),
            rows: MOD_GROUPS.filter((group) => group.section === section && group.id !== section).map((group) => {
              const owned = counts.owned[group.id] ?? 0;
              const total = counts.total[group.id] ?? 0;
              return {
                id: group.id,
                label: group.label,
                active: filters.group === group.id,
                badge: <span className="text-xs text-muted tabular-nums">{owned > 0 ? `${fmt(owned)} / ${fmt(total)}` : fmt(total)}</span>,
                onSelect: () => {
                  set({ group: group.id });
                },
              };
            }),
          }))}
        />
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3 lg:px-6">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <FilterSearch
                clear={presets.clear}
                label="Search mods and arcanes"
                placeholder="Name, element, polarity, effect…"
                value={filters.search}
                onValueChange={(search) => {
                  set({ search });
                }}
                size="sm"
                className="w-64"
              />
              <ModFiltersPopover
                screen="mods"
                filters={filters}
                ranks={ranks}
                onChange={set}
                onRecentChange={(recent) => {
                  set({ recent, sort: recent ? recentSort.on(filters.sort) : recentSort.off(filters.sort) });
                }}
              />
              <ViewControls
                screen="mods"
                scale={cardScale}
                onScaleChange={setCardScale}
                pageSize={pageSize}
                onPageSizeChange={(next) => {
                  setPage(pageAfterResize(current, pageSize, next));
                  setPageSize(next);
                }}
                images={showImages}
                onImagesChange={setShowImages}
              />
            </div>
            <PresetBar
              model={presets}
              label="Mods & Arcanes"
              sort={
                <label className="flex min-w-0 items-center gap-2 text-xs text-muted">
                  Sort
                  <Select
                    size="sm"
                    value={filters.sort}
                    onChange={(e) => {
                      set({ sort: e.target.value as ModFilters["sort"] });
                    }}
                    className="w-40 min-w-0"
                  >
                    {(Object.keys(SORT_LABEL) as Array<ModFilters["sort"]>).map((m) => (
                      <option key={m} value={m}>
                        {SORT_LABEL[m]}
                      </option>
                    ))}
                  </Select>
                </label>
              }
            />
            <Pagination
              page={current}
              pageCount={pageCount}
              onPageChange={setPage}
              summary={`${fmt(ownedCount)} owned · ${fmt(totalCount)} total · ${fmt(rows.length)} shown`}
              compact
            />
          </div>

          <div ref={scroller} className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4 lg:p-6">
            {summaries.isPending ? (
              <ul aria-busy="true" className={CARD_GRID} style={cardGridStyle(10, cardScale)}>
                {Array.from({ length: 12 }, (_, i) => (
                  <li key={i}>
                    <Card padding="sm">
                      <Skeleton lines={4} />
                    </Card>
                  </li>
                ))}
              </ul>
            ) : rows.length === 0 ? (
              <EmptyState icon={PackageOpen} title="No mods or arcanes match." description="Change the search or the filters." />
            ) : (
              <ul className={CARD_GRID} style={cardGridStyle(10, cardScale)}>
                {pageItems.map((entry) => {
                  if (entry.kind === "riven") {
                    const r = entry.riven;
                    return (
                      <ItemCard
                        key={`riven-${r.id}`}
                        name={r.name}
                        icon={r.itemType}
                        baseUrl={baseUrl}
                        subline={r.subline}
                        rarity={cardMeta[r.itemType]?.rarity}
                        count="1"
                        countLabel="1 owned"
                        missing={false}
                        plat={null}
                        ducats={null}
                        onOpen={() => {
                          openRiven(r.id);
                        }}
                        rows={rivenRows(r)}
                      />
                    );
                  }
                  const item = entry.item;
                  const summary = byId.get(item.unique_name);
                  const slug = summary?.market_slug ?? null;
                  const price = priceOf(prices, slug);
                  const count = entry.kind === "veiled" ? entry.count : (summary?.owned ?? 0);
                  const meta = cardMeta[item.unique_name];
                  const change = recentChangeOf(recent.get(item.unique_name), nowSec);
                  return (
                    <ItemCard
                      key={item.unique_name}
                      name={modDisplayName(item)}
                      icon={item.unique_name}
                      baseUrl={baseUrl}
                      subline={cardSubline(item.category, meta)}
                      note={filters.search ? matchMod(filters.search, modDisplayName(item), meta).reason : null}
                      rarity={meta?.rarity}
                      count={count === 0 ? "—" : fmt(count)}
                      countLabel={count === 0 ? "Not owned" : `${fmt(count)} owned`}
                      missing={count === 0}
                      plat={price}
                      ducats={null}
                      onOpenMarket={
                        slug === null
                          ? undefined
                          : () => {
                              open({ slug, name: item.name, rank: null });
                            }
                      }
                      onOpen={() => {
                        openItemInfo({ uniqueName: item.unique_name, name: item.name, category: item.category });
                      }}
                      favorite={favorites.has(item.unique_name)}
                      onToggleFavorite={() => {
                        toggleFavorite(item.unique_name);
                      }}
                      badges={change ? <ChangeBadge recent={change} /> : undefined}
                      recent={change}
                      rows={limitRows(rankRows(summary?.copies?.by_rank, meta?.max_rank))}
                    />
                  );
                })}
              </ul>
            )}
          </div>
        </div>
      </div>
    </ItemImagesContext>
  );
}
