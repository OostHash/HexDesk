import type { InvokeArgs } from "@tauri-apps/api/core";
import type { StoreStanding, SyndicateStore } from "../domain/completionist";
import type { FoundryItem, ItemUpgrades, Progress, Recipe } from "../domain/foundry";
import type { CacheStatuses } from "../domain/cache";
import type { LogEntry } from "../domain/console";
import type { RelicRewards } from "./events";
import type { ChangeEntry, InventoryCounts, ItemSummary, ModGroupCounts, RecentChange } from "../domain/inventory";
import type { CardMeta, ItemView } from "../domain/items";
import type { ItemMarket, MarketEntry, OrderDetails, PrimeSet, SetCounts, SetValue, WfmItemInfo } from "../domain/market";
import type { SellFromTable } from "../domain/inventory";
import type { CatalogItem, DropRates, RelicDrop, RelicSource, RelicValue } from "../domain/relics";
import type { BackendCard, OverlayPriority, RewardPick } from "../domain/relicReward";
import type { CircuitTrack, GiftAlerts, InvasionRewards, RewardGroup } from "../domain/rewards";
import type { FissureRelics, WatchedFissure } from "../domain/fissures";
import type { SnapshotReport, TopItem, TrackedItem, TradeReport } from "../domain/statistics";
import type { OwnedRivens, RivenAnalysis, RollStatInfo, SavedRiven, WfmRivenAttribute } from "../domain/rivens";
import type { OcrModelStatus } from "../domain/settings";
import type { RevertInfo, WfmAuction, WfmManagedOrder, WfmSessionData, Whisper } from "../domain/trading";
import type { VendorStore } from "../domain/vendors";
import type { ChallengeProgress, WorldState } from "../domain/worldstate.types";

type CommandSpec = { args: InvokeArgs | undefined; result: unknown };

/**
 * Every Tauri command the new frontend calls, with its argument and result
 * types. Fixtures in src/dev/fixtures are typed against this map, so a command
 * cannot be mocked with the wrong payload.
 */
