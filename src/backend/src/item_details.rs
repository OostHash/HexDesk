//! Commands for item cards and the item info window: details of mods,
//! arcanes, weapons, warframes and companions from the catalogue snapshot.

use std::collections::HashMap;

use hexdesk_items::{CardMeta, ItemDetails};
use tauri::State;

use crate::app_state::AppState;

/// Details of one mod, arcane, weapon, warframe or companion; `None` for
/// other items.
#[tauri::command]
pub(crate) fn get_item_details(
    unique_name: String,
    state: State<'_, AppState>,
) -> Option<ItemDetails> {
    state.catalogue().details.get(&unique_name).cloned()
}

/// Card facts (rarity, polarity, compatibility, augment) of every mod and
/// arcane, by unique name.
#[tauri::command]
pub(crate) fn get_card_meta(state: State<'_, AppState>) -> HashMap<String, CardMeta> {
    state.catalogue().details.card_metas()
}
