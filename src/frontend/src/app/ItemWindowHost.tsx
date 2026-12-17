import { BookOpen, Store } from "lucide-react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { imageSources, useImageBaseUrl } from "../api/catalog";
import { useCreditsStyle } from "../api/credits";
import { openExternal } from "../api/links";
import { prioritisePrice, useCatalogList, useMarketItems } from "../api/market";
import { CREDITS } from "../domain/credits";
import { craftingOf } from "../domain/items";
import { itemOfSlug, marketUrl, type MarketTarget } from "../domain/market";
import { wikiUrl } from "../domain/wiki";
import { ItemImage } from "../patterns/ItemImage";
import { TableScaleProvider, TableScaleStepper, useTableScale } from "../patterns/TableScale";
import { fmt } from "../patterns/MarketBadges";
import { Button } from "../primitives/actions";
import { Badge, Skeleton } from "../primitives/display";
import { Tab, TabList, TabPanel, Tabs } from "../primitives/navigation";
import { Modal } from "../primitives/overlay";
import { SetPartStrip, setTarget, useSetData } from "../screens/inventory/SetParts";
import { CreditsSelect } from "../screens/iteminfo/CreditsSelect";
import { FoundryTrackingControl, ItemCrafting } from "../screens/iteminfo/ItemCrafting";
import { ItemInfoTab, useItemInfo, type ItemInfoData } from "../screens/iteminfo/ItemInfo";
import { MarketPanel } from "../screens/market/MarketPanel";
import { OwnListings } from "../screens/market/OwnListings";
import type { InfoSection, ItemInfoTarget } from "../state/itemInfo";
import {
  closeItemWindow,
  ITEM_WINDOW_TABS,
  lastItemWindowTab,
  rememberItemWindowTab,
  useItemWindow,
  type ItemWindowRequest,
  type ItemWindowTab,
} from "../state/itemWindow";

const TAB_LABEL: Readonly<Record<ItemWindowTab, string>> = {
  market: "Market",
  info: "Info",
  crafting: "Crafting",
  rewards: "Rewards",
  relics: "Relics",
  drops: "Drops",
};

/**
 * The catalogue item and the warframe.market item of a request. A request
 * from the market names only the market item, and one from a card only the
 * catalogue item; the other is found through the market entries of the
 * catalogue (get_market_items). A built prime, which nobody can trade, gets
 * the market of its set: `asSet`.
 */
function useResolved(request: ItemWindowRequest | null): { item: ItemInfoTarget | null; market: MarketTarget | null; asSet: boolean } {
  const catalog = useCatalogList();
  const { sets } = useSetData();
  const entries = useMarketItems();
  return useMemo(() => {
    if (!request) return { item: null, market: null, asSet: false };
    let item = request.item;
    if (!item && request.market) {
      const slug = request.market.slug;
      const set = sets.find((s) => entries.get(s.parent.unique_name)?.set?.slug === slug);
      const found = set ? undefined : itemOfSlug(entries, catalog.data ?? [], slug);
      item = set ? setTarget(set) : found ? { uniqueName: found.unique_name, name: found.name, category: found.category } : null;
    }
    let market = request.market;
    let asSet = false;
    if (!market && item) {
      const entry = entries.get(item.uniqueName);
      const sold = entry?.set ?? (item.set === undefined ? entry?.item : null) ?? null;
      asSet = item.set === undefined && sold !== null && sold === entry?.set;
      market = sold ? { slug: sold.slug, name: asSet ? sold.name : item.name, rank: null } : null;
    }
    return { item, market, asSet };
  }, [request, catalog.data, sets, entries]);
}

const Empty = ({ children }: { children: ReactNode }) => <p className="text-sm text-muted">{children}</p>;

/**
 * Tabs with content for the selected item, in the same order for every item.
 */
