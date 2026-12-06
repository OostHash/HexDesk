import { ChevronDown, CircleCheckBig, Database, RefreshCw, SlidersHorizontal } from "lucide-react";
import { useMemo, useState, type ReactNode } from "react";
import { useImageBaseUrl, useSyndicateStores } from "../../api/catalog";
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
  standingRows,
  standingSummary,
  STORE_TAB_GROUPS,
  SYNDICATE_GROUPS,
  SYNDICATE_META,
  syndicateGroup,
  syndicatePresetCodec,
  type StoreStanding,
  type StoreTab,
  type SyndicateFilters,
  type SyndicateItem,
  type SyndicateStore,
  type TierGroup,
} from "../../domain/completionist";
import { percent } from "../../domain/foundry";
import { cardSubline, itemRows, limitRows, rankRows } from "../../domain/items";
import { priceOf } from "../../domain/market";
import { CARD_GRID, cardGridStyle, useCardScale } from "../../patterns/CardScale";
import { InventorySidebar } from "../../patterns/InventorySidebar";
import { ItemImagesContext } from "../../patterns/ItemImage";
import { pageAfterResize, usePage, usePageSize, useScrollTopOn } from "../../patterns/PageSize";
import { PresetBar } from "../../patterns/PresetBar";
import { useShowImages, ViewControls } from "../../patterns/ViewControls";
import { Button } from "../../primitives/actions";
import { cn } from "../../primitives/cn";
import { Alert, Chip, EmptyState, ProgressBar, Skeleton, domainTone } from "../../primitives/display";
import { SearchInput } from "../../primitives/forms";
import { Pagination } from "../../primitives/navigation";
import { Popover } from "../../primitives/overlay";
import { openItemInfo } from "../../state/itemInfo";
import { openItemWindow } from "../../state/itemWindow";
import { ItemCard, type ItemCardProps } from "./ItemCard";
import { StoreBadges } from "./StoreBadges";

type DomainColorName = Parameters<typeof domainTone>[0];
/** SYNDICATE_META.tone names are checked against theme/domain.ts by a test. */
const toneOf = (name: string) => domainTone((SYNDICATE_META[name]?.tone ?? "syndicate-conclave") as DomainColorName);

/** The item a store card is about: what a blueprint builds, else the item itself. */
const subjectOf = (item: SyndicateItem) => item.result_unique ?? item.unique_name;

const TAB: Readonly<Record<StoreTab, { label: string; codec: typeof syndicatePresetCodec; rankLabel: string; allRanks: string }>> = {
  syndicates: { label: "Syndicates", codec: syndicatePresetCodec, rankLabel: "Rank", allRanks: "All ranks" },
  labs: { label: "Labs", codec: labPresetCodec, rankLabel: "Category", allRanks: "All categories" },
};

type PillOption = { key: string; complete: number; total: number };
const NO_PILLS: readonly PillOption[] = [];
const NO_STORES: readonly SyndicateStore[] = [];
const ALL_STORES = "__all_stores__";
const STORE_GROUP_PREFIX = "__store_group__:";
const storeGroupSelection = (group: string) => `${STORE_GROUP_PREFIX}${group}`;

/** Single-choice filter pills: "All …" plus one pill per option with collected/total. */
function PillGroup(props: {
  label: string;
  allLabel: string;
  options: readonly PillOption[];
  value: string | null;
  onChange: (next: string | null) => void;
  /** Text before the name, e.g. the rank number. */
  prefix?: (key: string) => string | null;
}) {
  const { label, allLabel, options, value, onChange, prefix } = props;
  return (
    <div role="group" aria-label={label} className="flex flex-wrap gap-1">
      <Chip
        active={value === null}
        onActiveChange={() => {
          onChange(null);
        }}
      >
        {allLabel}
      </Chip>
      {options.map((o) => (
        <Chip
          key={o.key}
          active={value === o.key}
          onActiveChange={(on) => {
            onChange(on ? o.key : null);
          }}
        >
          {prefix?.(o.key) && <span className="font-semibold">{prefix(o.key)}</span>}
          {o.key || "General"}
          <span className="text-muted tabular-nums">
            {o.complete}/{o.total}
          </span>
        </Chip>
      ))}
    </div>
  );
}

