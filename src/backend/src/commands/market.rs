//! Market commands: prices and the price queue, the warframe.market session
//! and login, orders, Riven auctions and the stored auction ids.

use std::collections::HashMap;
use std::collections::HashSet;

use tauri::{Manager, State};

use crate::app::state::AppState;
use crate::runtime::market::client::{to_wfm_slug, WfmItem, WfmRivenAttribute, WfmTopItem};
use hexdesk_diag::{DiagError, Kind, Source};
use hexdesk_market::{check_auction_prices, entries, entry_of, MarketEntry};
use hexdesk_model::{ItemId, NameMatch};
use hexdesk_persist::atomic_write;

#[tauri::command]
pub(crate) fn start_wfm_queue(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    crate::runtime::market::queue::start(app, state.inner())
}

/// Queues uncached slugs for normal-priority price lookup.
#[tauri::command]
pub(crate) fn wfm_queue_prices(state: State<'_, AppState>, url_names: Vec<String>) {
    queue_prices(&state, url_names);
}

/// Queues the prices of every prime set and its parts, sets with a part
/// owned first. Returns the slugs that now wait for a price.
#[tauri::command]
pub(crate) fn wfm_queue_set_prices(state: State<'_, AppState>) -> Vec<String> {
    let sets = crate::commands::items::get_prime_sets(state.clone());
    queue_prices(&state, hexdesk_data::price_queue_order(&sets))
}

/// Adds the slugs without a current price to the price queue, each once,
/// and returns the slugs that wait for a price.
fn queue_prices(state: &AppState, url_names: Vec<String>) -> Vec<String> {
    let mut queue = state
        .market
        .price_queue
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let store = state
        .market
        .prices
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let now = crate::app::clock::now_unix();
    let mut queued: HashSet<String> = queue.iter().cloned().collect();
    let mut waiting = Vec::new();
    for slug in url_names {
        if store.get(&slug, now).is_some() {
            continue;
        }
        if queued.insert(slug.clone()) {
            queue.push_back(slug.clone());
        }
        waiting.push(slug);
    }
    waiting
}

/// Forces a fresh lookup for one foreground item.
#[tauri::command]
pub(crate) fn wfm_queue_price_priority(state: State<'_, AppState>, url_name: String) {
    state
        .market
        .prices
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .forget(&url_name);
    state
        .market
        .priority_queue
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .push_front(url_name);
}

/// Returns every current live or bulk price by market slug.
#[tauri::command]
pub(crate) fn wfm_get_cached_prices(state: State<'_, AppState>) -> HashMap<String, Option<u32>> {
    state
        .market
        .prices
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .current(crate::app::clock::now_unix())
}

/// Fetches the bulk prices again, whether or not they changed.
#[tauri::command]
pub(crate) async fn refresh_bulk_prices(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::runtime::market::bulk::refresh(&app, true))
        .await
        .map_err(|error| error.to_string())?
}

/// Returns the cached top ten market items and starts a refresh when needed.
#[tauri::command]
pub(crate) async fn get_wfm_top_items(app: tauri::AppHandle) -> Result<Vec<WfmTopItem>, String> {
    crate::runtime::market::top::list(app).await
}

/// A failure inside HexDesk itself: a worker task that stopped or a poisoned
/// lock.
fn internal_error<E: std::fmt::Display>(e: E) -> DiagError {
    DiagError::new(
        Source::Market,
        Kind::Internal,
        "warframe.market request stopped inside HexDesk",
    )
    .caused_by_text(e)
    .log()
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RivenAuctionParams {
    weapon_url_name: String,
    riven_name: String,
    mastery_level: u32,
    mod_rank: u8,
    re_rolls: u32,
    polarity: String,
    attributes: Vec<WfmRivenAttribute>,
    starting_price: u32,
    buyout_price: Option<u32>,
    minimal_reputation: u32,
    note: String,
    visible: bool,
    is_direct_sell: bool,
}

// ─── Warframe.market ──────────────────────────────────────────────────────────

// ─── Warframe.market trading ──────────────────────────────────────────────────
// The WFM client lives in `src/backend/src/runtime/market/client/`; the
// command handlers below are thin adapters over `state.market.client`. Session
// acquisition (this login webview) and keyring persistence stay here at the
// Tauri boundary.

/// Runs `work` on a worker thread. Every command that sends a warframe.market
/// request goes through here: it waits for the answer and for the site's rate
/// limit, and Tauri runs a command that is not async on the thread that draws
/// the window.
async fn on_worker<T: Send + 'static>(
    app: tauri::AppHandle,
    work: impl FnOnce(&AppState) -> Result<T, DiagError> + Send + 'static,
) -> Result<T, DiagError> {
    tauri::async_runtime::spawn_blocking(move || work(app.state::<AppState>().inner()))
        .await
        .map_err(internal_error)?
}

