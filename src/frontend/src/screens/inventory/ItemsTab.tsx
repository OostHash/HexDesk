import { PackageOpen } from "lucide-react";
import { useMemo, useState } from "react";
import { imageSources, useImageBaseUrl } from "../../api/catalog";
import { useCrafting, useItemListStatus, useRecentChanges } from "../../api/inventory";
import { useFilterPresets } from "../../api/presets";
import { summariesOf, useCardMeta, useInventoryCounts, useListedItems } from "../../api/items";
import { cardSubline, itemRows, limitRows, rankRows } from "../../domain/items";
import { openItemInfo } from "../../state/itemInfo";
import { openItemWindow } from "../../state/itemWindow";
import { useSaveSettings, useSettings } from "../../api/settings";
import {
  CATEGORIES,
  DEFAULT_INVENTORY_FILTERS,
  effectiveSort,
  inventoryPresetCodec,
  needsPrices,
  visibleItems,
  type ItemSummary,
  type InventoryFilters,
  type InventoryRow,
  type SortMode,
} from "../../domain/inventory";
import { ItemImage } from "../../patterns/ItemImage";
import { PresetBar } from "../../patterns/PresetBar";
import { sortByColumn, Table, type Sort, type TableColumn } from "../../primitives/data";
import { Card, EmptyState, Skeleton } from "../../primitives/display";
import { Select } from "../../primitives/forms";
import { CARD_GRID, cardGridStyle, useCardScale } from "../../patterns/CardScale";
import { InventorySidebar } from "../../patterns/InventorySidebar";
import { TableScaleProvider, useTableScale } from "../../patterns/TableScale";
import { ItemImagesContext } from "../../patterns/ItemImage";
import { useShowImages, ViewControls, type View } from "../../patterns/ViewControls";
import { cn } from "../../primitives/cn";
import { Pagination } from "../../primitives/navigation";
import { ChangeBadge, FavoriteButton, ItemCard, MasteryBadge, PriceBadges, recentChangeOf, type ItemCardProps } from "./ItemCard";
import { recentPatch, useInventoryFilters } from "../../state/inventoryFilters";
import { useMinuteNow } from "../../state/useNow";
import { pageAfterResize, usePage, usePageSize, useScrollTopOn } from "../../patterns/PageSize";
import { ItemFiltersPopover } from "./ItemFiltersPopover";
import { OwnedRankFilter } from "./OwnedRankFilter";
import { FilterSearch, ConceptBadge } from "../../patterns/FilterControls";

const VIEW_KEY = "ff-view-inventory";
const readView = (): View => {
  const v = localStorage.getItem(VIEW_KEY);
  return v === "list" || v === "list-compact" ? "list" : "cards";
};

const SORT_LABEL: Readonly<Record<SortMode, string>> = {
  "qty-desc": "Quantity, high to low",
  "qty-asc": "Quantity, low to high",
  "name-asc": "Name, A–Z",
  "name-desc": "Name, Z–A",
  "plat-desc": "Platinum, high to low",
  "plat-asc": "Platinum, low to high",
  "ducat-desc": "Ducats, high to low",
  "ducat-asc": "Ducats, low to high",
  "ducat-ratio-desc": "Ducats per platinum, high to low",
  "ducat-ratio-asc": "Ducats per platinum, low to high",
  recent: "Recently changed",
};

const fmt = (n: number) => n.toLocaleString("en-US");

/** What the list view sorts each column by. */
const COLUMN_VALUES = {
  name: (r: InventoryRow) => r.item.name,
  category: (r: InventoryRow) => r.item.category,
  values: (r: InventoryRow) => r.plat,
  qty: (r: InventoryRow) => r.qty,
};

