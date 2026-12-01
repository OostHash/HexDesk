//! Commands for item cards and the item window: card facts of mods and
//! arcanes, and the item window's view of one item
//! (`src/backend/crates/data`).

use std::collections::HashMap;

use hexdesk_data::{Copies, Holdings, ItemView};
use hexdesk_items::CardMeta;
use tauri::State;

use crate::app_state::AppState;

/// Card facts (rarity, polarity, compatibility, augment) of every mod and
/// arcane, by unique name.
#[tauri::command]
pub(crate) fn get_card_meta(state: State<'_, AppState>) -> HashMap<String, CardMeta> {
    state.catalogue().details.card_metas()
}

/// What the player owns now: the counts of the last scan with the rewards
/// since, unique items and mods.
fn holdings(state: &AppState) -> Holdings {
    let mut quantities = state
        .current_quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    for (path, &n) in state
        .unique_quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
    {
        quantities.entry(path.clone()).or_insert(n);
    }
    let mods: HashMap<String, Copies> = state
        .current_mods
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(path, mc)| {
            quantities.entry(path.clone()).or_insert(mc.total);
            let copies = Copies {
                total: mc.total,
                by_rank: mc.by_rank.iter().map(|(&r, &n)| (r, n)).collect(),
            };
            (path.clone(), copies)
        })
        .collect();
    Holdings { quantities, mods }
}

/// One item as the item window shows it: details, copies owned, the relics
/// that drop it and the parts it is built from.
#[tauri::command]
pub(crate) fn get_item_view(unique_name: String, state: State<'_, AppState>) -> ItemView {
    hexdesk_data::item_view(&state.catalogue(), &holdings(&state), &unique_name)
}