/// Use the stored refresh token to silently get a new access token.
#[tauri::command]
pub(crate) async fn wfm_refresh_token(app: tauri::AppHandle) -> Result<(), DiagError> {
    on_worker(app, move |state| state.market.client.refresh()).await
}

/// Logs in to warframe.market and opens the connection; with `remember` the
/// session is saved for the next start. Returns the session. The token never
/// leaves the backend.
#[tauri::command]
pub(crate) async fn wfm_login(
    app: tauri::AppHandle,
    email: String,
    password: String,
    remember: bool,
) -> Result<crate::runtime::market::presence::SessionView, DiagError> {
    tokio::task::spawn_blocking(move || {
        crate::runtime::market::presence::login(&app, &email, &password, remember)
    })
    .await
    .map_err(internal_error)?
}

/// An item's market for the item window: the order book (only `mod_rank`
/// when set), price history, 48-hour median and the prices the order form
/// starts at.
#[tauri::command]
pub(crate) async fn wfm_get_item_market(
    app: tauri::AppHandle,
    url_name: String,
    mod_rank: Option<u32>,
) -> Result<hexdesk_market::book::ItemMarket, DiagError> {
    on_worker(app, move |state| {
        state.market.client.item_market(&url_name, mod_rank)
    })
    .await
}

/// Logs out of warframe.market and forgets the saved session.
#[tauri::command]
pub(crate) async fn wfm_logout(app: tauri::AppHandle) -> Result<(), DiagError> {
    tokio::task::spawn_blocking(move || crate::runtime::market::presence::logout(&app))
        .await
        .map_err(internal_error)?
}

/// The current session, or None when logged out.
#[tauri::command]
pub(crate) fn wfm_get_session(
    state: State<AppState>,
) -> Option<crate::runtime::market::presence::SessionView> {
    crate::runtime::market::presence::session(&state)
}

/// The player's own buy and sell orders, typed and named, with whether each
/// is a riven order.
#[tauri::command]
pub(crate) async fn wfm_get_orders(
    app: tauri::AppHandle,
) -> Result<Vec<hexdesk_market::orders::MyOrder>, DiagError> {
    on_worker(app, move |state| {
        state.market.client.my_orders(&state.market.index())
    })
    .await
}

/// Sets the status the player chose: "online", "ingame" or "invisible". A
/// visible status lasts as long as the player chose to keep it. HexDesk
/// closes the connection after warframe.market confirms Invisible.
#[tauri::command]
pub(crate) async fn wfm_set_status(app: tauri::AppHandle, status: String) -> Result<(), DiagError> {
    // Waiting for warframe.market's answer blocks; run it off the async
    // runtime.
    tokio::task::spawn_blocking(move || crate::runtime::market::presence::set_status(&app, &status))
        .await
        .map_err(internal_error)?
}

/// Saves how long a status the player chooses lasts, in minutes (30, 60, 120
/// or 240), or while HexDesk is connected when `minutes` is null, and gives
/// the current status that duration.
#[tauri::command]
pub(crate) async fn wfm_set_keep_status(
    app: tauri::AppHandle,
    minutes: Option<u32>,
) -> Result<(), DiagError> {
    tokio::task::spawn_blocking(move || {
        crate::runtime::market::presence::set_keep_status(&app, minutes)
    })
    .await
    .map_err(internal_error)?
}

