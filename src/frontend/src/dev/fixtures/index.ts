import type { CommandArgs, CommandName, CommandResult } from "../../api/commands";
import { resolveFixture, type Fixture, type Scenario } from "./scenario";
import { CONSUMED_SUITS, MASTERY, OWNED_QUANTITIES, researchLabStores, savedInventory, syndicateStores, weaponCatalog } from "./completionist";
import { allItems, primeSets, RELIC_MASTERY, RELIC_QUANTITIES, relicList, wfmItems, wfmPrices } from "./relics";
import { craftableItems, FOUNDRY_MASTERY, FOUNDRY_QUANTITIES, FOUNDRY_RELICS, recipesBulk, relicDrops } from "./foundry";
import {
  createOrder,
  itemInfo,
  itemOrders,
  itemStatistics,
  MARKET_ITEMS,
  MARKET_PRICES,
  MARKET_QUANTITIES,
  MARKET_WFM_ITEMS,
  noResult,
} from "./market";
import { rivenFixtures } from "./rivens";
import { statisticsFixtures } from "./statistics";
import { tradingFixtures } from "./trading";
import { changeLog, INVENTORY_ITEMS, INVENTORY_MASTERY, INVENTORY_QUANTITIES, itemListStatus, itemPrices, MOD_COUNTS } from "./inventory";
import { appFixtures } from "./app";
import { cardMeta, itemDetails } from "./items";
import { overlayFixtures } from "./overlays";
import { debugFixtures } from "./debug";
import { loadSettings, saveSettings, setOcrModels } from "./settings";
import { worldstate } from "./worldstate";
import { relicSources } from "../../domain/relics";
import type { ItemView } from "../../domain/items";
import type { ItemSummary } from "../../domain/inventory";
import type { MarketEntry } from "../../domain/market";

type Fixtures = { [C in CommandName]: Fixture<CommandResult<C>, CommandArgs<C>> };

const QUANTITIES: Readonly<Record<string, number>> = {
  "/Mods/PrimedContinuity": 1,
  "/Warframes/MagPrime": 1,
  ...OWNED_QUANTITIES,
  ...RELIC_QUANTITIES,
  ...INVENTORY_QUANTITIES,
  ...FOUNDRY_QUANTITIES,
  ...MARKET_QUANTITIES,
};

const CATALOGUE = () => [...allItems.default(undefined), ...INVENTORY_ITEMS, ...FOUNDRY_RELICS, ...MARKET_ITEMS];

/** The backend finds market items by game path; the fixtures have none, so they match by name here. */
function marketEntries(): Record<string, MarketEntry> {
  const listed = new Map(
    [...wfmItems.default(undefined), ...MARKET_WFM_ITEMS].map((w) => [w.item_name, { id: w.id, slug: w.url_name, name: w.item_name }]),
  );
  return Object.fromEntries(
    CATALOGUE().flatMap((i) => {
      const entry = { item: listed.get(i.name) ?? null, set: listed.get(`${i.name} Set`) ?? null };
      return entry.item || entry.set ? [[i.unique_name, entry]] : [];
    }),
  );
}

/** The backend joins the list with ownership and market slugs; here the other fixtures do. */
function itemSummaries(): ItemSummary[] {
  const mastery: Record<string, number> = { ...MASTERY, ...RELIC_MASTERY, ...INVENTORY_MASTERY, ...FOUNDRY_MASTERY };
  const market = marketEntries();
  return CATALOGUE().map((item) => {
    const id = item.unique_name;
    const copies = MOD_COUNTS[id];
    const subsumed = CONSUMED_SUITS.includes(id);
    return {
      ...item,
      owned: subsumed ? 0 : Math.max(QUANTITIES[id] ?? 0, copies?.total ?? 0),
      mastery: mastery[id] ?? 0,
      subsumed,
      copies: copies && copies.total > 0 ? { total: copies.total, by_rank: copies.by_rank } : null,
      market_slug: market[id]?.item?.slug ?? null,
    };
  });
}