/** The Filters dropdown of a store tab. Research labs sell for clan research, so only Syndicates filters on standing. */
function StoreFiltersPopover({
  tab,
  filters,
  onChange,
}: {
  tab: StoreTab;
  filters: SyndicateFilters;
  onChange: (patch: Partial<SyndicateFilters>) => void;
}) {
  const withStanding = tab === "syndicates";
  const active = (filters.missingOnly ? 1 : 0) + (withStanding && filters.canBuyOnly ? 1 : 0);
  return (
    <Popover
      label="Filters"
      placement="bottom"
      className="w-64"
      trigger={(props) => (
        <button
          type="button"
          className={cn(
            "inline-flex h-control-sm items-center gap-1 rounded-md border px-2.5 text-xs hover:bg-hover hover:text-text",
            active === 0 ? "border-border text-muted" : "border-accent text-text",
          )}
          {...props}
        >
          <SlidersHorizontal aria-hidden="true" className="size-3" />
          Filters{active > 0 ? ` (${String(active)})` : ""}
          <ChevronDown aria-hidden="true" className="size-3" />
        </button>
      )}
    >
      <div className="flex flex-col gap-1">
        <span className="text-xs font-semibold text-muted">Progress</span>
        <div role="group" aria-label="Progress" className="flex flex-wrap gap-1">
          <Chip
            active={filters.missingOnly}
            onActiveChange={(missingOnly) => {
              onChange({ missingOnly });
            }}
          >
            Missing only
          </Chip>
        </div>
        {withStanding && (
          <>
            <span className="mt-2 text-xs font-semibold text-muted">Standing</span>
            <div role="group" aria-label="Standing" className="flex flex-wrap gap-1">
              <Chip
                active={filters.canBuyOnly}
                onActiveChange={(canBuyOnly) => {
                  onChange({ canBuyOnly });
                }}
              >
                Can buy now
              </Chip>
            </div>
          </>
        )}
      </div>
    </Popover>
  );
}