/// Get the internal WFM item ID for a URL slug (needed to create orders).
/// Also returns `modMaxRank` from the local WFCD item cache when the item is a mod,
/// so the frontend never needs a second network request to detect this.
#[tauri::command]
pub(crate) async fn wfm_get_item_info(
    app: tauri::AppHandle,
    url_name: String,
) -> Result<serde_json::Value, DiagError> {
    on_worker(app, move |state| {
        let mut data = state.market.client.item_info(&url_name)?;

        // The highest rank of a mod or arcane, from the catalogue item the slug
        // belongs to. Orders for these need a rank.
        if let Some(id) = state.market.index().id_of_slug(&url_name).cloned() {
            let max_rank = state
                .catalogue
                .current()
                .items
                .iter()
                .find(|item| ItemId::from_path(&item.unique_name) == id)
                .and_then(|item| item.fusion_limit);
            if let Some(max_rank) = max_rank {
                data["modMaxRank"] = serde_json::json!(max_rank);
            }
        }

        Ok(data)
    })
    .await
}

/// Create a new buy or sell order. `mod_rank` must be set for mods — WFM returns 400 without it.
#[tauri::command]
pub(crate) async fn wfm_create_order(
    app: tauri::AppHandle,
    item_id: String,
    order_type: String,
    platinum: u32,
    quantity: u32,
    visible: bool,
    mod_rank: Option<u32>,
) -> Result<serde_json::Value, DiagError> {
    on_worker(app, move |state| {
        state.market.client.create_order(
            &item_id,
            &order_type,
            platinum,
            quantity,
            visible,
            mod_rank,
        )
    })
    .await
}

/// Update an existing order's price, quantity, or visibility.
#[tauri::command]
pub(crate) async fn wfm_update_order(
    app: tauri::AppHandle,
    order_id: String,
    platinum: u32,
    quantity: u32,
    visible: bool,
) -> Result<serde_json::Value, DiagError> {
    on_worker(app, move |state| {
        state
            .market
            .client
            .update_order(&order_id, platinum, quantity, visible)
    })
    .await
}

/// Delete an order.
#[tauri::command]
pub(crate) async fn wfm_delete_order(
    app: tauri::AppHandle,
    order_id: String,
) -> Result<(), DiagError> {
    on_worker(app, move |state| {
        state.market.client.delete_order(&order_id)
    })
    .await
}

/// Undoes an automatic change to a sell order after a sale.
#[tauri::command]
pub(crate) async fn wfm_revert_listing(
    state: State<'_, AppState>,
    revert_info: hexdesk_market::sale::RevertInfo,
) -> Result<(), DiagError> {
    let wfm = state.market.client.clone();
    tokio::task::spawn_blocking(move || crate::runtime::market::sales::revert(&wfm, &revert_info))
        .await
        .map_err(internal_error)?
}

/// The trade whispers of this run, oldest first.
#[tauri::command]
pub(crate) fn get_whispers(state: State<'_, AppState>) -> Vec<hexdesk_market::TradeWhisper> {
    state.market.whispers.list()
}

/// Removes one whisper from the inbox.
#[tauri::command]
pub(crate) fn dismiss_whisper(app: tauri::AppHandle, id: u64) {
    crate::runtime::market::whispers::update(&app, |inbox| inbox.dismiss(id));
}

/// Removes every whisper from `player`, as after a sale logged by hand.
#[tauri::command]
pub(crate) fn dismiss_player_whispers(app: tauri::AppHandle, player: String) {
    crate::runtime::market::whispers::update(&app, |inbox| inbox.dismiss_from(&player));
}

/// Empties the inbox.
#[tauri::command]
pub(crate) fn clear_whispers(app: tauri::AppHandle) {
    crate::runtime::market::whispers::update(&app, |inbox| inbox.clear());
}

/// The order change of whisper `id` was undone, so it has nothing left to undo.
#[tauri::command]
pub(crate) fn clear_whisper_revert(app: tauri::AppHandle, id: u64) {
    crate::runtime::market::whispers::update(&app, |inbox| inbox.clear_revert(id));
}

/// Complete part or all of an order and record the transaction on WFM.
#[tauri::command]
pub(crate) async fn wfm_close_order(
    app: tauri::AppHandle,
    order_id: String,
    quantity: u32,
) -> Result<serde_json::Value, DiagError> {
    on_worker(app, move |state| {
        state.market.client.close_order(&order_id, quantity)
    })
    .await
}

