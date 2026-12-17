import { Copy as CopyIcon, PackageOpen } from "lucide-react";
import { useMemo } from "react";
import { imageSources, useImageBaseUrl } from "../../api/catalog";
import { useCrafting } from "../../api/inventory";
import { useQueueSetPrices, useSetCounts } from "../../api/market";
import {
  DEFAULT_SET_FILTERS,
  SET_GROUPS,
  setPresetCodec,
  setValueLoading,
  visibleSets,
  type PrimeSet,
  type SetContext,
  type SetFilters,
  type SetSummary,
  type SetValue,
} from "../../domain/market";
import { CARD_GRID, cardGridStyle, useCardScale } from "../../patterns/CardScale";
import { InventorySidebar } from "../../patterns/InventorySidebar";
import { ItemImage, ItemImagesContext } from "../../patterns/ItemImage";
import { useShowImages, ViewControls } from "../../patterns/ViewControls";
import { pageAfterResize, usePage, usePageSize, useScrollTopOn } from "../../patterns/PageSize";
import { Pagination } from "../../primitives/navigation";
import { cn } from "../../primitives/cn";
import { Badge, Card, Chip, EmptyState, Skeleton } from "../../primitives/display";
import { Select } from "../../primitives/forms";
import { DucatBadge, fmt } from "../../patterns/MarketBadges";
import { useFilterPresets } from "../../api/presets";
import { PresetBar } from "../../patterns/PresetBar";
import { SetFiltersPopover } from "./SetFiltersPopover";
import { FilterSearch, ConceptBadge } from "../../patterns/FilterControls";
import { openPartInfo, openSetInfo, SetPartsTable, SetValueLine, useSetData } from "./SetParts";
import { createFilterStore } from "../../state/filterStore";

const SORT_LABEL: Readonly<Record<SetFilters["sort"], string>> = {
  value: "Most platinum",
  plat: "Highest set price",
  ducats: "Most ducats",
  az: "Name, A–Z",
  za: "Name, Z–A",
};

function SetCard({
  set,
  summary,
  value,
  note,
  ctx,
  building,
  baseUrl,
}: {
  set: PrimeSet;
  summary: SetSummary;
  value: SetValue;
  note: string | null;
  ctx: SetContext;
  building: boolean;
  baseUrl: string | undefined;
}) {
  return (
    <li>
      <Card as="article" padding="sm" interactive className={cn("flex h-full flex-col gap-2", summary.complete && "border-success/60")}>
        <header className="flex items-center gap-3">
          <ItemImage size="lg" sources={imageSources(set.parent.unique_name, baseUrl)} name={set.name} />
          <div className="flex min-w-0 flex-1 flex-col gap-1">
            <h3 className="flex min-w-0 text-sm">
              <button
                type="button"
                aria-haspopup="dialog"
                onClick={() => {
                  openSetInfo(set);
                }}
                className="truncate rounded-sm text-start font-semibold hover:text-accent hover:underline"
              >
                {set.name}
              </button>
            </h3>
            <span className="flex flex-wrap gap-1">
              {summary.complete ? (
                <ConceptBadge concept="complete" />
              ) : (
                <Badge>
                  {summary.owned} of {set.parts.length} parts
                </Badge>
              )}
              {summary.dupes && (
                <Badge tone="warning" icon={CopyIcon}>
                  Dupes
                </Badge>
              )}
              {building && <ConceptBadge concept="building" />}
              {summary.vaulted && <ConceptBadge concept="vaulted" />}
            </span>
            {note && <p className="truncate text-xs text-accent">{note}</p>}
          </div>
        </header>
        <SetPartsTable
          set={set}
          ctx={ctx}
          onOpenPart={(part) => {
            openPartInfo(part);
          }}
        />
        <SetValueLine value={value} complete={summary.complete} loading={setValueLoading(set, summary, ctx)} name={set.name} />
      </Card>
    </li>
  );
}

const filterStore = createFilterStore<SetFilters>(DEFAULT_SET_FILTERS);

