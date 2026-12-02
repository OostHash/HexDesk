//! Relic Pick: gathers the player state the overlay needs and hands it to
//! `hexdesk_overlays::relic_pick`, which decides which relics to list.

use std::collections::HashMap;
use tauri::Manager;
use tracing::info;

use crate::app::state::AppState;

/// The relics of an era as the relic list shows them, such as "Meso V13";
/// every era for "ALL".
pub(crate) fn era_relic_names(era: &str, app: &tauri::AppHandle) -> Vec<String> {
    let catalogue = app.state::<AppState>().catalogue.current();
    hexdesk_overlays::relic_pick::era_relic_names(era, &catalogue.items)
}

/// The relics of an era the inventory says the player has, as the relic list
/// names them ("Meso V13").
pub(crate) fn owned_relic_names(era: &str, app: &tauri::AppHandle) -> Vec<String> {
    let state = app.state::<AppState>();
    let quantities = state
        .inventory
        .quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let items = state.catalogue.current();
    hexdesk_overlays::relic_pick::owned_relic_names(era, &items.items, &quantities)
}

/// The Relic Pick payload and the changes the screen made against the
/// inventory. The rules live in `hexdesk_overlays::relic_pick`; this gathers
/// what they need from the app.
pub(crate) fn build_relic_pick_payload(
    era: &str,
    app: &tauri::AppHandle,
    screen: Option<&hexdesk_overlays::read::relic_list::RelicList>,
) -> (
    serde_json::Value,
    Vec<hexdesk_overlays::relic_pick::ScreenChange>,
) {
    let state = app.state::<AppState>();
    let quantities = state
        .inventory
        .quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let catalogue = state.catalogue.current();
    // Reward name (lower-cased) → its current market price.
    let plat_prices: HashMap<String, u32> = {
        let item_prices = crate::commands::market::item_prices(&state);
        catalogue
            .items
            .iter()
            .filter_map(|item| {
                Some((
                    item.name.to_lowercase(),
                    *item_prices.get(&item.unique_name)?,
                ))
            })
            .collect()
    };

    // A reward counts as owned when the player has it or an item built with
    // it; the rules live in src/backend/crates/player.
    let player_catalogue = crate::commands::player::catalogue(app);
    let inventory = crate::commands::player::inventory(app);
    let is_owned = |item_name: &str| -> bool {
        hexdesk_player::sets::has_item_or_build(&player_catalogue, &inventory, item_name)
    };

    info!(
        "relic-pick payload: quantities={} relic_rewards={} wfcd_items={} plat_prices={}",
        quantities.len(),
        catalogue.relic_rewards.len(),
        catalogue.items.len(),
        plat_prices.len()
    );

    let pick = hexdesk_overlays::relic_pick::build(
        hexdesk_overlays::relic_pick::PickInput {
            era,
            items: &catalogue.items,
            relic_rewards: &catalogue.relic_rewards,
            quantities: &quantities,
            plat_prices: &plat_prices,
            screen,
        },
        is_owned,
    );
    info!(
        "relic-pick payload: {} relics built for era={era}",
        pick.relics
    );
    (pick.payload, pick.changes)
}
