import { RefreshCw, SearchX } from "lucide-react";
import { useMemo, useState } from "react";
import { useImageBaseUrl } from "../../api/catalog";
import { useFilterPresets } from "../../api/presets";
import { useDropData, useDropRates, useRelicCounts } from "../../api/relics";
import {
  DEFAULT_RELIC_FILTERS,
  filterRelics,
  highlightTerms,
  rewardMatchesSearch,
  REFINEMENTS,
  REFINEMENT_LABEL,
  relicDone,
  relicSearchMatch,
  type RelicValue,
  relicPresetCodec,
  type RelicDrop,
  type RelicFilters,
} from "../../domain/relics";
import { PresetBar } from "../../patterns/PresetBar";
import { TileGrid } from "../../patterns/TileGrid";
import { Button } from "../../primitives/actions";
import { sortByColumn, Table, type Sort, type TableColumn } from "../../primitives/data";
import { Alert, Card, EmptyState, Skeleton } from "../../primitives/display";
import { toast } from "../../primitives/overlay";
import { Select } from "../../primitives/forms";
import { Pagination } from "../../primitives/navigation";
import { cn } from "../../primitives/cn";
import { CARD_GRID, cardGridStyle, useCardScale } from "../../patterns/CardScale";
import { TableScaleProvider, useTableScale } from "../../patterns/TableScale";
import { ItemImagesContext } from "../../patterns/ItemImage";
import { useShowImages, ViewControls, type View } from "../../patterns/ViewControls";
import { pageAfterResize, usePageSize, useScrollTopOn } from "../../patterns/PageSize";
import { RelicCard, type RelicCardShared } from "./RelicCard";
import { RelicFiltersPopover } from "./RelicFiltersPopover";
import { FilterSearch, ConceptBadge } from "../../patterns/FilterControls";
import { createFilterStore } from "../../state/filterStore";
import { ItemLink } from "../../patterns/ItemLink";

const VIEW_KEY = "ff-view-relic";

const readView = (): View => (localStorage.getItem(VIEW_KEY) === "list" ? "list" : "cards");

const SORTS: ReadonlyArray<{ value: RelicFilters["sort"]; label: string }> = [
  { value: "count", label: "Most owned" },
  { value: "plat", label: "Avg platinum" },
  { value: "ducats", label: "Avg ducats" },
  { value: "az", label: "A–Z" },
  { value: "za", label: "Z–A" },
];

const filterStore = createFilterStore<RelicFilters>(DEFAULT_RELIC_FILTERS);

type Props = { values: ReadonlyMap<string, RelicValue> };