function WindowTabs({
  info,
  market,
  asSet = false,
  requested,
  name,
}: {
  info: ItemInfoData | null;
  market: MarketTarget | null;
  asSet?: boolean;
  requested: ItemWindowTab | null;
  name: string;
}) {
  const [chosen, setChosen] = useState<ItemWindowTab>(() => requested ?? lastItemWindowTab());
  // A ranked mod's market follows a rank picked on the Info tab; until then it shows the rank it was opened at.
  const marketTarget = market && info?.rankPicked && info.maxRank > 0 ? { ...market, rank: info.ctx.rank } : market;
  const tradableTarget = asSet || (info?.tradable ?? true) ? marketTarget : null;
  useEffect(() => {
    if (market) prioritisePrice(market.slug);
  }, [market]);
  if (info?.pending) return <Skeleton lines={5} />;

  const hasContent = (tab: ItemWindowTab): boolean => {
    if (tab === "crafting") return info !== null && (info.foundry !== null || craftingOf(info.ctx.details) !== null);
    if (tab === "market" && (tradableTarget || market?.edit)) return true;
    if (tab === "info" && (info?.maxRank ?? 0) > 0) return true;
    return (info?.byTab[tab].length ?? 0) > 0;
  };
  const tabs = ITEM_WINDOW_TABS.filter(hasContent);
  const [first] = tabs;
  if (first === undefined) return <Empty>Nothing more is known about this item.</Empty>;
  // The chosen tab stays chosen for the next item that has it.
  const selected = tabs.includes(chosen) ? chosen : tabs.includes("info") ? "info" : first;

  const panel = (tab: ItemWindowTab): ReactNode => {
    if (tab === "crafting") return info && <ItemCrafting foundry={info.foundry} ctx={info.ctx} />;
    if (tab !== "market") return info && <ItemInfoTab data={info} tab={tab} />;
    const facts = (
      <>
        {asSet && market && <Empty>{`${name} itself cannot be traded. This is the market of ${market.name}.`}</Empty>}
        {info && info.byTab.market.length > 0 && <ItemInfoTab data={info} tab="market" />}
      </>
    );
    return (
      <div className="flex flex-col gap-4">
        {/* First, so it is in view: the order book below it is long. */}
        {market && <OwnListings key={market.slug} slug={market.slug} editing={market.edit ?? null} onEdited={closeItemWindow} />}
        {tradableTarget ? (
          <MarketPanel key={`${tradableTarget.slug}-${String(tradableTarget.rank)}`} target={tradableTarget} facts={facts} />
        ) : (
          <>
            {facts}
            <Empty>{`${name} is not traded on warframe.market.`}</Empty>
          </>
        )}
      </div>
    );
  };
  return (
    <Tabs
      selectedKey={selected}
      onSelectionChange={(tab: ItemWindowTab) => {
        setChosen(tab);
        rememberItemWindowTab(tab);
      }}
    >
      <TabList label="Item">
        {tabs.map((tab) => (
          <Tab key={tab} id={tab}>
            {TAB_LABEL[tab]}
          </Tab>
        ))}
      </TabList>
      {tabs.map((tab) => (
        <TabPanel key={tab} id={tab}>
          {panel(tab)}
        </TabPanel>
      ))}
    </Tabs>
  );
}

/** The table size of the item window, set in its header. */
type TableSize = { tableScale: number; onTableScaleChange: (scale: number) => void };