export interface CommandMap {
  fetch_worldstate: { args: undefined; result: WorldState };
  /** Both tracks of The Circuit with the choices of this week; empty when they are not known. */
  get_circuit: { args: undefined; result: CircuitTrack[] };
  /** What the Sortie, the Archon Hunt and the like can give, by their timer id; an activity without a known table is left out. */
  get_activity_rewards: { args: undefined; result: Record<string, RewardGroup[]> };
  /** The rewards per stage of every open-world bounty, by the bounty's id; a bounty without a known table is left out. */
  get_bounty_rewards: { args: undefined; result: Record<string, RewardGroup[]> };
  /** The rank and standing in the current Nightwave season; null without a season or a scan that read standing. */
  get_nightwave_standing: { args: undefined; result: StoreStanding | null };
  /** How far the player is in each Nightwave challenge the scan has progress for, by its path. */
  get_nightwave_progress: { args: undefined; result: Record<string, ChallengeProgress> };
  /** What the alerts of Gift From The Lotus give, by alert id, and the item they are all for. */
  get_gift_alerts: { args: undefined; result: GiftAlerts };
  /** What each side of every invasion node gives, by the id of the node. */
  get_invasion_rewards: { args: undefined; result: Record<string, InvasionRewards> };
  /** Active fissures the saved watches match, Lith first. */
  get_watched_fissures: { args: undefined; result: WatchedFissure[] };
  /** Whole settings file as JSON text; "" when there is none yet. */
  load_settings: { args: undefined; result: string };
  /** Merges the given top-level keys into the settings file; emits settings-updated. */
  save_settings: { args: { json: string }; result: null };
  /** Allows the ocrs models, downloading them first, or stops using them. */
  set_ocr_models: { args: { enabled: boolean }; result: null };
  /** Each OCR model with whether it is present and verified. */
  get_ocr_model_status: { args: undefined; result: OcrModelStatus[] };
  /** Stops using the ocrs models and deletes them. */
  remove_ocr_models: { args: undefined; result: null };
  /** Removes the ocrs models, then downloads, verifies and loads the pinned ones; emits ocr-model-progress. */
  redownload_ocr_models: { args: undefined; result: null };
  /** Owned quantity per uniqueName. */
  get_current_quantities: { args: undefined; result: Record<string, number> };
  /** Cached companion-API inventory; only consumedSuits (Helminth) is used so far. */
  get_syndicate_stores: { args: undefined; result: SyndicateStore[] };
  get_research_lab_stores: { args: undefined; result: SyndicateStore[] };
  get_vendor_stores: { args: undefined; result: VendorStore[] };
  /** Base URL of the local image server, e.g. "http://127.0.0.1:51234". */
  get_img_cache_dir: { args: undefined; result: string };
  /** Removes every stored item image; each is downloaded again when it is next shown. */
  clear_images: { args: undefined; result: null };
  get_all_items: { args: undefined; result: CatalogItem[] };
  /** Card facts (rarity, polarity, compatibility, max rank) of every mod and arcane, by uniqueName. */
  get_card_meta: { args: undefined; result: Record<string, CardMeta> };
  /** Details of one mod or arcane; null for other items. */
  get_item_view: { args: { uniqueName: string }; result: ItemView };
  get_item_summaries: { args: undefined; result: ItemSummary[] };
  /** The Items tab's list, with only the first of an unowned display name. */
  get_listed_items: { args: undefined; result: ItemSummary[] };
  /** Owned and total listed items per category, and the ranks owned mods have. */
  get_inventory_counts: { args: undefined; result: InventoryCounts };
  /** How many relics there are and how many the player owns in any refinement. */
  get_relic_counts: { args: undefined; result: { owned: number; total: number } };
  /** The player's relics per fissure tier; null without inventory data. */
  get_fissure_relics: { args: undefined; result: FissureRelics[] | null };
  /** Owned and total items per Mods & Arcanes navigator entry; the Rivens entry comes from get_rivens. */
  get_mod_group_counts: { args: undefined; result: ModGroupCounts };
  get_relic_sources: { args: { uniqueNames: string[] }; result: Record<string, RelicSource[]> };
  /** Raw drop tables JSON; force re-downloads. */
  get_relics: { args: undefined; result: RelicDrop[] };
  /** What running every relic is worth, by the Intact relic's unique name. */
  get_relic_values: { args: undefined; result: Record<string, RelicValue> };
  /** The chance of each reward rarity per refinement. */
  get_drop_rates: { args: undefined; result: DropRates };
  get_prime_sets: { args: undefined; result: PrimeSet[] };
  /** Prime sets per navigator entry, and the ducats in owned parts. */
  get_set_counts: { args: undefined; result: SetCounts };
  /** What every prime set fetches, by set name. */
  get_set_values: { args: undefined; result: Record<string, SetValue> };
  /** The sell-from prices with defaults filled in, and the range a price may take. */
  get_sell_from: { args: undefined; result: SellFromTable };
  get_market_items: { args: undefined; result: Record<string, MarketEntry> };
  fetch_wfm_items: { args: undefined; result: Array<{ id: string; item_name: string; url_name: string }> };
  /** url_name to cached platinum price (null when unknown). */
  wfm_get_cached_prices: { args: undefined; result: Record<string, number | null> };
  /** Daily platinum prices by lowercase item name. */
  get_change_log: { args: undefined; result: ChangeEntry[] };
  /** Items that changed within the "Changed recently" window, by uniqueName. */
  get_recent_changes: { args: undefined; result: Record<string, RecentChange> };
  get_item_list_status: { args: undefined; result: { count: number; recipe_count: number } };
  /** Catalogue items that have a recipe. */
  get_craftable_items: { args: undefined; result: FoundryItem[] };
  /** Collected and total craftable items per category, and "All". */
  get_foundry_progress: { args: undefined; result: Record<string, Progress> };
  /** The items the Foundry jobs (their unique names) are building. */
  get_building_items: { args: { jobs: string[] }; result: string[] };
  /** Recipe per uniqueName; no components when unknown. */
  get_recipes_bulk: { args: { uniqueNames: string[] }; result: Record<string, Recipe> };
  /** Component uniqueName to the relics (uniqueNames) that drop it. */
  /** Starts the backend price queue (idempotent). */
  start_wfm_queue: { args: undefined; result: null };
  /** Queues price lookups; results arrive as wfm-price-update events. */
  /** Queues the prices of every prime set and part, owned sets first; returns the slugs that wait for a price. */
  wfm_queue_set_prices: { args: undefined; result: string[] };
  wfm_queue_prices: { args: { urlNames: string[] }; result: null };
  wfm_queue_price_priority: { args: { urlName: string }; result: null };
  /** The warframe.market session, or null when logged out. */
  wfm_get_session: { args: undefined; result: WfmSessionData | null };
  wfm_get_item_info: { args: { urlName: string }; result: WfmItemInfo };
  /** The item window's market: order book (only `modRank` when set), history, 48h median and form prices. */
  wfm_get_item_market: { args: { urlName: string; modRank: number | null }; result: ItemMarket };
  /** Writes to warframe.market. */
  wfm_create_order: {
    args: { itemId: string; orderType: "sell" | "buy"; platinum: number; quantity: number; visible: boolean; details: OrderDetails };
    result: unknown;
  };
  wfm_refresh_token: { args: undefined; result: null };
  /** Logs in and opens the backend's connection; `remember` saves the session in the backend. Returns the session. */
  wfm_login: { args: { email: string; password: string; remember: boolean }; result: WfmSessionData };
  wfm_logout: { args: undefined; result: null };
  wfm_set_status: { args: { status: "online" | "ingame" | "invisible" }; result: null };
  /** How long a chosen status lasts, in minutes; null keeps it while HexDesk is connected. */
  wfm_set_keep_status: { args: { minutes: number | null }; result: null };
  wfm_get_orders: { args: undefined; result: WfmManagedOrder[] };
  wfm_update_order: { args: { orderId: string; platinum: number; quantity: number; visible: boolean }; result: unknown };
  wfm_delete_order: { args: { orderId: string }; result: null };
  /** Closes (part of) an order as sold, so warframe.market records the sale. */
  /** Undoes an automatic change to a sell order after a sale. */
  /** The trade whispers of this run, oldest first; whispers-updated sends every change. */
  get_whispers: { args: undefined; result: Whisper[] };
  dismiss_whisper: { args: { id: number }; result: null };
  dismiss_player_whispers: { args: { player: string }; result: null };
  clear_whispers: { args: undefined; result: null };
  clear_whisper_revert: { args: { id: number }; result: null };
  wfm_revert_listing: { args: { revertInfo: RevertInfo }; result: null };
  wfm_close_order: { args: { orderId: string; quantity: number }; result: unknown };
  wfm_get_my_riven_auctions: { args: undefined; result: { payload?: { auctions?: WfmAuction[] } } };
  wfm_set_auction_visible: { args: { auctionId: string; visible: boolean }; result: null };
  wfm_delete_auction: { args: { auctionId: string }; result: null };
  wfm_update_auction: { args: { auctionId: string; startingPrice: number; buyoutPrice: number | null; visible: boolean }; result: null };
  /** Deletes and recreates the auction with the other type (can take ~20 s). */
  wfm_switch_riven_type: {
    args: { auctionId: string; newIsDirectSell: boolean; startingPrice: number; buyoutPrice: number | null; visible: boolean };
    result: unknown;
  };
  /** Weapon names in the riven database (lowercase). */
  get_riven_weapons: { args: undefined; result: string[] };
  /** Re-downloads the riven database; returns the number of weapons. */
  reload_riven_database: { args: undefined; result: number };
  /** Every stat the analyzer offers, with whether the game shows it as a multiplier. */
  get_riven_roll_stats: { args: undefined; result: RollStatInfo[] };
  analyze_riven: { args: { weapon: string; positives: string[]; negatives: string[] }; result: RivenAnalysis | null };
  get_saved_riven_rolls: { args: undefined; result: SavedRiven[] };
  /** Returns the new id. */
  save_riven_roll: { args: { weapon: string; label: string; statsJson: string }; result: string };
  update_saved_riven_roll: { args: { id: string; weapon: string; label: string; statsJson: string }; result: null };
  delete_saved_riven_roll: { args: { id: string }; result: null };
  rename_saved_riven_roll: { args: { id: string; label: string }; result: null };
  /** Rivens from the inventory blob. */
  /** The rivens the player owns, with their stats and how warframe.market lists them. */
  get_rivens: { args: undefined; result: OwnedRivens };
  /** The Archon Shards and Forma of the last scan; inventory-update replaces them. */
  get_item_upgrades: { args: undefined; result: ItemUpgrades };
  /** Posts a riven auction or direct sale on warframe.market. */
  wfm_create_riven_auction: {
    args: {
      params: {
        weaponUrlName: string;
        rivenName: string;
        masteryLevel: number;
        modRank: number;
        reRolls: number;
        polarity: string;
        attributes: WfmRivenAttribute[];
        startingPrice: number;
        buyoutPrice: number | null;
        minimalReputation: number;
        note: string;
        visible: boolean;
        isDirectSell: boolean;
      };
    };
    result: unknown;
  };
  /** The trade report of the last `days` days; days null = all. */
  get_trade_report: { args: { days: number | null }; result: TradeReport };
  /** A tracked item's daily quantities with their figures; days null = all. */
  get_snapshot_report: { args: { uniqueName: string; days: number | null }; result: SnapshotReport };
  /** Most traded warframe.market items of the last 7 days (can take minutes the first time). */
  get_wfm_top_items: { args: undefined; result: TopItem[] };
  get_tracked_items: { args: undefined; result: TrackedItem[] };
  add_tracked_item: { args: { uniqueName: string; displayName: string }; result: null };
  remove_tracked_item: { args: { uniqueName: string }; result: null };
  /** OS regional format, e.g. "nl-NL" (WebView2 may report another language). */
  get_system_locale: { args: undefined; result: string };
  /** Writes one trade to the trade log (Statistics). */
  add_trade: {
    args: {
      params: {
        withPlayer: string;
        direction: string;
        itemName: string;
        itemUrl: string;
        quantity: number;
        platinum: number;
        source: string;
        notes: string;
        /** In-game trades: groups the rows of one trade. */
        sessionId?: string;
        tradeType?: string;
        /** RFC 3339; the backend uses now when missing. */
        timestamp?: string;
      };
    };
    result: unknown;
  };
  /** Starts the memory scanner (idempotent); its catalogue is built at start. */
  start_monitor: { args: undefined; result: null };
  stop_monitor: { args: undefined; result: null };
  /** True while the memory scanner runs. */
  get_monitor_status: { args: undefined; result: boolean };
  /** Asks the scanner to look for the game now instead of at its next tick. */
  poke_scan: { args: undefined; result: null };
  /** Loads the item catalogue (force re-downloads); returns the item count. Emits catalogue-updated. */
  fetch_item_list: { args: { force: boolean }; result: number };
  /** Empties the catalogue and downloads all of it again. */
  clear_catalogue: { args: undefined; result: number };
  /** Logged-in Warframe account from EE.log, or null. */
  get_player_name: { args: undefined; result: string | null };
  /** Version of a newer release, or null. */
  check_for_update: { args: undefined; result: string | null };
  /** Downloads and installs the update, then restarts the app. */
  install_update: { args: undefined; result: null };
  /** Opens the installed list of third-party libraries and their licences in the user's text editor. */
  open_third_party_licences: { args: undefined; result: null };
  /** Ends the process at once (std::process::exit). */
  force_quit: { args: undefined; result: null };
  /** Hides the main window in the tray; the app keeps running. */
  hide_main_window: { args: undefined; result: null };
  /** Source and age of each backend data cache; updates arrive as cache-status. */
  get_cache_statuses: { args: undefined; result: CacheStatuses };
  /** Refreshes every data cache in the background. */
  refresh_all_caches: { args: undefined; result: null };
  /** Re-downloads the daily bulk prices now; fails without internet. */
  refresh_bulk_prices: { args: undefined; result: null };
  /** Forgets scanned quantities, mods and the change log (memory and disk). */
  clear_cache: { args: undefined; result: null };
  /** Deletes all app data, settings and the WFM login, then restarts. */
  factory_reset: { args: undefined; result: null };
  /** Warframe's client area [x, y, width, height] in physical pixels; fails when the game is not running. */
  get_warframe_window_rect: { args: undefined; result: [number, number, number, number] };
  /** Moves the relic-overlay window over the game (physical px) and shows it; the backend adds the saved offset. */
  show_overlay_window: { args: { x: number; y: number; w: number; h: number }; result: null };
  /** Takes the relic-overlay window off screen; outside the game it is closed. */
  move_overlay_offscreen: { args: undefined; result: null };
  /** Rewards that arrived before the overlay listened; taking them clears them. */
  get_pending_relic_rewards: { args: undefined; result: RelicRewards | null };
  /** Catalogue entries for these paths plus their prime-set siblings. */
  get_items_by_paths: { args: { paths: string[] }; result: CatalogItem[] };
  /** Relic Reward cards with set parts and what the player owns of them. */
  get_reward_cards: { args: { paths: string[] }; result: BackendCard[] };
  /** The card to pick and each card's set platinum, at the prices (by item name) the overlay has. */
  get_reward_pick: { args: { paths: string[]; prices: Record<string, number>; priority: OverlayPriority }; result: RewardPick };
  /** Cached warframe.market price by item name, or null. */
  get_item_price: { args: { itemName: string }; result: number | null };
  /** Foundry jobs the scanner saw. */
  get_current_crafting: { args: undefined; result: Array<{ unique_name: string; item_name: string; completion_ms: number }> };
  /** Master switch for every overlay trigger in the backend. */
  set_overlays_enabled: { args: { enabled: boolean }; result: null };
  set_relic_pick_enabled: { args: { enabled: boolean }; result: null };
  set_relic_reward_enabled: { args: { enabled: boolean }; result: null };
  set_riven_enabled: { args: { enabled: boolean }; result: null };
  /** Only the overlay key opens an overlay; EE.log lines still close one. */
  set_overlay_manual: { args: { enabled: boolean }; result: null };
  /** The key that shows or hides the overlays, as a Windows virtual-key code (0 for none). */
  set_overlay_key: { args: { vk: number }; result: null };
  /** The two keys (virtual-key codes) that answer the testing prompt; they must differ. */
  set_testing_keys: { args: { correct: number; wrong: number }; result: null };
  /** How many reported testing flows wait for an export. */
  test_report_flows: { args: undefined; result: number };
  /** Writes every reported testing flow into one zip in Downloads and returns its path. */
  export_test_report: { args: undefined; result: string };
  /** Removes every reported testing flow without writing a report. */
  discard_test_report: { args: undefined; result: null };
  /** Save the screen title capture on each overlay key press, shown in the activity console. */
  set_overlay_key_capture: { args: { enabled: boolean }; result: null };
  set_overlay_screenshot: { args: { enabled: boolean }; result: null };
  /** Save the game frame with the areas each read uses outlined. */
  set_overlay_areas: { args: { enabled: boolean }; result: null };
  /** A saved screen capture as .bmp bytes, by file name. */
  get_capture: { args: { name: string }; result: ArrayBuffer };
  /** Places and shows the relic pick window (no payload): previews and offset changes. */
  show_relic_pick_window: { args: undefined; result: null };
  /** Takes the relic pick window off screen; outside the game it is closed. */
  park_relic_pick_window: { args: undefined; result: null };
  /** Places the status line at the top centre of the game window. */
  show_overlay_status_window: { args: undefined; result: null };
  /** Takes the status line off screen once it has nothing to show; outside the game it is closed. */
  park_overlay_status_window: { args: undefined; result: null };
  /** This overlay window listens for events; the backend sends a new window nothing before it. */
  overlay_window_ready: { args: undefined; result: null };
  overlay_closed: { args: undefined; result: null };
  overlay_rendered: { args: { overlay: "relic_pick" | "relic_reward" | "riven"; view: number; summary: string }; result: null };
  /** Runs a riven check: a new roll on the riven screen, or the riven screen opened as by the overlay key. */
  check_riven: { args: undefined; result: null };
  /** Places and shows the riven window (no view): the Settings preview. */
  show_riven_window: { args: undefined; result: null };
  /** Takes the riven window off screen; outside the game it is closed. */
  hide_riven_window: { args: undefined; result: null };
  /** The player dropped this overlay window after dragging it from here (physical px): snap it and save its offset. */
  overlay_dropped: { args: { fromX: number; fromY: number }; result: null };
  /** Appends "[FE] msg" to the overlay session log (Settings → Debugging → Overlay log). */
  log_relic_fe: { args: { msg: string }; result: null };
  /** Logs a link that was not opened and why. */
  log_refused_link: { args: { link: string; reason: string }; result: null };
  // ── Diagnostics (Settings → Debugging, Settings → Console) ──
  /** The most recent log entries, oldest first (activity console); new ones follow as diag-entry events. */
  get_recent_logs: { args: { limit?: number }; result: LogEntry[] };
  /** Removes diagnostic logs, OCR captures and test data not yet saved as a report, then starts a fresh active-session log. */
  remove_logs: { args: undefined; result: null };
  /** Writes the diagnostics zip (logs, system facts, settings; redacted) and returns its path. */
  export_diagnostics: { args: { parts: DiagnosticsParts }; result: string };
  /** Opens Explorer with an exported diagnostics zip selected. */
  show_diagnostics_export: { args: { path: string }; result: null };
}

export type CommandName = keyof CommandMap;
export type CommandArgs<C extends CommandName> = CommandMap[C]["args"];
export type CommandResult<C extends CommandName> = CommandMap[C]["result"];

// Compile-time check: every entry has IPC-compatible arguments.
type AssertSpecs<T extends Record<CommandName, CommandSpec>> = T;
export type CheckedCommandMap = AssertSpecs<CommandMap>;

/** Which parts go into a diagnostics export; the user picks them before exporting. */
export type DiagnosticsParts = { system: boolean; settings: boolean; activity: boolean; logs: boolean };
