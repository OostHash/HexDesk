import { ChevronDown, ChevronRight, CircleCheckBig, Database, RefreshCw, RotateCw, SlidersHorizontal, Wallet } from "lucide-react";
import { useId, useMemo, useState, type ReactNode } from "react";
import { useImageBaseUrl, useVendorStores } from "../../api/catalog";
import { useCrafting } from "../../api/inventory";
import { summariesOf, useCardMeta, useItemSummaries } from "../../api/items";
import { prioritisePrice, useLivePrices, useQueuePrices } from "../../api/market";
import { useFilterPresets } from "../../api/presets";
import { useSaveSettings, useSettings } from "../../api/settings";
import { rankLabel, standingSummary, type StoreStanding } from "../../domain/completionist";
import { percent } from "../../domain/foundry";
import { cardSubline, itemRows, limitRows, rankRows } from "../../domain/items";
import { priceOf } from "../../domain/market";
import {
  DEFAULT_VENDOR_FILTERS,
  filterVendorItems,
  orderVendors,
  priceRows,
  vendorPresetCodec,
  visitSummary,
  type VendorFilters,
  type VendorItem,
  type VendorStore,
  type VendorVisit,
} from "../../domain/vendors";
import { CARD_GRID, cardGridStyle, useCardScale } from "../../patterns/CardScale";
import { ItemImagesContext } from "../../patterns/ItemImage";
import { pageAfterResize, usePage, usePageSize, useScrollTopOn } from "../../patterns/PageSize";
import { PresetBar } from "../../patterns/PresetBar";
import { useShowImages, ViewControls } from "../../patterns/ViewControls";
import { Button } from "../../primitives/actions";
import { cn } from "../../primitives/cn";
import { Alert, Badge, Chip, EmptyState, ProgressBar, Skeleton } from "../../primitives/display";
import { SearchInput } from "../../primitives/forms";
import { Pagination, SidebarItem } from "../../primitives/navigation";
import { Popover } from "../../primitives/overlay";
import { openItemInfo } from "../../state/itemInfo";
import { openItemWindow } from "../../state/itemWindow";
import { useMinuteNow } from "../../state/useNow";
import { ItemCard, type ItemCardProps } from "./ItemCard";
import { StatusBadge } from "./StatusBadge";
import { RankBadge } from "./StoreBadges";

const NO_STORES: readonly VendorStore[] = [];

/** The item a vendor card is about: what a blueprint builds, else the item itself. */
const subjectOf = (item: VendorItem) => item.result_unique ?? item.unique_name;

/** The Filters dropdown: Missing only and Can afford. */
function VendorFiltersPopover({ filters, onChange }: { filters: VendorFilters; onChange: (patch: Partial<VendorFilters>) => void }) {
  const active = (filters.missingOnly ? 1 : 0) + (filters.affordableOnly ? 1 : 0);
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
        <span className="mt-2 text-xs font-semibold text-muted">Currency</span>
        <div role="group" aria-label="Currency" className="flex flex-wrap gap-1">
          <Chip
            active={filters.affordableOnly}
            onActiveChange={(affordableOnly) => {
              onChange({ affordableOnly });
            }}
          >
            Can afford
          </Chip>
        </div>
      </div>
    </Popover>
  );
}

/**
 * The vendor sidebar: the groups with their vendors, each with its collected
 * percentage. Groups fold, so the list stays short; the open vendor's group
 * opens by itself.
 */
