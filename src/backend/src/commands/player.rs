//! Player commands: the counts, the account name, the Foundry jobs and the
//! Relic Reward cards built by `hexdesk-player` (`src/backend/crates/player`).

use std::collections::HashMap;

use hexdesk_model::ItemId;
use hexdesk_player::{Millis, RewardCard};
use tauri::{Manager, State};

use crate::app::state::AppState;

#[tauri::command]
pub(crate) fn get_current_quantities(state: State<AppState>) -> HashMap<String, i64> {
    state.inventory.counts()
}

#[tauri::command]
pub(crate) fn get_player_name(state: State<AppState>) -> Option<String> {
    state
        .inventory
        .account_name
        .lock()
        .ok()
        .and_then(|name| name.clone())
}

#[tauri::command]
pub(crate) fn get_current_crafting(state: State<AppState>) -> Vec<hexdesk_player::CraftingJob> {
    state
        .inventory
        .crafting
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

/// A time of day for log lines: "13:05:42".
pub(crate) fn time_of_day(at: Millis) -> String {
    jiff::Timestamp::from_millisecond(at)
        .map(|t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|_| at.to_string())
}

/// The Relic Reward cards for reward paths ("?:text" is OCR text that
/// matched no reward). Each card's counts and their sources are logged.
#[tauri::command]
pub(crate) fn get_reward_cards(app: tauri::AppHandle, paths: Vec<String>) -> Vec<RewardCard> {
    let state = app.state::<AppState>();
    let catalogue = state.catalogue.for_player();
    let inventory = state.inventory.for_player();
    paths
        .iter()
        .map(|path| {
            if let Some(text) = path.strip_prefix("?:") {
                let mut card = hexdesk_player::sets::reward_card(&catalogue, &inventory, path);
                card.name = text.to_string();
                return card;
            }
            if catalogue.item(path).is_none() {
                hexdesk_diag::info!(
                    relic_reward,
                    path = %ItemId::from_path(path),
                    "Reward path matches no catalogue item"
                );
            }
            let card = hexdesk_player::sets::reward_card(&catalogue, &inventory, path);
            hexdesk_diag::info!(relic_reward, "Reward card: {}", card.explain(&time_of_day));
            card
        })
        .collect()
}