/** The item at a glance: a large image (or its first letter), what it is, how many you own and whether it trades. */
function Header({
  info,
  market,
  asSet = false,
  name,
  image,
  tableScale,
  onTableScaleChange,
}: { info: ItemInfoData | null; market: MarketTarget | null; asSet?: boolean; name: string; image: readonly string[] } & TableSize) {
  return (
    <div className="flex flex-wrap items-start gap-4">
      <ItemImage size="xl" sources={image} name={name} className="bg-surface-sunken p-1" />
      <div className="flex min-w-40 flex-1 flex-col gap-2 text-sm">
        {info && <p className="text-muted">{info.kind}</p>}
        <div className="flex flex-wrap items-center gap-2">
          {info && info.owned !== null && (
            <Badge tone={info.owned > 0 ? "success" : "neutral"}>{info.owned > 0 ? `${fmt(info.owned)} owned` : "Not owned"}</Badge>
          )}
          {info && !info.tradable && <Badge>{asSet ? "Traded as a set" : "Not tradable"}</Badge>}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {info?.ctx.target.uniqueName === CREDITS && <CreditsSelect />}
        <TableScaleStepper value={tableScale} onChange={onTableScaleChange} />
        {info?.foundry && <FoundryTrackingControl id={info.ctx.target.uniqueName} name={info.ctx.target.set ?? name} />}
        {market && (asSet || (info?.tradable ?? true)) && (
          <Button size="sm" variant="ghost" leadingIcon={Store} onClick={() => void openExternal(marketUrl(market.slug))}>
            warframe.market
          </Button>
        )}
        <Button size="sm" variant="ghost" leadingIcon={BookOpen} onClick={() => void openExternal(info?.wikiUrl ?? wikiUrl(name))}>
          Wiki
        </Button>
      </div>
    </div>
  );
}

function CatalogItemBody({
  item,
  market,
  asSet,
  requested,
  extraSections,
  image,
  tableScale,
  onTableScaleChange,
}: {
  item: ItemInfoTarget;
  market: MarketTarget | null;
  asSet: boolean;
  requested: ItemWindowTab | null;
  extraSections: readonly InfoSection[];
  image: readonly string[];
} & TableSize) {
  const { sets } = useSetData();
  const set = item.set === undefined ? sets.find((s) => s.parts.some((p) => p.unique_name === item.uniqueName)) : undefined;
  const info = useItemInfo(item, extraSections, set ? { uniqueName: set.parent.unique_name, name: set.name } : null);
  return (
    <div className="flex flex-col gap-4">
      <Header
        info={info}
        market={market}
        asSet={asSet}
        name={item.name}
        image={image}
        tableScale={tableScale}
        onTableScaleChange={onTableScaleChange}
      />
      <SetPartStrip target={item} />
      <WindowTabs info={info} market={market} asSet={asSet} requested={requested} name={item.name} />
    </div>
  );
}

const NO_SECTIONS: readonly InfoSection[] = [];

/**
 * The one item window of the app, opened with `showItem`, `openItemInfo` or
 * `openItemWindow` (state/itemWindow). `extraSections` adds sections from
 * other screens, such as a prime set's selling value and relics.
 */
export function ItemWindowHost({ extraSections = NO_SECTIONS }: { extraSections?: readonly InfoSection[] | undefined }) {
  const request = useItemWindow();
  const { item: resolved, market, asSet } = useResolved(request);
  const { name: creditsName } = useCreditsStyle();
  // A request keeps the name it was opened with; the choice can change while the window is open.
  const item = resolved?.uniqueName === CREDITS ? { ...resolved, name: creditsName } : resolved;
  const baseUrl = useImageBaseUrl();
  const name = item?.name ?? market?.name ?? "";
  const image = imageSources(item?.uniqueName, baseUrl);
  const [tableScale, setTableScale] = useTableScale("item-window");
  return (
    <Modal inHistory open={request !== null} onClose={closeItemWindow} size="xl" placement="top" title={request && name}>
      <TableScaleProvider scale={tableScale}>
        {request &&
          (item ? (
            <CatalogItemBody
              key={`${item.uniqueName}-${market?.slug ?? ""}-${String(market?.rank ?? "")}`}
              item={item}
              market={market}
              asSet={asSet}
              requested={request.tab}
              extraSections={extraSections}
              image={image}
              tableScale={tableScale}
              onTableScaleChange={setTableScale}
            />
          ) : (
            <div key={market?.slug} className="flex flex-col gap-4">
              <Header info={null} market={market} name={name} image={image} tableScale={tableScale} onTableScaleChange={setTableScale} />
              <WindowTabs info={null} market={market} requested={request.tab} name={name} />
            </div>
          ))}
      </TableScaleProvider>
    </Modal>
  );
}