/** The Items tab of Inventory: every catalogue item with your quantity, by category. */
export function ItemsTab() {
  const summaries = useListedItems();
  const catalogPending = summaries.isPending;
  const recent = useRecentChanges();
  const crafting = useCrafting();
  const baseUrl = useImageBaseUrl();
  const cardMeta = useCardMeta();
  const listStatus = useItemListStatus();
  const { data: settings } = useSettings();
  const saveSettings = useSaveSettings();
  // "1m ago" labels: a minute clock, so 1000 cards do not redraw every second.
  const nowSec = Math.floor(useMinuteNow() / 1000);

  const [filters, setFilters] = useInventoryFilters();
  const [fallbackSort, setFallbackSort] = useState<SortMode>("qty-desc");
  const [view, setView] = useState<View>(readView);
  const [columnSort, setColumnSort] = useState<Sort | null>(null);
  const [cardScale, setCardScale] = useCardScale("inventory");
  const [tableScale, setTableScale] = useTableScale("inventory");
  const [showImages, setShowImages] = useShowImages("inventory");
  const presets = useFilterPresets(inventoryPresetCodec, filters, setFilters, DEFAULT_INVENTORY_FILTERS);
  const set = (patch: Partial<InventoryFilters>) => {
    if (patch.sortMode && !needsPrices(patch.sortMode)) setFallbackSort(patch.sortMode);
    setFilters((previous) => ({ ...previous, ...patch }));
  };

  const items = useMemo(() => summariesOf(summaries.data), [summaries.data]);
  const syndicates = useMemo(() => [...new Set(items.flatMap((item) => item.syndicates))].sort(), [items]);
  /** An item's recent change with how long ago it was, for its badge. */
  const recentOf = (id: string) => recentChangeOf(recent.get(id), nowSec);
  // The backend gives each item its price; none priced means the prices are not there (yet).
  const pricesReady = useMemo(() => items.some((i) => i.plat !== null), [items]);
  const buildingByItem = useMemo(() => new Map(crafting.map((c) => [c.unique_name, c.item_name])), [crafting]);
  const building = useMemo(() => new Set(buildingByItem.keys()), [buildingByItem]);
  const { rows: filtered } = useMemo(
    () => visibleItems(filters, { items, pricesReady, recent, building }, fallbackSort),
    [filters, items, pricesReady, recent, building, fallbackSort],
  );
  const rows = useMemo(() => sortByColumn(filtered, COLUMN_VALUES, view === "list" ? columnSort : null), [filtered, view, columnSort]);
  // Pages of the size chosen in the toolbar; new filters start at page 1 again.
  const [pageSize, setPageSize] = usePageSize("inventory");
  const pager = usePage(rows.length, pageSize, filters);
  const scroller = useScrollTopOn(pager.page);
  const pageRows = useMemo(() => rows.slice(pager.start, pager.end), [rows, pager.start, pager.end]);
  const counts = useInventoryCounts();
  const ranks = counts.ranks;
  const favoriteList = settings?.favorites;
  const favorites = useMemo(() => new Set(Array.isArray(favoriteList) ? (favoriteList as string[]) : []), [favoriteList]);

  const toggleFavorite = (id: string) => {
    const next = favorites.has(id) ? [...favorites].filter((f) => f !== id) : [...favorites, id];
    saveSettings.mutate({ favorites: next });
  };
  const openInfo = (item: ItemSummary) => {
    openItemInfo({ uniqueName: item.unique_name, name: item.name, category: item.category });
  };
  const cardFor = (row: InventoryRow): ItemCardProps => {
    const { item, qty, plat, ducats } = row;
    const meta = cardMeta[item.unique_name];
    const building = buildingByItem.has(item.unique_name);
    const change = recentOf(item.unique_name);
    const slug = item.market_slug;
    const ranked = item.mod_info !== undefined;
    return {
      name: item.name,
      icon: item.unique_name,
      baseUrl,
      subline: cardSubline(item.category, meta),
      note: row.reason,
      rarity: meta?.rarity,
      count: fmt(qty),
      countLabel: `${fmt(qty)} owned`,
      missing: qty === 0 && !building,
      plat,
      ducats,
      onOpenMarket: slug
        ? () => {
            openItemWindow({ slug, name: item.name, rank: null });
          }
        : undefined,
      onOpen: () => {
        openInfo(item);
      },
      favorite: favorites.has(item.unique_name),
      onToggleFavorite: () => {
        toggleFavorite(item.unique_name);
      },
      badges: change ? <ChangeBadge recent={change} /> : undefined,
      recent: change,
      rows: limitRows(ranked ? rankRows(item.copies?.by_rank, meta?.max_rank) : itemRows(item, building)),
    };
  };

  const waitingForPrices = needsPrices(filters.sortMode) && effectiveSort(filters, pricesReady, fallbackSort) !== filters.sortMode;
  const countLabel = waitingForPrices
    ? catalogPending
      ? "Loading platinum prices…"
      : "Platinum prices unavailable"
    : `${fmt(rows.length)} item${rows.length === 1 ? "" : "s"}`;

  const columns: Array<TableColumn<InventoryRow>> = [
    {
      id: "favorite",
      header: "Favourite",
      width: "xs",
      hideHeader: true,
      cell: (r) => (
        <FavoriteButton
          name={r.item.name}
          favorite={favorites.has(r.item.unique_name)}
          onToggle={() => {
            toggleFavorite(r.item.unique_name);
          }}
        />
      ),
    },
    {
      id: "name",
      header: "Item",
      sortValue: COLUMN_VALUES.name,
      cell: (r) => (
        <span className="flex min-w-0 flex-col gap-0.5">
          <span className="flex items-center gap-2">
            <ItemImage size="sm" sources={imageSources(r.item.unique_name, baseUrl)} name={r.item.name} />
            <button
              type="button"
              aria-haspopup="dialog"
              onClick={() => {
                openInfo(r.item);
              }}
              className="truncate rounded-sm hover:text-accent hover:underline"
            >
              {r.item.name}
            </button>
            <MasteryBadge rank={r.mastery} mastered={r.item.mastered} />
            {buildingByItem.has(r.item.unique_name) && <ConceptBadge concept="building" />}
          </span>
          {r.reason && <span className="truncate text-xs text-muted">{r.reason}</span>}
        </span>
      ),
    },
    {
      id: "category",
      header: "Category",
      width: "md",
      sortValue: COLUMN_VALUES.category,
      cell: (r) => <span className="text-muted">{r.item.category}</span>,
    },
    {
      id: "values",
      header: "Value",
      width: "sm",
      sortValue: COLUMN_VALUES.values,
      cell: (r) => (
        <span className="flex gap-1">
          <PriceBadges plat={r.plat} ducats={r.ducats} />
        </span>
      ),
    },
    {
      id: "qty",
      header: "Quantity",
      width: "md",
      align: "end",
      sortValue: COLUMN_VALUES.qty,
      cell: (r) => (
        <span className="inline-flex items-center gap-2">
          <ChangeBadge recent={recentOf(r.item.unique_name)} />
          {fmt(r.qty)}
        </span>
      ),
    },
  ];

  // List view: the table fills the area below the toolbar and scrolls itself (sticky header).
  const tableMode = view === "list" && !catalogPending && rows.length > 0;
  return (
    <ItemImagesContext value={showImages}>
      <div className="flex min-h-0 flex-1">
        <InventorySidebar
          label="Items"
          all={(() => {
            const category = CATEGORIES.find((c) => c.id === "all");
            if (!category) return undefined;
            const owned = counts.owned[category.id] ?? 0;
            const total = counts.total[category.id] ?? 0;
            return {
              id: category.id,
              label: category.label,
              active: filters.category === category.id,
              badge: <span className="text-xs text-muted tabular-nums">{owned > 0 ? `${fmt(owned)} / ${fmt(total)}` : fmt(total)}</span>,
              onSelect: () => {
                set({ category: category.id });
              },
            };
          })()}
          sections={[
            {
              id: "categories",
              rows: CATEGORIES.filter((category) => category.id !== "all").map((category) => {
                const owned = counts.owned[category.id] ?? 0;
                const total = counts.total[category.id] ?? 0;
                return {
                  id: category.id,
                  label: category.label,
                  active: filters.category === category.id,
                  badge: <span className="text-xs text-muted tabular-nums">{owned > 0 ? `${fmt(owned)} / ${fmt(total)}` : fmt(total)}</span>,
                  onSelect: () => {
                    set({ category: category.id });
                  },
                };
              }),
            },
          ]}
          footer={
            listStatus && (
              <p className="mt-auto px-3 pt-3 text-xs text-muted">
                {fmt(listStatus.count)} items · {fmt(listStatus.recipe_count)} recipes
              </p>
            )
          }
        />

        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <FilterSearch
                clear={presets.clear}
                label="Search items"
                placeholder="Name, category, syndicate, relic…"
                value={filters.search}
                onValueChange={(search) => {
                  set({ search });
                }}
                size="sm"
                className="w-72"
              />
              <ItemFiltersPopover
                screen="inventory"
                filters={filters}
                syndicates={syndicates}
                onChange={set}
                onRecentChange={(on) => {
                  set(recentPatch(filters, on));
                }}
                afterFilters={
                  <OwnedRankFilter
                    ranks={ranks}
                    selected={filters.filterRank}
                    onChange={(filterRank) => {
                      set({ filterRank });
                    }}
                  />
                }
              />
            </div>
            <PresetBar
              model={presets}
              label="Inventory"
              sort={
                <label className="flex min-w-0 items-center gap-2 text-xs text-muted">
                  Sort
                  <Select
                    size="sm"
                    value={filters.sortMode}
                    onChange={(e) => {
                      setColumnSort(null);
                      set({ sortMode: e.target.value as SortMode });
                    }}
                    className="w-56 min-w-0"
                  >
                    {(Object.keys(SORT_LABEL) as SortMode[]).map((m) => (
                      <option key={m} value={m}>
                        {SORT_LABEL[m]}
                      </option>
                    ))}
                  </Select>
                </label>
              }
            />
            <div className="flex flex-wrap items-center gap-3">
              <ViewControls
                screen="inventory"
                view={view}
                onViewChange={(next) => {
                  setView(next);
                  localStorage.setItem(VIEW_KEY, next);
                }}
                scale={cardScale}
                onScaleChange={setCardScale}
                tableScale={tableScale}
                onTableScaleChange={setTableScale}
                pageSize={pageSize}
                onPageSizeChange={(next) => {
                  pager.setPage(pageAfterResize(pager.page, pageSize, next));
                  setPageSize(next);
                }}
                images={showImages}
                onImagesChange={setShowImages}
              />
            </div>
            <Pagination page={pager.page} pageCount={pager.pageCount} onPageChange={pager.setPage} summary={countLabel} compact />
          </div>

          <div ref={scroller} className={cn("flex min-h-0 flex-1 flex-col", tableMode ? "" : "gap-3 overflow-y-auto p-4")}>
            {catalogPending ? (
              <ul aria-busy="true" className={CARD_GRID} style={cardGridStyle(11, cardScale)}>
                {Array.from({ length: 12 }, (_, i) => (
                  <li key={i}>
                    <Card padding="sm">
                      <Skeleton lines={4} />
                    </Card>
                  </li>
                ))}
              </ul>
            ) : rows.length === 0 ? (
              <EmptyState
                icon={PackageOpen}
                title="No items found."
                description="Complete a mission or visit a relay to sync your inventory, or change the filters."
              />
            ) : view === "cards" ? (
              <ul className={CARD_GRID} style={cardGridStyle(11, cardScale)}>
                {pageRows.map((row) => (
                  <ItemCard key={row.item.unique_name} {...cardFor(row)} />
                ))}
              </ul>
            ) : (
              <TableScaleProvider scale={tableScale}>
                <Table
                  label="Inventory"
                  className="flex-1 rounded-none border-0"
                  scrollTopKey={pager.page}
                  columns={columns}
                  data={pageRows}
                  sort={columnSort}
                  onSortChange={(next) => {
                    setColumnSort(next);
                    pager.setPage(0);
                  }}
                  getRowId={(r) => r.item.unique_name}
                />
              </TableScaleProvider>
            )}
          </div>
        </div>
      </div>
    </ItemImagesContext>
  );
}