/** Prime sets: completion, duplicates and what selling them is worth. */
export function SetsTab() {
  const { sets, ctx, isPending } = useSetData();
  const crafting = useCrafting();
  const baseUrl = useImageBaseUrl();
  const [filters, setFilters] = filterStore.useFilters();
  const presets = useFilterPresets(setPresetCodec, filters, setFilters, DEFAULT_SET_FILTERS);

  // Queues again when which sets have parts owned changes, as that changes the order.
  useQueueSetPrices(sets.map((s) => (s.owned_parts > 0 ? "1" : "0")).join(""));

  const buildingItems = useMemo(() => new Set(crafting.map((job) => job.unique_name)), [crafting]);
  const rows = useMemo(() => visibleSets(sets, filters, ctx, buildingItems), [sets, filters, ctx, buildingItems]);
  const counts = useSetCounts();
  const [pageSize, setPageSize] = usePageSize("sets");
  const [cardScale, setCardScale] = useCardScale("sets");
  const [showImages, setShowImages] = useShowImages("sets");
  const pager = usePage(rows.length, pageSize, filters);
  const scroller = useScrollTopOn(pager.page);
  const set = (patch: Partial<SetFilters>) => {
    setFilters((previous) => ({ ...previous, ...patch }));
  };
  const building = (s: PrimeSet) =>
    crafting.some((c) => c.unique_name === s.parent.unique_name || s.parts.some((p) => p.unique_name === c.unique_name));
  const withParts = counts.with_parts[filters.group] ?? 0;
  const total = counts.total[filters.group] ?? 0;

  return (
    <ItemImagesContext value={showImages}>
      <div className="flex min-h-0 flex-1">
        <InventorySidebar
          label="Prime Sets"
          all={(() => {
            const group = SET_GROUPS.find((entry) => entry.id === "all");
            if (!group) return undefined;
            const owned = counts.with_parts[group.id] ?? 0;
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
          sections={[
            {
              id: "sets",
              rows: SET_GROUPS.filter((group) => group.id !== "all").map((group) => {
                const owned = counts.with_parts[group.id] ?? 0;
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
            },
          ]}
          footer={
            <dl aria-label="Ducats" className="mt-auto flex flex-col gap-1 border-t border-border px-3 pt-3 pb-1 text-xs text-muted">
              <div className="flex items-center justify-between gap-2">
                <dt>In owned parts</dt>
                <dd>
                  <DucatBadge value={counts.ducats} />
                </dd>
              </div>
              <div className="flex items-center justify-between gap-2">
                <dt>From dupes</dt>
                <dd>
                  <DucatBadge value={counts.spare_ducats} />
                </dd>
              </div>
            </dl>
          }
        />
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3 lg:px-6">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <FilterSearch
                clear={presets.clear}
                label="Search sets"
                placeholder="Set, part, vaulted, category…"
                value={filters.search}
                onValueChange={(search) => {
                  set({ search });
                }}
                size="sm"
                className="w-64"
              />
              <div role="group" aria-label="Show" className="flex flex-wrap gap-1">
                <Chip
                  active={filters.hasParts}
                  onActiveChange={(hasParts) => {
                    set({ hasParts });
                  }}
                >
                  Has parts
                </Chip>
                <Chip
                  active={filters.dupes}
                  onActiveChange={(dupes) => {
                    set({ dupes });
                  }}
                >
                  Dupes
                </Chip>
              </div>
              <SetFiltersPopover screen="sets" filters={filters} onChange={set} />
              <ViewControls
                screen="sets"
                scale={cardScale}
                onScaleChange={setCardScale}
                pageSize={pageSize}
                onPageSizeChange={(next) => {
                  pager.setPage(pageAfterResize(pager.page, pageSize, next));
                  setPageSize(next);
                }}
                images={showImages}
                onImagesChange={setShowImages}
              />
            </div>
            <PresetBar
              model={presets}
              label="Prime Sets"
              sort={
                <label className="flex min-w-0 items-center gap-2 text-xs text-muted">
                  Sort
                  <Select
                    size="sm"
                    value={filters.sort}
                    onChange={(e) => {
                      set({ sort: e.target.value as SetFilters["sort"] });
                    }}
                    className="w-40 min-w-0"
                  >
                    {(Object.keys(SORT_LABEL) as Array<SetFilters["sort"]>).map((m) => (
                      <option key={m} value={m}>
                        {SORT_LABEL[m]}
                      </option>
                    ))}
                  </Select>
                </label>
              }
            />
            <Pagination
              page={pager.page}
              pageCount={pager.pageCount}
              onPageChange={pager.setPage}
              summary={`${fmt(withParts)} with parts · ${fmt(total)} total · ${fmt(rows.length)} shown`}
              compact
            />
          </div>

          <div ref={scroller} className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4 lg:p-6">
            {isPending ? (
              <ul aria-busy="true" className={CARD_GRID} style={cardGridStyle(17, cardScale)}>
                {Array.from({ length: 6 }, (_, i) => (
                  <li key={i}>
                    <Card padding="sm">
                      <Skeleton lines={6} />
                    </Card>
                  </li>
                ))}
              </ul>
            ) : rows.length === 0 ? (
              <EmptyState icon={PackageOpen} title="No sets match." description="Change the search or the filters, or own some prime parts first." />
            ) : (
              <ul className={CARD_GRID} style={cardGridStyle(17, cardScale)}>
                {rows.slice(pager.start, pager.end).map(({ set: s, summary, value, reason }) => (
                  <SetCard key={s.name} set={s} summary={summary} value={value} note={reason} ctx={ctx} building={building(s)} baseUrl={baseUrl} />
                ))}
              </ul>
            )}
          </div>
        </div>
      </div>
    </ItemImagesContext>
  );
}
