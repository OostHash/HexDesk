import { CircleCheckBig, Database, RefreshCw } from "lucide-react";
import { useMemo, type ReactNode } from "react";
import { useImageBaseUrl, useSyndicateStores } from "../../api/catalog";
import { useCreditsStyle } from "../../api/credits";
import { useCrafting } from "../../api/inventory";
import { summariesOf, useCardMeta, useItemSummaries } from "../../api/items";
import { prioritisePrice, useLivePrices, useQueuePrices } from "../../api/market";
import { useFilterPresets } from "../../api/presets";
import { useSaveSettings, useSettings } from "../../api/settings";
import {
  DEFAULT_SYNDICATE_FILTERS,
  groupByTier,
  itemStatus,
  labPresetCodec,
  rankLabel,
  sortStoreOffers,
  standingRows,
  standingSummary,
  storeItemSearchMatch,
  STORE_TAB_GROUPS,
  SHOP_AVAILABILITY_LABEL,
  SYNDICATE_GROUPS,
  SYNDICATE_META,
  SYNDICATE_SORTS,
  syndicateGroup,
  syndicatePresetCodec,
  type StoreStanding,
  type StoreTab,
  type SyndicateFilters,
  type SyndicateItem,
  type SyndicateSort,
  type SyndicateStore,
  type TierGroup,
} from "../../domain/completionist";
import { categoryProgress } from "../../domain/categories";
import { percent } from "../../domain/foundry";
import { cardSubline, itemRows, limitRows, rankRows } from "../../domain/items";
import { priceOf } from "../../domain/market";
import { CARD_GRID, cardGridStyle, useCardScale } from "../../patterns/CardScale";
import { CategoryNavigator } from "../../patterns/CategoryNavigator";
import { FilterSearch, BooleanConceptPair } from "../../patterns/FilterControls";
import { InventorySidebar, InventorySidebarStack } from "../../patterns/InventorySidebar";
import { ItemImagesContext } from "../../patterns/ItemImage";
import { pageAfterResize, usePage, usePageSize, useScrollTopOn } from "../../patterns/PageSize";
import { PillGroup, type PillOption } from "../../patterns/PillGroup";
import { PresetBar } from "../../patterns/PresetBar";
import { RankFilter } from "../../patterns/RankFilter";
import { useShowImages, ViewControls } from "../../patterns/ViewControls";
import { Button } from "../../primitives/actions";
import { cn } from "../../primitives/cn";
import { Alert, Chip, EmptyState, ProgressBar, Skeleton, domainTone } from "../../primitives/display";
import { Select } from "../../primitives/forms";
import { Pagination } from "../../primitives/navigation";
import { openItemInfo } from "../../state/itemInfo";
import { openItemWindow } from "../../state/itemWindow";
import { ToolbarFilters, type ToolbarFilterGroup } from "../../patterns/ToolbarFilters";
import { ItemCard, type ItemCardProps } from "./ItemCard";
import { StoreBadges } from "./StoreBadges";
import { createFilterStore } from "../../state/filterStore";
import { useClock } from "../../api/statistics";
import { formatDayTime } from "../../domain/changelog";

type DomainColorName = Parameters<typeof domainTone>[0];
/** SYNDICATE_META.tone names are checked against theme/domain.ts by a test. */
const toneOf = (name: string) => domainTone((SYNDICATE_META[name]?.tone ?? "syndicate-conclave") as DomainColorName);

/** The item a store card is about: what a blueprint builds, else the item itself. */
const subjectOf = (item: SyndicateItem) => item.result_unique ?? item.unique_name;

const TAB: Readonly<Record<StoreTab, { label: string; codec: typeof syndicatePresetCodec }>> = {
  syndicates: { label: "Syndicates", codec: syndicatePresetCodec },
  labs: { label: "Labs", codec: labPresetCodec },
};

const SORT_LABEL: Readonly<Record<SyndicateSort, string>> = {
  default: "Store order",
  name: "Name (A–Z)",
  owned: "Owned (most first)",
  standing: "Standing (low first)",
};
/** Labs sell for clan research, so a standing sort has nothing to compare. */
const LAB_SORTS: readonly SyndicateSort[] = ["default", "name", "owned"];

const NO_PILLS: readonly PillOption[] = [];
const NO_STORES: readonly SyndicateStore[] = [];
const ALL_STORES = "__all_stores__";
const STORE_GROUP_PREFIX = "__store_group__:";
const storeGroupSelection = (group: string) => `${STORE_GROUP_PREFIX}${group}`;

