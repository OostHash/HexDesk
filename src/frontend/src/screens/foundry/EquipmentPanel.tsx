import { Hammer, PackageOpen } from "lucide-react";
import { useMemo, useState } from "react";
import { imageSources } from "../../api/catalog";
import { useCraftableItems, useFoundryProgress, useRecipes } from "../../api/foundry";
import { useFilterPresets } from "../../api/presets";
import { useSettings } from "../../api/settings";
import {
  applyBuildingFilter,
  applyReadyFilter,
  DEFAULT_FOUNDRY_FILTERS,
  filterItems,
  FOUNDRY_SORTS,
  foundrySearchMatch,
  foundrySortFrom,
  foundryPresetCodec,
  patchFilters,
  percent,
  sortItems,
  statusOf,
  withStatus,
  type FoundryFilters,
  type FoundryItem,
  type FoundrySort,
  type FoundryStatus,
  type Recipe,
} from "../../domain/foundry";
import { toggleRank } from "../../domain/inventory";
import { CARD_GRID, cardGridStyle, useCardScale } from "../../patterns/CardScale";
import { TableScaleProvider, useTableScale } from "../../patterns/TableScale";
import { ItemImage, ItemImagesContext } from "../../patterns/ItemImage";
import { pageAfterResize, usePageSize, useScrollTopOn } from "../../patterns/PageSize";
import type { Update } from "../../state/filterStore";
import { PresetBar } from "../../patterns/PresetBar";
import { FilterSearch } from "../../patterns/FilterControls";
import { RankFilter } from "../../patterns/RankFilter";
import { TrackButton } from "../../patterns/TrackButton";
import { useShowImages, useShowRecipes, ViewControls, type View } from "../../patterns/ViewControls";
import { Button } from "../../primitives/actions";
import { cn } from "../../primitives/cn";
import { sortByColumn, Table, type Sort, type TableColumn } from "../../primitives/data";
import { Alert, Card, EmptyState, Skeleton } from "../../primitives/display";
import { Select } from "../../primitives/forms";
import { Pagination } from "../../primitives/navigation";
import { CraftCard, FoundryWikiMenu, RecipeButton, StatusBadges, type CraftInfo } from "./CraftCard";
import { FoundryFiltersPopover } from "./FoundryFiltersPopover";
import { useCraftInfo } from "./useCraftInfo";

const VIEW_KEY = "ff-view-foundry";
/** Stored view names from older settings: icons/text-cards are Cards, list-compact is List. */
const readView = (): View => {
  const v = localStorage.getItem(VIEW_KEY);
  return v === "list" || v === "list-compact" ? "list" : "cards";
};
const SORT_KEY = "ff-sort-foundry";

const fmt = (n: number) => n.toLocaleString("en-US");
const EMPTY_ITEMS: FoundryItem[] = [];

type Props = {
  filters: FoundryFilters;
  onFiltersChange: (next: Update<FoundryFilters>) => void;
  onOpen: (item: FoundryItem) => void;
};