/** Your rank and standing with the open store, above its cards. */
function StandingLine({ standing }: { standing: StoreStanding | null }) {
  if (!standing) {
    return <p className="text-xs text-muted">Standing not read yet. The memory scan reads it while Warframe runs.</p>;
  }
  const readAt = standing.read_at === null ? null : new Date(standing.read_at);
  return (
    <p className="text-xs text-muted tabular-nums" title={readAt ? `Read ${readAt.toLocaleString()}` : undefined}>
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

/** Syndicates or Labs in Inventory: one store at a time, with what you have of it. */
export function StoresTab({ tab }: { tab: StoreTab }) {
  const stores = useSyndicateStores();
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
  const [filters, setFilters] = useState<SyndicateFilters>(DEFAULT_SYNDICATE_FILTERS);
  const { syndicate: selected, merchant, rank, search, missingOnly } = filters;
  const allSelected = selected === ALL_STORES;
  const selectedGroup = selected?.startsWith(STORE_GROUP_PREFIX) ? selected.slice(STORE_GROUP_PREFIX.length) : null;
  const groupedSelected = selectedGroup !== null;
  const multiStoreView = allSelected || groupedSelected;
  // Labs have no standing, so a Can buy now carried over from Syndicates does not apply.
  const canBuyOnly = tab === "syndicates" && filters.canBuyOnly;
  const set = (patch: Partial<SyndicateFilters>) => {
    setFilters({ ...filters, ...patch });
  };
  const { label, codec, rankLabel, allRanks } = TAB[tab];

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
  // All and category groups show their offers in tab order; one store keeps its pill filters.
  const entries = useMemo(() => {
    return scopedStores.flatMap((store) => {
      const tiers = groupByTier(store, { search, missingOnly, canBuyOnly }).filter(
        (tier) => multiStoreView || ((merchant === null || tier.merchant === merchant) && (rank === null || tier.rank === rank)),
      );
      const rankIndex = (tier: TierGroup) => tier.rankOrder ?? Number.MAX_SAFE_INTEGER;
      return tiers
        .map((tier, index) => ({ tier, index }))
        .sort((a, b) => rankIndex(a.tier) - rankIndex(b.tier) || a.index - b.index)
        .flatMap(({ tier }) => tier.items.map((item) => ({ item, tier, store })));
    });
  }, [multiStoreView, scopedStores, search, missingOnly, canBuyOnly, merchant, rank]);
  const pager = usePage(entries.length, pageSize, filters);
  const scroller = useScrollTopOn(pager.page);
  const pageEntries = entries.slice(pager.start, pager.end);
  useQueuePrices(useMemo(() => pageEntries.flatMap(({ item }) => summaryById.get(subjectOf(item))?.market_slug ?? []), [pageEntries, summaryById]));
  // Pills: merchants (open-world stores only) and ranks, each with collected/total from the backend; ranks follow the picked merchant.
  const merchants = active?.merchants ?? NO_PILLS;
  const merchantRanks = useMemo(() => (active?.ranks ?? []).filter((r) => r.merchant === merchant), [active, merchant]);
  const ranks = useMemo(() => merchantRanks.map((r): PillOption => ({ key: r.rank, complete: r.complete, total: r.total })), [merchantRanks]);

  /**
   * The Inventory card of what a store item is about: a mod looks like it does
   * in Mods & Arcanes, anything else like it does in Items. The store adds its
   * standing price, rank and merchant.
   */
  const cardFor = (item: SyndicateItem, tier: TierGroup, storeName?: string): ItemCardProps => {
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
      rows: limitRows([...standingRows(item), ...details]),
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
        <StoreNav
          tab={tab}
          stores={ordered}
          active={selected ?? active?.name ?? null}
          onSelect={(name) => {
            setFilters({ ...DEFAULT_SYNDICATE_FILTERS, syndicate: name, missingOnly, canBuyOnly: filters.canBuyOnly });
          }}
        />
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3 lg:px-6">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <SearchInput
                label={`Search ${scopeName}`}
                placeholder="Search items…"
                value={search}
                onValueChange={(next) => {
                  set({ search: next });
                }}
                size="sm"
                className="w-64"
              />
              <StoreFiltersPopover tab={tab} filters={filters} onChange={set} />
              <PresetBar model={presets} label={label} />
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
            {!multiStoreView && (merchants.length > 1 || ranks.length > 1) && (
              <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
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
                {ranks.length > 1 && (
                  <PillGroup
                    label={rankLabel}
                    allLabel={allRanks}
                    options={ranks}
                    value={rank}
                    onChange={(next) => {
                      set({ rank: next });
                    }}
                    prefix={(key) => {
                      const n = merchantRanks.find((r) => r.rank === key)?.rank_number ?? null;
                      return n === null ? null : `R${String(n)}`;
                    }}
                  />
                )}
              </div>
            )}
            {!multiStoreView && tab === "syndicates" && active && <StandingLine standing={active.standing} />}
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
                  canBuyOnly
                    ? "Nothing to buy now with your rank and standing."
                    : missingOnly
                      ? "Nothing missing — all items complete!"
                      : search
                        ? "No items match your search."
                        : multiStoreView
                          ? "No items in these stores."
                          : "No items in this store."
                }
              />
            ) : (
              <ul className={CARD_GRID} style={cardGridStyle(11, cardScale)}>
                {pageEntries.map(({ item, tier, store }) => (
                  <ItemCard key={`${store.name}:${item.unique_name}`} {...cardFor(item, tier, multiStoreView ? store.name : undefined)} />
                ))}
              </ul>
            )}
          </div>
        </div>
      </div>
    </ItemImagesContext>
  );
}