/** The Filters dropdown of a store tab. Research labs sell for clan research, so only Syndicates filters on standing. */
function StoreFiltersPopover({
  tab,
  filters,
  onChange,
  afterFilters,
}: {
  tab: StoreTab;
  filters: SyndicateFilters;
  onChange: (patch: Partial<SyndicateFilters>) => void;
  afterFilters: ReactNode;
}) {
  const withStanding = tab === "syndicates";
  const active =
    Number(filters.owned) +
    Number(filters.notOwned) +
    Number(filters.complete) +
    Number(filters.incomplete) +
    Number(filters.tradeable) +
    Number(filters.notTradeable) +
    Number(withStanding && filters.canBuyOnly);
  const groups: ToolbarFilterGroup[] = [
    {
      label: "Ownership",
      filters: [
        {
          id: "owned",
          label: "Owned",
          content: (
            <BooleanConceptPair
              concept="owned"
              positive={filters.owned}
              negative={filters.notOwned}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { owned: value } : { notOwned: value });
              }}
            />
          ),
        },
        {
          id: "complete",
          label: "Complete",
          content: (
            <BooleanConceptPair
              concept="complete"
              positive={filters.complete}
              negative={filters.incomplete}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { complete: value } : { incomplete: value });
              }}
            />
          ),
        },
        {
          id: "tradeable",
          label: "Tradeable",
          content: (
            <BooleanConceptPair
              concept="tradeable"
              positive={filters.tradeable}
              negative={filters.notTradeable}
              onChange={(polarity, value) => {
                onChange(polarity === "positive" ? { tradeable: value } : { notTradeable: value });
              }}
            />
          ),
        },
      ],
    },
    ...(withStanding
      ? [
          {
            label: "Standing",
            filters: [
              {
                id: "can-buy",
                label: "Can buy now",
                content: (
                  <Chip
                    active={filters.canBuyOnly}
                    onActiveChange={(canBuyOnly) => {
                      onChange({ canBuyOnly });
                    }}
                  >
                    Can buy now
                  </Chip>
                ),
              },
            ],
          },
        ]
      : []),
  ];
  return <ToolbarFilters screen={tab} active={active} groups={groups} afterFilters={afterFilters} className="w-80" />;
}

/** Your rank and standing with the open store, above its cards. */
function StandingLine({ standing }: { standing: StoreStanding | null }) {
  const { clock, locale } = useClock();
  if (!standing) {
    return <p className="text-xs text-muted">Standing not read yet. The memory scan reads it while Warframe runs.</p>;
  }
  return (
    <p
      className="text-xs text-muted tabular-nums"
      title={standing.read_at === null ? undefined : `Read ${formatDayTime(standing.read_at, clock, locale)}`}
    >
      <span className="font-semibold text-text">{standingSummary(standing)}</span>
    </p>
  );
}

/** The store sidebar: the tab's groups with their stores, each with its collected percentage. */
function StoreNav({
  tab,
  stores,
  active,
  onSelect,
}: {
  tab: StoreTab;
  stores: readonly SyndicateStore[];
  active: string | null;
  onSelect: (name: string | null) => void;
}) {
  const groups = STORE_TAB_GROUPS[tab];
  const complete = stores.reduce((sum, store) => sum + store.complete, 0);
  const total = stores.reduce((sum, store) => sum + store.total, 0);
  const grouped = groups.flatMap((group) => {
    const inGroup = stores.filter((store) => syndicateGroup(store.name) === group);
    if (inGroup.length === 0) return [];
    const label = SYNDICATE_GROUPS.find((entry) => entry.id === group)?.label ?? group;
    return [
      {
        id: group,
        label,
        groupId: storeGroupSelection(group),
        complete: inGroup.reduce((sum, store) => sum + store.complete, 0),
        total: inGroup.reduce((sum, store) => sum + store.total, 0),
        rows: inGroup.map((store) => ({
          id: store.name,
          label: store.name,
          active: store.name === active,
          badge: (
            <span className="text-xs text-muted tabular-nums">
              {store.standing && (
                <span title={`Rank ${String(store.standing.rank)}${store.standing.rank_title ? `: ${store.standing.rank_title}` : ""}`}>
                  <span className={cn(store.standing.rank < 0 && "text-danger")}>{rankLabel(store.standing)}</span> ·{" "}
                </span>
              )}
              {percent({ done: store.complete, total: store.total })}%
            </span>
          ),
          onSelect: () => {
            onSelect(store.name);
          },
        })),
      },
    ];
  });
  return (
    <InventorySidebar
      label={TAB[tab].label}
      all={{
        id: "all",
        label: "All",
        active: active === ALL_STORES,
        badge: (
          <span className="text-xs text-muted tabular-nums">
            {complete.toLocaleString("en-US")} / {total.toLocaleString("en-US")}
          </span>
        ),
        onSelect: () => {
          onSelect(ALL_STORES);
        },
      }}
      sections={tab === "labs" ? grouped.map(({ id, rows }) => ({ id, rows })) : []}
      branches={
        tab === "syndicates"
          ? grouped.map((group) => ({
              id: group.id,
              label: group.label,
              active: active === group.groupId,
              defaultExpanded: true,
              badge: (
                <span className="text-xs text-muted tabular-nums">
                  {group.complete.toLocaleString("en-US")} / {group.total.toLocaleString("en-US")}
                </span>
              ),
              onSelect: () => {
                onSelect(group.groupId);
              },
              rows: group.rows,
            }))
          : []
      }
    />
  );
}

