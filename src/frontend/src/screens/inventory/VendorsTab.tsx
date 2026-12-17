import { SHOP_AVAILABILITY_LABEL } from "../../domain/completionist";
import { CircleCheckBig, Database, RefreshCw, RotateCw, Wallet } from "lucide-react";
import { useEffect, useMemo, type ReactNode } from "react";
import { useImageBaseUrl, useVendorStores } from "../../api/catalog";
import { useCreditsStyle } from "../../api/credits";
import { useCrafting } from "../../api/inventory";
import { summariesOf, useCardMeta, useItemSummaries } from "../../api/items";
import { prioritisePrice, useLivePrices, useQueuePrices } from "../../api/market";
import { useFilterPresets } from "../../api/presets";
import { useSaveSettings, useSettings } from "../../api/settings";
import { clearVendorFocus, useVendorFocus } from "../../state/navigation";
import { rankLabel, standingSummary, type StoreStanding } from "../../domain/completionist";
import { categoryProgress } from "../../domain/categories";
import { percent } from "../../domain/foundry";
import { cardSubline, itemRows, limitRows, rankRows } from "../../domain/items";
import { priceOf } from "../../domain/market";
import {
  DEFAULT_VENDOR_FILTERS,
  filterVendorItems,
  orderVendors,
  priceRows,
  sortVendorOffers,
  vendorGroupSelection,
  vendorPlanet,
  vendorPresetCodec,
  vendorSelectionGroup,
  VENDOR_SORTS,
  vendorItemSearchMatch,
  visitSummary,
  type VendorFilters,
  type VendorItem,
  type VendorSort,
  type VendorStore,
  type VendorVisit,
} from "../../domain/vendors";
import { CARD_GRID, cardGridStyle, useCardScale } from "../../patterns/CardScale";
import { CategoryNavigator } from "../../patterns/CategoryNavigator";
import { InventorySidebar, InventorySidebarStack } from "../../patterns/InventorySidebar";
import { ItemImagesContext } from "../../patterns/ItemImage";
import { pageAfterResize, usePage, usePageSize, useScrollTopOn } from "../../patterns/PageSize";
import { PresetBar } from "../../patterns/PresetBar";
import { FilterSearch } from "../../patterns/FilterControls";
import { ToolbarFilters, type ToolbarFilterGroup } from "../../patterns/ToolbarFilters";
import { useShowImages, ViewControls } from "../../patterns/ViewControls";
import { Button } from "../../primitives/actions";
import { cn } from "../../primitives/cn";
import { Alert, Badge, Chip, EmptyState, ProgressBar, Skeleton } from "../../primitives/display";
import { Select } from "../../primitives/forms";
import { Pagination } from "../../primitives/navigation";
import { openItemInfo } from "../../state/itemInfo";
import { openItemWindow } from "../../state/itemWindow";
import { useMinuteNow } from "../../state/useNow";
import { ItemCard, type ItemCardProps } from "./ItemCard";
import { StatusBadge } from "./StatusBadge";
import { RankBadge } from "./StoreBadges";
import { createFilterStore } from "../../state/filterStore";
import { useClock } from "../../api/statistics";
import { formatDayTime } from "../../domain/changelog";

const NO_STORES: readonly VendorStore[] = [];

const SORT_LABEL: Readonly<Record<VendorSort, string>> = {
  default: "Vendor order",
  name: "Name (A–Z)",
  owned: "Owned (most first)",
};

/** The item a vendor card is about: what a blueprint builds, else the item itself. */
const subjectOf = (item: VendorItem) => item.result_unique ?? item.unique_name;

/** The Filters dropdown: Missing only and Can afford. */
function VendorFiltersPopover({
  screen,
  filters,
  onChange,
}: {
  screen: "vendors";
  filters: VendorFilters;
  onChange: (patch: Partial<VendorFilters>) => void;
}) {
  const active = (filters.missingOnly ? 1 : 0) + (filters.affordableOnly ? 1 : 0);
  const groups: ToolbarFilterGroup[] = [
    {
      label: "Progress",
      filters: [
        {
          id: "missing",
          label: "Missing only",
          content: (
            <Chip
              active={filters.missingOnly}
              onActiveChange={(missingOnly) => {
                onChange({ missingOnly });
              }}
            >
              Missing only
            </Chip>
          ),
        },
      ],
    },
    {
      label: "Currency",
      filters: [
        {
          id: "affordable",
          label: "Can afford",
          content: (
            <Chip
              active={filters.affordableOnly}
              onActiveChange={(affordableOnly) => {
                onChange({ affordableOnly });
              }}
            >
              Can afford
            </Chip>
          ),
        },
      ],
    },
  ];
  return <ToolbarFilters screen={screen} active={active} groups={groups} className="w-64" />;
}