/** The backend composes the view from the catalogue and ownership; here from the other fixtures. */
function itemView(uniqueName: string): ItemView {
  const details = itemDetails.default({ uniqueName });
  const catalog = CATALOGUE();
  const copies = MOD_COUNTS[uniqueName];
  const own = { quantities: QUANTITIES, mastery: {}, subsumed: new Set<string>() };
  const crafting = details && "crafting" in details ? details.crafting : null;
  return {
    uniqueName,
    details,
    owned: Math.max(QUANTITIES[uniqueName] ?? 0, copies?.total ?? 0),
    copies: copies ? { total: copies.total, by_rank: copies.by_rank } : null,
    relics: relicSources(uniqueName, relicList.default(undefined), own),
    components: (crafting?.components ?? []).map((c) => {
      const item = catalog.find((i) => i.unique_name === c.unique_name);
      return {
        uniqueName: c.unique_name,
        name: item?.name ?? null,
        imageName: item?.image_name ?? null,
        category: item?.category ?? null,
        count: c.count,
        owned: QUANTITIES[c.unique_name] ?? 0,
      };
    }),
  };
}

/** One fixture per command in api/commands.ts; the type enforces completeness. */
export const fixtures: Fixtures = {
  fetch_worldstate: worldstate,
  load_settings: loadSettings,
  save_settings: saveSettings,
  set_ocr_models: setOcrModels,
  get_current_quantities: {
    default: () => ({ ...QUANTITIES }),
    empty: () => ({}),
  },
  get_saved_inventory: savedInventory,
  get_syndicate_stores: syndicateStores,
  get_research_lab_stores: researchLabStores,
  get_weapon_catalog: weaponCatalog,
  // No image server in mock mode: images use their fallback, so screenshots never hit the network.
  get_img_cache_dir: { default: () => "" },
  get_all_items: { default: (args) => [...allItems.default(args), ...INVENTORY_ITEMS, ...FOUNDRY_RELICS, ...MARKET_ITEMS], empty: () => [] },
  get_card_meta: cardMeta,
  get_item_summaries: { default: () => itemSummaries(), empty: () => [] },
  get_item_view: {
    default: ({ uniqueName }) => itemView(uniqueName),
    empty: ({ uniqueName }) => ({ uniqueName, details: null, owned: 0, copies: null, relics: [], components: [] }),
  },
  get_relics: relicList,
  get_prime_sets: primeSets,
  fetch_wfm_items: { default: (args) => [...wfmItems.default(args), ...MARKET_WFM_ITEMS], empty: () => [] },
  wfm_get_cached_prices: { default: (args) => ({ ...wfmPrices.default(args), ...MARKET_PRICES }), empty: () => ({}) },
  get_item_prices: itemPrices,
  get_market_items: {
    default: () => marketEntries(),
    empty: () => ({}),
  },
  get_change_log: changeLog,
  get_item_list_status: itemListStatus,
  get_craftable_items: craftableItems,
  get_recipes_bulk: recipesBulk,
  get_relic_drops: relicDrops,
  start_wfm_queue: noResult(),
  wfm_queue_prices: noResult(),
  wfm_queue_price_priority: noResult(),
  wfm_get_item_info: itemInfo,
  wfm_get_item_statistics: itemStatistics,
  wfm_get_item_orders: itemOrders,
  wfm_create_order: createOrder,
  wfm_refresh_token: noResult(),
  ...tradingFixtures,
  ...rivenFixtures,
  ...statisticsFixtures,
  ...appFixtures,
  ...overlayFixtures,
  ...debugFixtures,
};

/** Tauri plugin commands used by the app; answered the same in every scenario. */
const pluginHandlers: Record<string, (args: unknown) => unknown> = {
  "plugin:notification|is_permission_granted": () => true,
  "plugin:notification|request_permission": () => "granted",
  "plugin:notification|notify": () => null,
  "plugin:opener|open_url": () => null,
  // Pop-out windows: mock mode has only the main window and opens none.
  "plugin:window|get_all_windows": () => ["main"],
  "plugin:webview|create_webview_window": () => null,
  // Overlay windows: click-through, size and hide do nothing in a browser tab.
  "plugin:window|set_ignore_cursor_events": () => null,
  "plugin:window|set_size": () => null,
  "plugin:window|hide": () => null,
  "plugin:window|current_monitor": () => null,
  "plugin:window|available_monitors": () => [],
  // Text scale zooms the desktop webview; a browser tab keeps its own zoom.
  "plugin:webview|set_webview_zoom": () => null,
};

const isCommand = (cmd: string): cmd is CommandName => Object.hasOwn(fixtures, cmd);

export function handleCommand(cmd: string, args: unknown, scenario: Scenario): Promise<unknown> {
  const plugin = pluginHandlers[cmd];
  if (plugin) return Promise.resolve(plugin(args));
  if (!isCommand(cmd)) {
    return Promise.reject(new Error(`mock: no fixture for command "${cmd}"`));
  }
  return resolveFixture(fixtures[cmd] as Fixture<unknown, unknown>, args, scenario, cmd);
}