function VendorNav({ stores, active, onSelect }: { stores: readonly VendorStore[]; active: VendorStore; onSelect: (id: string) => void }) {
  const id = useId();
  const groups = [...new Set(stores.map((s) => s.group))];
  const [open, setOpen] = useState<ReadonlySet<string>>(() => new Set([active.group]));
  // A vendor opened from a preset can be in a folded group: open it with it.
  const [seenGroup, setSeenGroup] = useState(active.group);
  if (seenGroup !== active.group) {
    setSeenGroup(active.group);
    if (!open.has(active.group)) setOpen(new Set([...open, active.group]));
  }
  const toggle = (group: string) => {
    const next = new Set(open);
    if (next.has(group)) next.delete(group);
    else next.add(group);
    setOpen(next);
  };
  return (
    <nav aria-label="Vendors" className="flex w-56 shrink-0 flex-col gap-1 overflow-y-auto border-e border-border p-2">
      {groups.map((group) => {
        const inGroup = stores.filter((s) => s.group === group);
        const listId = `${id}-${group}`;
        const expanded = open.has(group);
        const done = inGroup.reduce((sum, s) => sum + s.complete, 0);
        const total = inGroup.reduce((sum, s) => sum + s.total, 0);
        return (
          <section key={group} className="flex flex-col gap-0.5">
            <h2 className="text-xs text-muted">
              <button
                type="button"
                aria-expanded={expanded}
                aria-controls={listId}
                className="flex w-full items-center gap-1 rounded-md px-2 py-1 hover:bg-hover hover:text-text"
                onClick={() => {
                  toggle(group);
                }}
              >
                {expanded ? <ChevronDown aria-hidden="true" className="size-3" /> : <ChevronRight aria-hidden="true" className="size-3" />}
                <span className="flex-1 text-start">{group}</span>
                <span className="tabular-nums">
                  {inGroup.length} · {percent({ done, total })}%
                </span>
              </button>
            </h2>
            {expanded && (
              <ul id={listId} className="flex flex-col gap-0.5">
                {inGroup.map((store) => (
                  <li key={store.id}>
                    <SidebarItem
                      active={store.id === active.id}
                      label={store.name}
                      badge={
                        <span className="text-xs text-muted tabular-nums">
                          {store.standing && (
                            <span
                              title={`${store.syndicate ?? ""} rank ${String(store.standing.rank)}${store.standing.rank_title ? `: ${store.standing.rank_title}` : ""}`}
                            >
                              <span className={cn(store.standing.rank < 0 && "text-danger")}>{rankLabel(store.standing)}</span> ·{" "}
                            </span>
                          )}
                          {percent({ done: store.complete, total: store.total })}%
                        </span>
                      }
                      onClick={() => {
                        onSelect(store.id);
                      }}
                    />
                  </li>
                ))}
              </ul>
            )}
          </section>
        );
      })}
    </nav>
  );
}