export function RelicsTab({ values }: Props) {
  const drops = useDropData();
  const baseUrl = useImageBaseUrl();
  const [filters, setFilters] = filterStore.useFilters();
  const [page, setPage] = useState(0);
  const [view, setView] = useState<View>(readView);
  const [columnSort, setColumnSort] = useState<Sort | null>(null);
  const [pageSize, setPageSize] = usePageSize("relics");
  const [cardScale, setCardScale] = useCardScale("relics");
  const [tableScale, setTableScale] = useTableScale("relics");
  const [showImages, setShowImages] = useShowImages("relics");

  const applyFilters = (next: RelicFilters) => {
    setFilters(next);
    setPage(0);
  };
  const presets = useFilterPresets(relicPresetCodec, filters, applyFilters, DEFAULT_RELIC_FILTERS);
  const update = (patch: Partial<RelicFilters>) => {
    setFilters((previous) => ({ ...previous, ...patch }));
    setPage(0);
  };

  const ctx = useMemo(() => ({ values }), [values]);
  const visible = useMemo(() => filterRelics(drops.data ?? [], filters, ctx), [drops.data, filters, ctx]);
  const ownedCount = useRelicCounts().owned;
  const highlight = highlightTerms(filters.search);
  const rewardMatches = highlight.length > 0 && visible.some((d) => d.rewards.some((r) => rewardMatchesSearch(highlight, r.itemName)));
  const pageCount = Math.ceil(visible.length / pageSize);
  const current = Math.min(page, Math.max(0, pageCount - 1));
  const scroller = useScrollTopOn(current);
  // What the list view sorts each column by; refinements by how many relics are refined.
  const columnValues = useMemo(
    () => ({
      name: (d: RelicDrop) => d.fullName,
      owned: (d: RelicDrop) => d.owned.total,
      refinements: (d: RelicDrop) => d.owned.total - d.owned.intact,
      status: (d: RelicDrop) => Number(relicDone(d, filters.ignoreFormaKuva)),
    }),
    [filters.ignoreFormaKuva],
  );
  const ordered = useMemo(() => sortByColumn(visible, columnValues, view === "list" ? columnSort : null), [visible, columnValues, view, columnSort]);
  const paged = ordered.slice(current * pageSize, (current + 1) * pageSize);
  const rates = useDropRates();
  const shared: RelicCardShared = { baseUrl, ignoreFormaKuva: filters.ignoreFormaKuva, rates, highlight };

  const columns = useMemo<Array<TableColumn<RelicDrop>>>(
    () => [
      {
        id: "name",
        header: "Relic",
        sortValue: columnValues.name,
        cell: (d) => {
          const reason = relicSearchMatch(d, filters.search).reason;
          return (
            <span className="flex min-w-0 flex-col gap-0.5">
              <span className="flex items-center gap-2">
                <ItemLink uniqueName={d.uniqueName}>{d.fullName}</ItemLink>
                {d.vaulted === true && <ConceptBadge concept="vaulted" />}
              </span>
              {reason && <span className="truncate text-xs text-muted">{reason}</span>}
            </span>
          );
        },
      },
      { id: "owned", header: "Owned", width: "sm", sortValue: columnValues.owned, cell: (d) => d.owned.total, align: "end" },
      {
        id: "refinements",
        header: "Refinements",
        width: "lg",
        sortValue: columnValues.refinements,
        cell: (d) => {
          const c = d.owned;
          return REFINEMENTS.filter((r) => c[r] > 0)
            .map((r) => `${String(c[r])} ${REFINEMENT_LABEL[r]}`)
            .join(", ");
        },
      },
      {
        id: "status",
        header: "Status",
        width: "md",
        sortValue: columnValues.status,
        cell: (d) => (relicDone(d, filters.ignoreFormaKuva) ? <ConceptBadge concept="complete" /> : null),
      },
    ],
    [columnValues, filters.ignoreFormaKuva, filters.search],
  );

  if (drops.isPending) {
    return (
      <div aria-busy="true" className="flex flex-col gap-3">
        <p className="text-sm text-muted">Loading relics…</p>
        <TileGrid>
          {Array.from({ length: 6 }, (_, i) => (
            <li key={i}>
              <Card padding="sm">
                <Skeleton lines={4} />
              </Card>
            </li>
          ))}
        </TileGrid>
      </div>
    );
  }

  if (drops.isError) {
    return (
      <div className="p-4 lg:p-6">
        <Alert
          tone="danger"
          title="Could not load the relics"
          action={
            <Button
              size="sm"
              leadingIcon={RefreshCw}
              onClick={() => {
                drops.refresh().catch(() => toast({ title: "Still could not load the relics", tone: "danger" }));
              }}
            >
              Retry
            </Button>
          }
        >
          {String(drops.error)}
        </Alert>
      </div>
    );
  }

  // List view: the table fills the area below the toolbar and scrolls itself (sticky header).
  const tableMode = view === "list" && visible.length > 0;
  return (
    <ItemImagesContext value={showImages}>
      <div className="flex min-h-0 min-w-0 flex-1 flex-col">
        <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3 lg:px-6">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
            <FilterSearch
              clear={presets.clear}
              label="Search relics and rewards"
              placeholder="Relic or reward names…"
              value={filters.search}
              onValueChange={(search) => {
                update({ search });
              }}
              size="sm"
              className="w-72"
            />
            <RelicFiltersPopover screen="relics" filters={filters} onChange={update} />
          </div>

          <PresetBar
            model={presets}
            label="Relics"
            sort={
              <label className="flex min-w-0 items-center gap-2 text-xs text-muted">
                Sort
                <Select
                  size="sm"
                  value={filters.sort}
                  onChange={(event) => {
                    setColumnSort(null);
                    update({ sort: event.target.value as RelicFilters["sort"] });
                  }}
                  className="w-40 min-w-0"
                >
                  {SORTS.map((s) => (
                    <option key={s.value} value={s.value}>
                      {s.label}
                    </option>
                  ))}
                </Select>
              </label>
            }
          />
          <div className="flex flex-wrap items-center gap-3">
            <ViewControls
              screen="relics"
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
            />
          </div>
          <Pagination
            page={current}
            pageCount={pageCount}
            onPageChange={setPage}
            summary={`${String(visible.length)} relics · ${String(ownedCount)} owned`}
            compact
          />
        </div>

        <div
          ref={scroller}
          role="region"
          aria-label="Relic collection"
          // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- the card collection is independently scrollable
          tabIndex={0}
          className={cn(
            "flex min-h-0 flex-1 flex-col outline-none focus-visible:outline-2 focus-visible:outline-focus",
            tableMode ? "" : "gap-3 overflow-y-auto p-4 lg:p-6",
          )}
        >
          {rewardMatches && (
            <p className={cn("text-sm text-muted", tableMode && "px-4 pt-3 pb-2")}>Rewards matching your search are marked “Match”.</p>
          )}

          {visible.length === 0 ? (
            <EmptyState icon={SearchX} title="No relics match." />
          ) : view === "cards" ? (
            <ul className={CARD_GRID} style={cardGridStyle(22, cardScale)}>
              {paged.map((drop) => (
                <RelicCard key={drop.fullName} drop={drop} shared={shared} />
              ))}
            </ul>
          ) : (
            <TableScaleProvider scale={tableScale}>
              <Table
                label="Relics"
                className="flex-1 rounded-none border-0"
                scrollTopKey={current}
                columns={columns}
                data={paged}
                sort={columnSort}
                onSortChange={(next) => {
                  setColumnSort(next);
                  setPage(0);
                }}
                getRowId={(d) => d.fullName}
              />
            </TableScaleProvider>
          )}
        </div>
      </div>
    </ItemImagesContext>
  );
}
