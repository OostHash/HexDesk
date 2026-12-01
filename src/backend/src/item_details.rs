//! Commands for item cards, the item window and the lists: card facts of
//! mods and arcanes, the view of one item and the summaries of every listed
//! item (`src/backend/crates/data`).

use std::collections::HashMap;

use hexdesk_data::{Copies, Holdings, ItemSummary, ItemView};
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
    let player = state.player();
    let mastery = player
        .items
        .iter()
        .filter(|(_, item)| item.mastery_rank > 0)
        .map(|(id, item)| (id.to_string(), item.mastery_rank))
        .collect();
    let subsumed = player.consumed_suits().into_iter().collect();
    Holdings {
        quantities,
        mods,
        mastery,
        subsumed,
    }
}

/// One item as the item window shows it: details, copies owned, the relics
/// that drop it and the parts it is built from.
#[tauri::command]
pub(crate) fn get_item_view(unique_name: String, state: State<'_, AppState>) -> ItemView {
    hexdesk_data::item_view(&state.catalogue(), &holdings(&state), &unique_name)
}

/// Every item the lists show, with what the player owns of it and its
/// market slug.
#[tauri::command]
pub(crate) fn get_item_summaries(state: State<'_, AppState>) -> Vec<ItemSummary> {
    let slugs: HashMap<String, String> =
        crate::market::entries(&state.catalogue(), &state.market())
            .into_iter()
            .filter_map(|(id, entry)| entry.item.map(|item| (id, item.slug)))
            .collect();
    hexdesk_data::item_summaries(
        crate::catalogue::listed_items(&state),
        &holdings(&state),
        &slugs,
    )
}
