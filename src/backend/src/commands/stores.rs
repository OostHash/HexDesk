//! Store commands: the syndicate stores and dojo research labs, built by
//! `hexdesk-data` from the catalogue, what the player owns and the player's
//! standing.

use hexdesk_data::Store;
use tauri::State;

use crate::app::state::AppState;

#[tauri::command]
pub(crate) fn get_syndicate_stores(state: State<AppState>) -> Vec<Store> {
    let holdings = crate::commands::items::holdings(&state);
    let player = state.inventory.player();
    hexdesk_data::syndicate_stores(
        &state.catalogue.current(),
        &holdings,
        &player.standing,
        jiff::Timestamp::now().as_millisecond(),
    )
}

#[tauri::command]
pub(crate) fn get_research_lab_stores(state: State<AppState>) -> Vec<Store> {
    let holdings = crate::commands::items::holdings(&state);
    hexdesk_data::research_lab_stores(&state.catalogue.current(), &holdings)
}