/** Craftable items and their recipes for the selected category. */
export function EquipmentPanel({ filters, onFiltersChange, onOpen }: Props) {
  const craftable = useCraftableItems();
  const { building, baseUrl, infoFor, toggleTrack, ctx } = useCraftInfo(onOpen);
  const { data: settings } = useSettings();

  const [page, setPage] = useState(0);
  const [view, setView] = useState<View>(readView);
  const [sort, setSort] = useState<FoundrySort>(() => foundrySortFrom(localStorage.getItem(SORT_KEY)));
  const [columnSort, setColumnSort] = useState<Sort | null>(null);

  // Any filter change (including presets and the navigator) starts at page 1; inventory updates do not.
  const [seenFilters, setSeenFilters] = useState(filters);
  if (seenFilters !== filters) {
    setSeenFilters(filters);
    setPage(0);
  }
  const set = (patch: Partial<FoundryFilters>) => {
    onFiltersChange((previous) => patchFilters(previous, patch));
  };
  const status = statusOf(filters);
  const setStatus = (next: FoundryStatus) => {
    setPage(0);
    onFiltersChange((previous) => withStatus(previous, next));
  };
  const codec = useMemo(() => foundryPresetCodec(filters.activeCat), [filters.activeCat]);
  const presets = useFilterPresets(codec, filters, onFiltersChange, DEFAULT_FOUNDRY_FILTERS);

  const items = craftable.data ?? EMPTY_ITEMS;
  const syndicates = useMemo(() => [...new Set(items.flatMap((item) => item.syndicates))].sort(), [items]);
  const ranks = useMemo(
    () =>
      [...new Set([...items.map((item) => item.mastery_req).filter((rank) => rank != null), ...filters.filterMasteryRanks])].sort((a, b) => a - b),
    [items, filters.filterMasteryRanks],
  );
  const progress = useFoundryProgress();
  const catProgress = progress[filters.activeCat] ?? { done: 0, total: 0 };
  // Chosen in the toolbar; an older stored setting counts until then.
  const [pageSize, setPageSize] = usePageSize("foundry", settings?.foundryPageSize);
  const [cardScale, setCardScale] = useCardScale("foundry");
  const [tableScale, setTableScale] = useTableScale("foundry");
  const [showImages, setShowImages] = useShowImages("foundry");
  const [showRecipes, setShowRecipes] = useShowRecipes("foundry");

  // "Ready" and its count need the recipe of every item. They are fetched once for all craftable items, so
  // the count stays known while the category or search changes.
  const needsRecipes = filters.filterReady;
  const allIds = useMemo(() => items.map((i) => i.unique_name), [items]);
  const allRecipes = useRecipes(allIds);
  const candidates = useMemo(() => filterItems(items, filters), [items, filters]);
  const visible = useMemo(() => {
    const built = applyBuildingFilter(candidates, filters, building);
    if (!needsRecipes) return sortItems(built, sort);
    if (!allRecipes) return [];
    return sortItems(applyReadyFilter(built, filters, allRecipes), sort);
  }, [candidates, filters, allRecipes, building, needsRecipes, sort]);
  const checking = needsRecipes && allRecipes === null;

  // Every pill counts what its list would show with the current category and search; Ready once the
  // recipes are known.
  const statusCounts = useMemo((): Partial<Record<FoundryStatus, number>> => {
    const base = withStatus(filters, "all");
    const inView = filterItems(items, base);
    return {
      all: inView.length,
      missing: filterItems(items, withStatus(base, "missing")).length,
      unmastered: filterItems(items, withStatus(base, "unmastered")).length,
      building: applyBuildingFilter(inView, withStatus(base, "building"), building).length,
      ...(allRecipes ? { ready: applyReadyFilter(inView, withStatus(base, "ready"), allRecipes).length } : {}),
    };
  }, [items, filters, building, allRecipes]);

  const pageCount = Math.ceil(visible.length / pageSize);
  const current = Math.min(page, Math.max(0, pageCount - 1));
  const scroller = useScrollTopOn(current);
  // What the list view sorts each column by. The whole list is sorted, so a recipe that is still loading has no value yet.
  const columnValues = useMemo(
    () => ({
      name: (item: FoundryItem) => item.name,
      category: (item: FoundryItem) => item.category,
      status: (item: FoundryItem) => {
        if (item.mastered) return 4;
        if (item.owned > 0) return 3;
        if (building.has(item.unique_name)) return 2;
        return allRecipes?.get(item.unique_name)?.ready ? 1 : 0;
      },
      parts: (item: FoundryItem) => (item.source_type ? null : (allRecipes?.get(item.unique_name)?.components.length ?? null)),
    }),
    [building, allRecipes],
  );
  const ordered = useMemo(() => sortByColumn(visible, columnValues, view === "list" ? columnSort : null), [visible, columnValues, view, columnSort]);
  const pageItems = useMemo(() => ordered.slice(current * pageSize, (current + 1) * pageSize), [ordered, current, pageSize]);
  const pageIds = useMemo(() => pageItems.map((i) => i.unique_name), [pageItems]);
  // The page's recipes come first while the recipes of every item still load.
  const pageRecipes = useRecipes(pageIds, allRecipes === null);

  const recipeOf = (id: string): Recipe | null => allRecipes?.get(id) ?? pageRecipes?.get(id) ?? null;
  const info = (item: FoundryItem): CraftInfo => ({
    ...infoFor(item, recipeOf(item.unique_name)),
    reason: foundrySearchMatch(item, filters.search).reason,
  });

  const collected = `${fmt(catProgress.done)} / ${fmt(catProgress.total)} collected (${String(percent(catProgress))}%)`;
  const cardCtx = { ...ctx, showParts: showRecipes };
  const countLabel = checking ? "Checking recipes…" : `${fmt(visible.length)} item${visible.length === 1 ? "" : "s"} · ${collected}`;

  const columns: Array<TableColumn<CraftInfo>> = [
    {
      id: "track",
      header: "Track",
      width: "xs",
      hideHeader: true,
      cell: (r) => (
        <TrackButton
          name={r.item.name}
          tracked={r.tracked}
          onToggle={() => {
            toggleTrack(r.item);
          }}
        />
      ),
    },
    {
      id: "name",
      header: "Item",
      sortValue: (r) => columnValues.name(r.item),
      cell: (r) => (
        <span className="flex min-w-0 flex-col gap-0.5">
          <span className="flex min-w-0 items-center gap-2">
            <ItemImage size="sm" sources={imageSources(r.item.unique_name, baseUrl)} name={r.item.name} />
            <RecipeButton item={r.item} onOpen={onOpen} />
          </span>
          {r.reason && <span className="truncate text-xs text-muted">{r.reason}</span>}
        </span>
      ),
    },
    {
      id: "category",
      header: "Category",
      width: "md",
      sortValue: (r) => columnValues.category(r.item),
      cell: (r) => <span className="text-muted">{r.item.category}</span>,
    },
    {
      id: "status",
      header: "Status",
      width: "md",
      sortValue: (r) => columnValues.status(r.item),
      cell: (r) => (
        <span className="flex flex-wrap gap-1">
          <StatusBadges info={r} />
        </span>
      ),
    },
    {
      id: "parts",
      header: "Parts",
      width: "md",
      align: "end",
      sortValue: (r) => columnValues.parts(r.item),
      cell: (r) =>
        r.item.source_type ? (
          <span className="text-muted italic">Acquired in-game</span>
        ) : r.recipe === null ? (
          <span className="text-muted">…</span>
        ) : (
          <span className="tabular-nums">{r.recipe.components.length}</span>
        ),
    },
    { id: "actions", header: "Actions", width: "xs", hideHeader: true, cell: (r) => <FoundryWikiMenu name={r.item.name} /> },
  ];

  const pager = <Pagination page={current} pageCount={pageCount} onPageChange={setPage} summary={countLabel} compact />;

  // List view: the table fills the area below the toolbar and scrolls itself (sticky header).
  const tableMode = view === "list" && !craftable.isError && !(craftable.isPending || checking) && items.length > 0 && visible.length > 0;
  return (
    <ItemImagesContext value={showImages}>
      <div className="flex min-h-0 min-w-0 flex-1 flex-col">
        <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3 lg:px-6">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
            <FilterSearch
              clear={presets.clear}
              label="Search recipes"
              placeholder="Name, category, syndicate, relic…"
              value={filters.search}
              onValueChange={(search) => {
                set({ search });
              }}
              size="sm"
              className="w-64"
            />
            <FoundryFiltersPopover
              filters={filters}
              syndicates={syndicates}
              status={status}
              statusCounts={statusCounts}
              onChange={set}
              onStatusChange={setStatus}
              afterFilters={
                ranks.length > 0 && (
                  <RankFilter
                    label="Mastery rank"
                    triggerLabel="MR"
                    options={ranks.map((rank) => ({ value: rank, label: `MR ${String(rank)}` }))}
                    selected={filters.filterMasteryRanks}
                    onSelect={(rank) => {
                      set({ filterMasteryRanks: toggleRank(filters.filterMasteryRanks, rank) });
                    }}
                    onClear={() => {
                      set({ filterMasteryRanks: [] });
                    }}
                  />
                )
              }
            />
            <ViewControls
              screen="foundry"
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
                setPage(pageAfterResize(current, pageSize, next));
                setPageSize(next);
              }}
              images={showImages}
              onImagesChange={setShowImages}
              recipes={showRecipes}
              onRecipesChange={setShowRecipes}
            />
          </div>
          <PresetBar
            model={presets}
            label="Foundry"
            sort={
              <label className="flex min-w-0 items-center gap-2 text-xs text-muted">
                Sort
                <Select
                  size="sm"
                  value={sort}
                  onChange={(e) => {
                    const next = foundrySortFrom(e.target.value);
                    setSort(next);
                    setColumnSort(null);
                    setPage(0);
                    localStorage.setItem(SORT_KEY, next);
                  }}
                  className="w-40 min-w-0"
                >
                  {FOUNDRY_SORTS.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.label}
                    </option>
                  ))}
                </Select>
              </label>
            }
          />
          {pager}
        </div>

        <div ref={scroller} className={cn("flex min-h-0 flex-1 flex-col", tableMode ? "" : "gap-3 overflow-y-auto p-4")}>
          {craftable.isError ? (
            <Alert
              tone="danger"
              title="Could not load the recipes."
              action={
                <Button
                  size="sm"
                  onClick={() => {
                    void craftable.refetch();
                  }}
                >
                  Retry
                </Button>
              }
            >
              The item database did not answer. Try again, or refresh the item list in Settings.
            </Alert>
          ) : craftable.isPending || checking ? (
            <ul aria-busy="true" className={CARD_GRID} style={cardGridStyle(16, cardScale)}>
              {Array.from({ length: 9 }, (_, i) => (
                <li key={i}>
                  <Card padding="sm">
                    <Skeleton lines={5} />
                  </Card>
                </li>
              ))}
            </ul>
          ) : items.length === 0 ? (
            <EmptyState icon={Hammer} title="No recipes loaded." description="Refresh the item list in Settings first." />
          ) : visible.length === 0 ? (
            status === "building" && !items.some((item) => building.has(item.unique_name)) ? (
              <EmptyState icon={Hammer} title="Nothing is building." description="Items you start in the Foundry show up here." />
            ) : (
              <EmptyState icon={PackageOpen} title="No items match." description="Change the search or the filters." />
            )
          ) : view === "cards" ? (
            <ul className={CARD_GRID} style={cardGridStyle(16, cardScale)}>
              {pageItems.map((item) => (
                <CraftCard key={item.unique_name} info={info(item)} ctx={cardCtx} />
              ))}
            </ul>
          ) : (
            <TableScaleProvider scale={tableScale}>
              <Table
                label="Foundry"
                className="flex-1 rounded-none border-0"
                scrollTopKey={current}
                columns={showRecipes ? columns : columns.filter((c) => c.id !== "parts")}
                data={pageItems.map(info)}
                sort={columnSort}
                onSortChange={(next) => {
                  setColumnSort(next);
                  setPage(0);
                }}
                getRowId={(r) => r.item.unique_name}
              />
            </TableScaleProvider>
          )}
        </div>
      </div>
    </ItemImagesContext>
  );
}