/// Post a revealed riven as an auction on warframe.market.
#[tauri::command]
pub(crate) async fn wfm_create_riven_auction(
    app: tauri::AppHandle,
    params: RivenAuctionParams,
) -> Result<serde_json::Value, DiagError> {
    on_worker(app, move |state| {
        auction_prices(
            params.starting_price,
            params.buyout_price,
            params.is_direct_sell,
        )?;
        let json = state.market.client.create_riven_auction(
            &params.weapon_url_name,
            &params.riven_name,
            params.mastery_level,
            params.mod_rank,
            params.re_rolls,
            &params.polarity,
            &params.attributes,
            params.starting_price,
            params.buyout_price,
            params.minimal_reputation,
            &params.note,
            params.visible,
            params.is_direct_sell,
        )?;
        record_new_auction_id(state, &json);
        Ok(json)
    })
    .await
}

/// Fetch the current user's active riven auctions from warframe.market.
/// Tries v2 /auctions/my first (returns all including hidden); falls back to the v1 profile
/// endpoint which only returns visible auctions.
#[tauri::command]
pub(crate) async fn wfm_get_my_riven_auctions(
    state: tauri::State<'_, AppState>,
) -> Result<serde_json::Value, DiagError> {
    let stored_ids = state
        .market
        .auction_ids
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let wfm = state.market.client.clone();
    tauri::async_runtime::spawn_blocking(move || wfm.my_riven_auctions(&stored_ids))
        .await
        .map_err(internal_error)?
}

fn save_auction_ids(state: &AppState) {
    // Held while writing, so two changes at once cannot store the older list.
    let ids = state
        .market
        .auction_ids
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Ok(json) = serde_json::to_string(&*ids) {
        let _ = atomic_write(&state.market.auction_ids_path, json.as_bytes());
    }
}

/// Record a newly created auction's id so hidden auctions survive restarts.
/// HexDesk-created auctions can be hidden, and the WFM profile endpoint only
/// lists visible ones, so their ids are the only way to fetch them back.
fn record_new_auction_id(state: &AppState, json: &serde_json::Value) {
    if let Some(id) = json["payload"]["auction"]["id"].as_str() {
        let mut ids = state
            .market
            .auction_ids
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !ids.contains(&id.to_string()) {
            ids.push(id.to_string());
            drop(ids);
            save_auction_ids(state);
        }
    }
}

/// Switch a riven auction between Auction and Direct Sale types.
/// The close-and-recreate lives in `Wfm`; here we reconcile the stored auction
/// ids — drop the closed one, record its replacement, or the old listing made
/// again when the switch failed.
#[tauri::command]
pub(crate) async fn wfm_switch_riven_type(
    app: tauri::AppHandle,
    auction_id: String,
    new_is_direct_sell: bool,
    starting_price: u32,
    buyout_price: Option<u32>,
    visible: bool,
) -> Result<serde_json::Value, DiagError> {
    on_worker(app, move |state| {
        auction_prices(starting_price, buyout_price, new_is_direct_sell)?;
        let switched = state.market.client.switch_riven_type(
            &auction_id,
            new_is_direct_sell,
            starting_price,
            buyout_price,
            visible,
        );
        let (closed, listed) = match &switched {
            Ok(json) => (true, Some(json)),
            Err(failed) => (failed.closed, failed.restored.as_ref()),
        };
        if closed {
            state
                .market
                .auction_ids
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|id| id != &auction_id);
            save_auction_ids(state);
        }
        if let Some(json) = listed {
            record_new_auction_id(state, json);
        }
        switched.map_err(|failed| failed.error)
    })
    .await
}

/// Delete a riven auction via the /close endpoint.
#[tauri::command]
pub(crate) async fn wfm_delete_auction(
    app: tauri::AppHandle,
    auction_id: String,
) -> Result<(), DiagError> {
    on_worker(app, move |state| {
        state.market.client.delete_auction(&auction_id)?;
        state
            .market
            .auction_ids
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|id| id != &auction_id);
        save_auction_ids(state);
        Ok(())
    })
    .await
}