const filterStores: Readonly<Record<StoreTab, ReturnType<typeof createFilterStore<SyndicateFilters>>>> = {
  syndicates: createFilterStore(DEFAULT_SYNDICATE_FILTERS),
  labs: createFilterStore(DEFAULT_SYNDICATE_FILTERS),
};

/** Syndicates or Labs in Inventory: one store at a time, with what you have of it. */
export function StoresTab({ tab }: { tab: StoreTab }) {
  const stores = useSyndicateStores();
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
  const [cardScale, setCardScale] = useCardScale(tab);
  const [pageSize, setPageSize] = usePageSize(tab);
  const [showImages, setShowImages] = useShowImages(tab);
  const [filters, setFilters] = filterStores[tab].useFilters();
  const { syndicate: selected, merchant, rank, search } = filters;
  const allSelected = selected === ALL_STORES;
  const selectedGroup = selected?.startsWith(STORE_GROUP_PREFIX) ? selected.slice(STORE_GROUP_PREFIX.length) : null;
  const groupedSelected = selectedGroup !== null;
  const multiStoreView = allSelected || groupedSelected;
  // Labs have no standing, so a Can buy now from a preset does not apply.
  const canBuyOnly = tab === "syndicates" && filters.canBuyOnly;
  const set = (patch: Partial<SyndicateFilters>) => {
    setFilters((previous) => ({ ...previous, ...patch }));
  };
  const { label, codec } = TAB[tab];
  const sorts = tab === "syndicates" ? SYNDICATE_SORTS : LAB_SORTS;
  const sort = sorts.includes(filters.sort) ? filters.sort : "default";

  const summaryById = useMemo(() => new Map(summariesOf(summaries.data).map((i) => [i.unique_name, i])), [summaries.data]);
  const building = useMemo(() => new Set(crafting.map((c) => c.unique_name)), [crafting]);
  const inTab = useMemo(() => {
    const groups = STORE_TAB_GROUPS[tab];
    return (stores.data ?? NO_STORES).filter((s) => groups.includes(syndicateGroup(s.name)));
  }, [stores.data, tab]);
  // The sidebar order: group by group, stores in the backend's order within each.
  const ordered = useMemo(() => STORE_TAB_GROUPS[tab].flatMap((group) => inTab.filter((s) => syndicateGroup(s.name) === group)), [inTab, tab]);
  const active = multiStoreView ? undefined : (ordered.find((s) => s.name === selected) ?? ordered[0]);
  const scopedStores = useMemo(
    () => (allSelected ? ordered : selectedGroup ? ordered.filter((store) => syndicateGroup(store.name) === selectedGroup) : active ? [active] : []),
    [allSelected, ordered, selectedGroup, active],
  );
  // Clearing keeps the open store: only its filters go back.
  const presets = useFilterPresets(codec, filters, setFilters, { ...DEFAULT_SYNDICATE_FILTERS, syndicate: selected });
  // Merchants and standing ranks belong to one store; lab categories also apply across labs.
  const entries = useMemo(() => {
    const offers = scopedStores.flatMap((store) => {
      const tiers = groupByTier(store, {
        search,
        owned: filters.owned,
        notOwned: filters.notOwned,
        complete: filters.complete,
        incomplete: filters.incomplete,
        tradeable: filters.tradeable,
        notTradeable: filters.notTradeable,
        category: filters.category,
        canBuyOnly,
        tradeableOf: (item) => summaryById.get(subjectOf(item))?.tradeable ?? null,
      }).filter((tier) => {
        if (tab === "labs") return rank === null || tier.rank === rank;
        return multiStoreView || ((merchant === null || tier.merchant === merchant) && (rank === null || tier.rank === rank));
      });
      const rankIndex = (tier: TierGroup) => tier.rankOrder ?? Number.MAX_SAFE_INTEGER;
      return tiers
        .map((tier, index) => ({ tier, index }))
        .sort((a, b) => rankIndex(a.tier) - rankIndex(b.tier) || a.index - b.index)
        .flatMap(({ tier }) => tier.items.map((item) => ({ item, tier, store, reason: storeItemSearchMatch(store.name, item, search).reason })));
    });
    return sortStoreOffers(offers, sort, (item) => summaryById.get(subjectOf(item))?.owned ?? (item.result_unique ? item.result_owned : item.owned));
  }, [multiStoreView, scopedStores, search, filters, canBuyOnly, merchant, rank, summaryById, sort, tab]);
  const pager = usePage(entries.length, pageSize, filters);
  const scroller = useScrollTopOn(pager.page);
  const pageEntries = entries.slice(pager.start, pager.end);
  useQueuePrices(useMemo(() => pageEntries.flatMap(({ item }) => summaryById.get(subjectOf(item))?.market_slug ?? []), [pageEntries, summaryById]));
  const merchants = active?.merchants ?? NO_PILLS;
  const ranks = (active?.ranks ?? []).filter((entry) => entry.merchant === merchant);
  const categories = useMemo(
    () =>
      categoryProgress(
        scopedStores.flatMap((store) => (tab === "labs" ? store.items.map((item) => ({ category: item.rank, status: item.status })) : store.items)),
      ),
    [scopedStores, tab],
  );

  /**
   * The Inventory card of what a store item is about: a mod looks like it does
   * in Mods & Arcanes, anything else like it does in Items. The store adds its
   * standing price, rank and merchant.
   */
  const cardFor = (item: SyndicateItem, tier: TierGroup, reason: string | null, storeName?: string): ItemCardProps => {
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
      note: reason,
      rarity: meta?.rarity,
      count: owned === 0 ? "—" : owned.toLocaleString("en-US"),
      countLabel: owned === 0 ? "Not owned" : `${owned.toLocaleString("en-US")} owned`,
      missing: itemStatus(item) === "none",
      plat: priceOf(prices, slug) ?? summary?.plat ?? null,
      ducats: summary?.ducats ?? item.ducats ?? null,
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
      badges: (
        <StoreBadges
          status={itemStatus(item)}
          merchant={tier.merchant}
          rank={tier.rank}
          rankNo={tier.rankNumber}
          canBuy={item.can_buy}
          storeName={storeName}
        />
      ),
      rows: limitRows([...standingRows(item, creditsName), ...details]),
    };
  };

  const padded = (node: ReactNode) => <div className="p-4 lg:p-6">{node}</div>;

  if (stores.isPending) return padded(<Skeleton lines={6} />);
  if (stores.isError) {
    return padded(
      <Alert
        tone="danger"
        title="Could not load store data"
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
  if (!active && (!multiStoreView || scopedStores.length === 0)) {
    return padded(
      stores.data.length === 0 ? (
        <EmptyState icon={Database} title="No data yet" description="Refresh the item database from Settings." />
      ) : (
        <EmptyState
          icon={Database}
          title={`No ${label.toLowerCase()} yet`}
          description="Other stores have data. Refresh the item database from Settings to load all stores."
        />
      ),
    );
  }

  const scopeComplete = scopedStores.reduce((sum, store) => sum + store.complete, 0);
  const scopeTotal = scopedStores.reduce((sum, store) => sum + store.total, 0);
  const groupName = selectedGroup ? (SYNDICATE_GROUPS.find((group) => group.id === selectedGroup)?.label ?? selectedGroup) : null;
  const scopeName = active?.name ?? groupName ?? `All ${label.toLowerCase()}`;
  const pct = percent({ done: scopeComplete, total: scopeTotal });

  return (
    <ItemImagesContext value={showImages}>
      <div className="flex min-h-0 flex-1">
        <InventorySidebarStack screen={tab}>
          <StoreNav
            tab={tab}
            stores={ordered}
            active={selected ?? active?.name ?? null}
            onSelect={(name) => {
              setFilters((previous) => ({ ...previous, syndicate: name, merchant: null, rank: null, category: null, search: "" }));
            }}
          />
          <CategoryNavigator
            options={categories}
            value={tab === "labs" ? rank : filters.category}
            onChange={(next) => {
              set(tab === "labs" ? { rank: next, category: null } : { category: next });
            }}
          />
        </InventorySidebarStack>
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3 lg:px-6">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <FilterSearch
                clear={presets.clear}
                label={`Search ${scopeName}`}
                placeholder="Search items…"
                value={search}
                onValueChange={(next) => {
                  set({ search: next });
                }}
                size="sm"
                className="w-64"
              />
              <StoreFiltersPopover
                tab={tab}
                filters={filters}
                onChange={set}
                afterFilters={
                  tab === "syndicates" &&
                  active &&
                  (ranks.length > 1 || rank !== null) && (
                    <RankFilter
                      options={ranks.map((entry) => {
                        const name = entry.rank || "General";
                        const prefix = entry.rank_number === null ? "" : `R${String(entry.rank_number)} `;
                        return {
                          value: entry.rank,
                          label: `${prefix}${name}`,
                          shortLabel: prefix.trim() || name,
                          detail: `${String(entry.complete)} / ${String(entry.total)}`,
                        };
                      })}
                      selected={rank === null ? [] : [rank]}
                      onSelect={(next) => {
                        set({ rank: next === rank ? null : next });
                      }}
                      onClear={() => {
                        set({ rank: null });
                      }}
                    />
                  )
                }
              />
              <ViewControls
                screen={tab}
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
              label={label}
              sort={
                <label className="flex min-w-0 items-center gap-2 text-xs text-muted">
                  Sort
                  <Select
                    size="sm"
                    value={sort}
                    onChange={(event) => {
                      set({ sort: event.target.value as SyndicateSort });
                    }}
                    className="w-52 min-w-0"
                  >
                    {sorts.map((option) => (
                      <option key={option} value={option}>
                        {SORT_LABEL[option]}
                      </option>
                    ))}
                  </Select>
                </label>
              }
            />
            {merchants.length > 1 && (
              <PillGroup
                label="Merchant"
                allLabel="All merchants"
                options={merchants}
                value={merchant}
                onChange={(next) => {
                  set({ merchant: next, rank: null });
                }}
              />
            )}
            {!multiStoreView && tab === "syndicates" && active && (
              <>
                <p className="text-xs text-muted">
                  {[
                    active.npc === active.name ? null : active.npc,
                    active.location ?? "Location unverified",
                    active.availability && SHOP_AVAILABILITY_LABEL[active.availability],
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </p>
                <StandingLine standing={active.standing} />
              </>
            )}
            <ProgressBar
              name={`${scopeName} progress`}
              value={scopeComplete}
              max={scopeTotal}
              label={`${scopeName} · ${String(scopeComplete)} / ${String(scopeTotal)} collected · ${String(pct)}%`}
              tone="domain"
              {...(active ? { style: toneOf(active.name) } : {})}
            />
            <Pagination
              page={pager.page}
              pageCount={pager.pageCount}
              onPageChange={pager.setPage}
              summary={`${String(entries.length)} shown`}
              compact
            />
          </div>
          <div
            ref={scroller}
            role="region"
            aria-label={`${scopeName} items`}
            // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- a scrollable region is operable (axe scrollable-region-focusable)
            tabIndex={0}
            className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4 lg:p-6"
          >
            {entries.length === 0 ? (
              <EmptyState
                icon={CircleCheckBig}
                title={
                  canBuyOnly && !scopedStores.some((store) => store.items.some((item) => item.can_buy === true))
                    ? "Nothing to buy now with your rank and standing."
                    : filters.incomplete && scopeComplete === scopeTotal
                      ? "Nothing incomplete — all items complete!"
                      : scopeTotal > 0
                        ? "No items match the search and filters."
                        : multiStoreView
                          ? "No items in these stores."
                          : "No items in this store."
                }
              />
            ) : (
              <ul className={CARD_GRID} style={cardGridStyle(11, cardScale)}>
                {pageEntries.map(({ item, tier, store, reason }) => (
                  <ItemCard
                    key={JSON.stringify([store.name, item.unique_name, item.tier, item.standing, item.credits])}
                    {...cardFor(item, tier, reason, multiStoreView ? store.name : undefined)}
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