/** All offers, selectable planet totals and vendors nested under expandable planets, headed by hub. */
function VendorNav({
  stores,
  selection,
  onSelect,
}: {
  stores: readonly VendorStore[];
  selection: string | null;
  onSelect: (id: string | null) => void;
}) {
  const groups = [...new Set(stores.map(vendorPlanet))];
  const allDone = stores.reduce((sum, store) => sum + store.complete, 0);
  const allTotal = stores.reduce((sum, store) => sum + store.total, 0);
  const selectedVendor = stores.find((s) => s.id === selection);
  const selectedGroup = vendorSelectionGroup(selection);
  const initialGroup = (selectedVendor && vendorPlanet(selectedVendor)) ?? selectedGroup ?? groups[0];

  const treeGroups = groups.map((group) => {
    const inGroup = stores.filter((store) => vendorPlanet(store) === group);
    const done = inGroup.reduce((sum, store) => sum + store.complete, 0);
    const total = inGroup.reduce((sum, store) => sum + store.total, 0);
    const groupSelection = vendorGroupSelection(group);

    return {
      id: group,
      value: groupSelection,
      label: group,
      badge: (
        <span
          className="text-xs text-muted tabular-nums"
          title={`${done.toLocaleString("en-US")} of ${total.toLocaleString("en-US")} offers collected · ${String(inGroup.length)} vendors`}
        >
          {done.toLocaleString("en-US")} / {total.toLocaleString("en-US")}
        </span>
      ),
      selected: selection === groupSelection,
      rows: inGroup.map((store) => ({
        id: store.id,
        label: store.name,
        // Groups without a planet, such as Relays or Events, are their own heading.
        section: store.group === group ? undefined : store.group,
        active: store.id === selection,
        onSelect: () => {
          onSelect(store.id);
        },
        badge: (
          <span className="text-xs text-muted tabular-nums">
            {store.standing && (
              <span
                title={`${store.syndicate ?? ""} rank ${String(store.standing.rank)}${store.standing.rank_title ? `: ${store.standing.rank_title}` : ""}`}
              >
                <span className={cn(store.standing.rank < 0 && "text-danger")}>{rankLabel(store.standing)}</span> ·{" "}
              </span>
            )}
            {store.complete.toLocaleString("en-US")} / {store.total.toLocaleString("en-US")}
          </span>
        ),
      })),
    };
  });

  return (
    <InventorySidebar
      label="Vendors"
      all={{
        id: "all",
        label: "All",
        active: selection === null,
        onSelect: () => {
          onSelect(null);
        },
        badge: (
          <span
            className="text-xs text-muted tabular-nums"
            title={`${allDone.toLocaleString("en-US")} of ${allTotal.toLocaleString("en-US")} vendor offers collected`}
          >
            {allDone.toLocaleString("en-US")} / {allTotal.toLocaleString("en-US")}
          </span>
        ),
      }}
      branches={treeGroups.map((group) => ({
        id: group.id,
        label: group.label,
        badge: group.badge,
        active: group.selected,
        defaultExpanded: group.id === initialGroup,
        rows: group.rows,
        onSelect: () => {
          onSelect(group.value);
        },
      }))}
    />
  );
}

/** What a vendor adds to an item card: the status when the count does not say it, whether you can afford it, and whether it rotates. */
function VendorBadges({ item, vendor }: { item: VendorItem; vendor?: string | undefined }) {
  return (
    <>
      {vendor && <Badge variant="outline">{vendor}</Badge>}
      {(item.status === "blueprint" || item.status === "subsumed") && <StatusBadge status={item.status} />}
      {item.unique_name.startsWith("vendor/wiki/") && <Badge variant="outline">Ownership unverified</Badge>}
      {item.prices.length === 0 && !item.random_price && <Badge variant="outline">Price unverified</Badge>}
      {item.can_afford === true && (
        <Badge tone="success" icon={Wallet} title="You hold enough of every currency it costs, and the rank it needs">
          Can afford
        </Badge>
      )}
      {item.rank_number !== null && item.rank !== null && <RankBadge rankNo={item.rank_number} rank={item.rank} />}
      {item.rotates && (
        <Badge variant="outline" icon={RotateCw} title="Offered only in some rotations">
          Rotates
        </Badge>
      )}
    </>
  );
}