/** What a vendor adds to an item card: the status when the count does not say it, whether you can afford it, and whether it rotates. */
function VendorBadges({ item }: { item: VendorItem }) {
  return (
    <>
      {(item.status === "blueprint" || item.status === "subsumed") && <StatusBadge status={item.status} />}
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
function StandingLine({ syndicate, standing }: { syndicate: string; standing: StoreStanding | null }) {
  if (!standing) {
    return <p className="text-xs text-muted">{syndicate} standing not read yet. The memory scan reads it while Warframe runs.</p>;
  }
  const readAt = standing.read_at === null ? null : new Date(standing.read_at);
  return (
    <p className="text-xs text-muted tabular-nums" title={readAt ? `Read ${readAt.toLocaleString()}` : undefined}>
      {syndicate} · <span className="font-semibold text-text">{standingSummary(standing)}</span>
    </p>
  );
}

/** Where a rotating trader is or will be, above its cards; follows the clock so arrival and departure show without a refresh. */
function VisitLine({ visit }: { visit: VendorVisit }) {
  return <p className="text-xs text-muted">{visitSummary(visit, useMinuteNow())}</p>;
}

/** Vendors in Inventory: one vendor at a time, with what you have of what it sells. */
export function VendorsTab() {
  const stores = useVendorStores();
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
  const [filters, setFilters] = useState<VendorFilters>(DEFAULT_VENDOR_FILTERS);
  const { vendor: selected, search, missingOnly, affordableOnly } = filters;
  const set = (patch: Partial<VendorFilters>) => {
    setFilters({ ...filters, ...patch });
  };

  const summaryById = useMemo(() => new Map(summariesOf(summaries.data).map((i) => [i.unique_name, i])), [summaries.data]);
  const building = useMemo(() => new Set(crafting.map((c) => c.unique_name)), [crafting]);
  const ordered = useMemo(() => orderVendors(stores.data ?? NO_STORES), [stores.data]);
  const active = ordered.find((s) => s.id === selected) ?? ordered[0];
  // Clearing keeps the open vendor: only its filters go back.
  const presets = useFilterPresets(vendorPresetCodec, filters, setFilters, { ...DEFAULT_VENDOR_FILTERS, vendor: selected });
  const items = useMemo(
    () => (active ? filterVendorItems(active, { search, missingOnly, affordableOnly }) : []),
    [active, search, missingOnly, affordableOnly],
  );
  const pager = usePage(items.length, pageSize, filters);
  const scroller = useScrollTopOn(pager.page);
  const pageItems = items.slice(pager.start, pager.end);
  useQueuePrices(useMemo(() => pageItems.flatMap((item) => summaryById.get(subjectOf(item))?.market_slug ?? []), [pageItems, summaryById]));

  /**
   * The Inventory card of what a vendor item is about: a mod looks like it
   * does in Mods & Arcanes, anything else like it does in Items. The vendor
   * adds its price.
   */
  const cardFor = (item: VendorItem): ItemCardProps => {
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
      badges: <VendorBadges item={item} />,
      rows: limitRows([...priceRows(item), ...details]),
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
  if (!active) {
    return padded(<EmptyState icon={Database} title="No vendor data yet" description="Refresh the item database from Settings." />);
  }

  const pct = percent({ done: active.complete, total: active.total });

  return (
    <ItemImagesContext value={showImages}>
      <div className="flex min-h-0 flex-1">
        <VendorNav
          stores={ordered}
          active={active}
          onSelect={(id) => {
            setFilters({ ...DEFAULT_VENDOR_FILTERS, vendor: id, missingOnly, affordableOnly });
          }}
        />
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3 lg:px-6">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <SearchInput
                label={`Search ${active.name}`}
                placeholder="Search items…"
                value={search}
                onValueChange={(next) => {
                  set({ search: next });
                }}
                size="sm"
                className="w-64"
              />
              <VendorFiltersPopover filters={filters} onChange={set} />
              <PresetBar model={presets} label="Vendors" />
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
            {active.visit && <VisitLine visit={active.visit} />}
            {active.syndicate && <StandingLine syndicate={active.syndicate} standing={active.standing} />}
            <ProgressBar
              name={`${active.name} progress`}
              value={active.complete}
              max={active.total}
              label={`${active.name} · ${String(active.complete)} / ${String(active.total)} collected · ${String(pct)}%`}
            />
            <Pagination
              page={pager.page}
              pageCount={pager.pageCount}
              onPageChange={pager.setPage}
              summary={`${String(items.length)} shown`}
              compact
            />
          </div>
          <div
            ref={scroller}
            role="region"
            aria-label={`${active.name} items`}
            // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- a scrollable region is operable (axe scrollable-region-focusable)
            tabIndex={0}
            className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4 lg:p-6"
          >
            {items.length === 0 ? (
              <EmptyState
                icon={CircleCheckBig}
                title={
                  affordableOnly
                    ? "Nothing you can afford with your currencies, rank and standing."
                    : missingOnly
                      ? "Nothing missing — all items complete!"
                      : search
                        ? "No items match your search."
                        : "This vendor sells nothing."
                }
              />
            ) : (
              <ul className={CARD_GRID} style={cardGridStyle(11, cardScale)}>
                {pageItems.map((item) => (
                  // An NPC can sell one item both for standing and for another currency.
                  <ItemCard key={`${item.unique_name} ${item.prices.map((p) => p.currency).join(" ")}`} {...cardFor(item)} />
                ))}
              </ul>
            )}
          </div>
        </div>
      </div>
    </ItemImagesContext>
  );
}