/// Update a riven auction's starting price, buyout price, and visibility.
/// Sends PUT /v1/auctions/entry/{id}. Pass buyout_price=None to clear the buyout.
#[tauri::command]
pub(crate) async fn wfm_update_auction(
    app: tauri::AppHandle,
    auction_id: String,
    starting_price: u32,
    buyout_price: Option<u32>,
    visible: bool,
) -> Result<(), DiagError> {
    on_worker(app, move |state| {
        // A direct sale is saved with its price as both prices, which the
        // auction rule accepts too.
        auction_prices(starting_price, buyout_price, false)?;
        state
            .market
            .client
            .update_auction(&auction_id, starting_price, buyout_price, visible)
    })
    .await
}

/// Refuses prices warframe.market should not get, with the reason the form
/// shows.
fn auction_prices(starting: u32, buyout: Option<u32>, direct: bool) -> Result<(), DiagError> {
    check_auction_prices(starting, buyout, direct)
        .map_err(|error| DiagError::new(Source::Market, Kind::Invalid, error.message()))
}

/// Toggle visibility of a riven auction (visible / hidden).
#[tauri::command]
pub(crate) async fn wfm_set_auction_visible(
    app: tauri::AppHandle,
    auction_id: String,
    visible: bool,
) -> Result<(), DiagError> {
    on_worker(app, move |state| {
        state
            .market
            .client
            .set_auction_visible(&auction_id, visible)
    })
    .await
}

/// Fetch warframe.market item list using v2 API (v1 /items returns 404).
#[tauri::command]
pub(crate) async fn fetch_wfm_items(app: tauri::AppHandle) -> Result<Vec<WfmItem>, DiagError> {
    on_worker(app, move |state| state.market.client.items()).await
}

/// The market entry of every catalogue item warframe.market lists, by
/// unique name.
#[tauri::command]
pub(crate) fn get_market_items(state: State<AppState>) -> HashMap<String, MarketEntry> {
    entries(&state.catalogue.current(), &state.market.index())
}

/// The market price of an item by display name, from the price store or
/// fetched; the overlay and the main window share the store.
/// Returns None when the item is not listed on warframe.market.
#[tauri::command]
pub(crate) async fn get_item_price(
    app: tauri::AppHandle,
    item_name: String,
) -> Result<Option<u32>, DiagError> {
    on_worker(app, move |state| {
        // The item the name belongs to, and the market item that is. A name the
        // catalogue does not know falls back to the slug its words would make.
        let catalogue = state.catalogue.current();
        let matched = catalogue.resolve_name(&item_name);
        match &matched {
            NameMatch::Known(_) => {}
            NameMatch::Ambiguous(ids) => tracing::debug!(
                target: "hexdesk::catalogue",
                name = item_name,
                candidates = ids.len(),
                chosen = %ids[0],
                "display name matches several items"
            ),
            NameMatch::Unknown => tracing::debug!(
                target: "hexdesk::catalogue",
                name = item_name,
                "display name matches no item"
            ),
        }
        let unique = matched.first().map(ToString::to_string);
        let known_slug = unique.as_deref().map(|u| {
            entry_of(&catalogue, &state.market.index(), u).and_then(|e| e.item.map(|m| m.slug))
        });
        let slug = match known_slug {
            Some(Some(slug)) => slug,
            // A catalogue item warframe.market does not list has no price.
            Some(None) => return Ok(None),
            None => to_wfm_slug(&item_name),
        };

        if let Some(stored) = state
            .market
            .prices
            .lock()
            .map_err(internal_error)?
            .get(&slug, crate::app::clock::now_unix())
        {
            return Ok(stored.plat);
        }

        // For a name the catalogue does not know, only strip "_blueprint", never
        // append it: a prime component's name carries "Blueprint" while the
        // market lists it without, but a frame must not be priced as its
        // blueprint.
        let price = state.market.client.price_for_slug(&slug)?.or_else(|| {
            if unique.is_some() {
                return None;
            }
            slug.strip_suffix("_blueprint")
                .and_then(|base| state.market.client.price_for_slug(base).unwrap_or(None))
        });
        state
            .market
            .prices
            .lock()
            .map_err(internal_error)?
            .set_live(slug, price, crate::app::clock::now_unix());
        crate::runtime::market::save_price_store(&state.market.prices_path, &state.market.prices);

        Ok(price)
    })
    .await
}