/** Your rank and standing with the syndicate an NPC sells for, above its cards. */
function StandingLine({ syndicate, standing, rankOnly }: { syndicate: string; standing: StoreStanding | null; rankOnly: boolean }) {
  const { clock, locale } = useClock();
  if (!standing) {
    return (
      <p className="text-xs text-muted">
        {syndicate} {rankOnly ? "rank" : "standing"} not read yet. The memory scan reads it while Warframe runs.
      </p>
    );
  }
  const summary = rankOnly ? [`Rank ${String(standing.rank)}`, standing.rank_title].filter(Boolean).join(" · ") : standingSummary(standing);
  return (
    <p
      className="text-xs text-muted tabular-nums"
      title={standing.read_at === null ? undefined : `Read ${formatDayTime(standing.read_at, clock, locale)}`}
    >
      {syndicate} · <span className="font-semibold text-text">{summary}</span>
    </p>
  );
}

/** Where a rotating trader is or will be, above its cards; follows the clock so arrival and departure show without a refresh. */
function VisitLine({ visit, permanent }: { visit: VendorVisit; permanent: boolean }) {
  const { clock, locale } = useClock();
  const when = (ms: number) => formatDayTime(ms, clock, locale);
  return <p className="text-xs text-muted">{visitSummary(visit, useMinuteNow(), when, permanent)}</p>;
}

const filterStore = createFilterStore<VendorFilters>(DEFAULT_VENDOR_FILTERS);

/** Vendors in Inventory: one vendor at a time, with what you have of what it sells. */
export function VendorsTab() {
  const stores = useVendorStores();
  const { name: creditsName } = useCreditsStyle();
  const summaries = useItemSummaries();
  const cardMeta = useCardMeta();
  const { prices } = useLivePrices();
  const crafting = useCrafting();
  const baseUrl = useImageBaseUrl();
  const { data: settings } = useSettings();
  const saveSettings = useSaveSettings();
  const favoriteList = settings?.favorites;
  const favorites = useMemo(() => new Set(Array.isArray(favoriteList) ? (favoriteList as string[]) : []), [favoriteList]);
  const toggleFavorite = (id: string) => {
    const next = favorites.has(id) ? [...favorites].filter((f) => f !== id) : [...favorites, id];
    saveSettings.mutate({ favorites: next });
  };
  const [cardScale, setCardScale] = useCardScale("vendors");
  const [pageSize, setPageSize] = usePageSize("vendors");
  const [showImages, setShowImages] = useShowImages("vendors");
  const [filters, setFilters] = filterStore.useFilters();
  // Another screen asked for a vendor, such as the Nightwave shop from Timers.
  const focus = useVendorFocus();
  useEffect(() => {
    if (focus === null) return;
    // The other filters could hide what this vendor sells.
    setFilters({ ...DEFAULT_VENDOR_FILTERS, vendor: focus });
    clearVendorFocus();
  }, [focus, setFilters]);
  const { vendor: selected, category, search, sort, missingOnly, affordableOnly } = filters;
  const set = (patch: Partial<VendorFilters>) => {
    setFilters((previous) => ({ ...previous, ...patch }));
  };

  const summaryById = useMemo(() => new Map(summariesOf(summaries.data).map((i) => [i.unique_name, i])), [summaries.data]);
  const building = useMemo(() => new Set(crafting.map((c) => c.unique_name)), [crafting]);
  const ordered = useMemo(() => orderVendors(stores.data ?? NO_STORES), [stores.data]);
  const active = ordered.find((s) => s.id === selected);
  const groups = useMemo(() => [...new Set(ordered.map(vendorPlanet))], [ordered]);
  const requestedGroup = vendorSelectionGroup(selected);
  const activeGroup = requestedGroup && groups.includes(requestedGroup) ? requestedGroup : null;
  const visibleSelection = active?.id ?? (activeGroup ? vendorGroupSelection(activeGroup) : null);
  const scopeStores = useMemo(
    () => (active ? [active] : activeGroup ? ordered.filter((store) => vendorPlanet(store) === activeGroup) : ordered),
    [active, activeGroup, ordered],
  );
  const scopeLabel = active?.name ?? activeGroup ?? "All";
  const scopeComplete = scopeStores.reduce((sum, store) => sum + store.complete, 0);
  const scopeTotal = scopeStores.reduce((sum, store) => sum + store.total, 0);
  // Clearing a preset keeps the current vendor/group scope.
  const presets = useFilterPresets(vendorPresetCodec, filters, setFilters, { ...DEFAULT_VENDOR_FILTERS, vendor: selected });
  const categories = useMemo(() => categoryProgress(scopeStores.flatMap((store) => store.items)), [scopeStores]);
  const entries = useMemo(() => {
    const offers = scopeStores.flatMap((store) =>
      filterVendorItems(store, { category, search, missingOnly, affordableOnly }).map((item) => ({ store, item })),
    );
    return sortVendorOffers(offers, sort, (item) => summaryById.get(subjectOf(item))?.owned ?? (item.result_unique ? item.result_owned : item.owned));
  }, [scopeStores, category, search, missingOnly, affordableOnly, sort, summaryById]);
  const pager = usePage(entries.length, pageSize, filters);
  const scroller = useScrollTopOn(pager.page);
  const pageEntries = entries.slice(pager.start, pager.end);
  useQueuePrices(useMemo(() => pageEntries.flatMap(({ item }) => summaryById.get(subjectOf(item))?.market_slug ?? []), [pageEntries, summaryById]));

  /**
   * The Inventory card of what a vendor item is about: a mod looks like it
   * does in Mods & Arcanes, anything else like it does in Items. The vendor
   * adds its price.
   */
  const cardFor = (item: VendorItem, vendor: string | undefined): ItemCardProps => {
    const subject = subjectOf(item);
    const summary = summaryById.get(subject);
    const meta = cardMeta[subject];
    const owned = summary?.owned ?? (item.result_unique ? item.result_owned : item.owned);
    const slug = summary?.market_slug ?? null;
    const name = summary?.name ?? item.name;
    const category = summary?.category ?? item.category;
    const details = summary ? (summary.mod_info ? rankRows(summary.copies?.by_rank, meta?.max_rank) : itemRows(summary, building.has(subject))) : [];
    return {
      name: item.name,
      icon: subject,
      baseUrl,
      subline: cardSubline(category, meta),
      note: vendorItemSearchMatch(item, search).reason,
      rarity: meta?.rarity,
      count: owned === 0 ? "—" : owned.toLocaleString("en-US"),
      countLabel: owned === 0 ? "Not owned" : `${owned.toLocaleString("en-US")} owned`,
      missing: item.status === "none",
      plat: priceOf(prices, slug) ?? summary?.plat ?? null,
      ducats: summary?.ducats ?? null,
      onOpenMarket: slug
        ? () => {
            prioritisePrice(slug);
            openItemWindow({ slug, name, rank: null });
          }
        : undefined,
      // Items the catalogue does not know have no item window to open.
      onOpen: summary
        ? () => {
            openItemInfo({ uniqueName: subject, name, category });
          }
        : undefined,
      favorite: favorites.has(subject),
      onToggleFavorite: () => {
        toggleFavorite(subject);
      },
      badges: <VendorBadges item={item} vendor={vendor} />,
      rows: limitRows([...priceRows(item, creditsName), ...details]),
    };
  };

  const padded = (node: ReactNode) => <div className="p-4 lg:p-6">{node}</div>;

  if (stores.isPending) return padded(<Skeleton lines={6} />);
  if (stores.isError) {
    return padded(
      <Alert
        tone="danger"
        title="Could not load vendor data"
        action={
          <Button size="sm" leadingIcon={RefreshCw} onClick={() => void stores.refetch()}>
            Retry
          </Button>
        }
      >
        {String(stores.error)}
      </Alert>,
    );
  }
  if (ordered.length === 0) {
    return padded(<EmptyState icon={Database} title="No vendor data yet" description="Refresh the item database from Settings." />);
  }

  const pct = percent({ done: scopeComplete, total: scopeTotal });
  const scopeHeading = active ? active.name : activeGroup ? `${activeGroup} offers` : "All vendor offers";

  return (
    <ItemImagesContext value={showImages}>
      <div className="flex min-h-0 flex-1">
        <InventorySidebarStack screen="vendors">
          <VendorNav
            stores={ordered}
            selection={visibleSelection}
            onSelect={(id) => {
              setFilters({ ...DEFAULT_VENDOR_FILTERS, vendor: id, sort, missingOnly, affordableOnly });
            }}
          />
          <CategoryNavigator
            options={categories}
            value={category}
            onChange={(next) => {
              set({ category: next });
            }}
          />
        </InventorySidebarStack>
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3 lg:px-6">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <FilterSearch
                clear={presets.clear}
                label={`Search ${scopeLabel === "All" ? "all vendor offers" : scopeLabel}`}
                placeholder="Search vendor offers…"
                value={search}
                onValueChange={(next) => {
                  set({ search: next });
                }}
                size="sm"
                className="w-64"
              />
              <VendorFiltersPopover screen="vendors" filters={filters} onChange={set} />
              <ViewControls
                screen="vendors"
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
              label="Vendors"
              sort={
                <label className="flex min-w-0 items-center gap-2 text-xs text-muted">
                  Sort
                  <Select
                    size="sm"
                    value={sort}
                    onChange={(event) => {
                      set({ sort: event.target.value as VendorSort });
                    }}
                    className="w-52 min-w-0"
                  >
                    {VENDOR_SORTS.map((option) => (
                      <option key={option} value={option}>
                        {SORT_LABEL[option]}
                      </option>
                    ))}
                  </Select>
                </label>
              }
            />
            {active && (
              <p className="text-xs text-muted">
                {[
                  active.npc && !active.name.startsWith(active.npc) ? active.npc : null,
                  active.location ?? "Location unverified",
                  ...(active.availability ? [SHOP_AVAILABILITY_LABEL[active.availability]] : []),
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </p>
            )}
            {active?.visit && <VisitLine visit={active.visit} permanent={active.availability === "permanent"} />}
            {active?.syndicate &&
              (active.items.some((item) => item.prices.some((price) => price.currency.startsWith("/_standing/"))) ? (
                <StandingLine syndicate={active.syndicate} standing={active.standing} rankOnly={false} />
              ) : active.id === "chipper" || active.id === "nightcap" ? (
                <StandingLine syndicate={active.syndicate} standing={active.standing} rankOnly />
              ) : (
                <p className="text-xs text-muted">{active.syndicate}</p>
              ))}
            <ProgressBar
              name={`${scopeHeading} progress`}
              value={scopeComplete}
              max={scopeTotal}
              label={`${String(scopeComplete)} / ${String(scopeTotal)} offers collected · ${String(pct)}%`}
            />
            <Pagination
              page={pager.page}
              pageCount={pager.pageCount}
              onPageChange={pager.setPage}
              summary={`${String(entries.length)} offers shown`}
              compact
            />
          </div>
          <div
            ref={scroller}
            role="region"
            aria-label={`${scopeHeading} items`}
            // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- a scrollable region is operable (axe scrollable-region-focusable)
            tabIndex={0}
            className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4 lg:p-6"
          >
            {entries.length === 0 ? (
              <EmptyState
                icon={CircleCheckBig}
                title={
                  active?.stock_unverified && active.items.length === 0
                    ? "No verified offers available for this shop."
                    : affordableOnly && !scopeStores.some((store) => store.items.some((item) => item.can_afford === true))
                      ? "Nothing you can afford with your currencies, rank and standing."
                      : missingOnly && scopeTotal > 0 && scopeComplete === scopeTotal
                        ? "Nothing missing — all items complete!"
                        : scopeTotal > 0
                          ? "No items match the search and filters."
                          : "No offers in this selection."
                }
              />
            ) : (
              <ul className={CARD_GRID} style={cardGridStyle(11, cardScale)}>
                {pageEntries.map(({ item, store }) => (
                  // An NPC can sell one item both for standing and for another currency.
                  <ItemCard
                    key={JSON.stringify([
                      store.id,
                      item.unique_name,
                      item.quantity,
                      item.rank_number,
                      item.prices.map(({ currency, min, max }) => [currency, min, max]),
                      item.random_price,
                    ])}
                    {...cardFor(item, active ? undefined : store.name)}
                  />
                ))}
              </ul>
            )}
          </div>
        </div>
      </div>
    </ItemImagesContext>
  );
}
