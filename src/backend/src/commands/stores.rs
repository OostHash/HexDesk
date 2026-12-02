//! Store commands: the syndicate stores and dojo research labs, built by
//! `hexdesk-data` from the catalogue and what the player owns.

use hexdesk_data::Store;
use tauri::State;

use crate::app::state::AppState;

#[tauri::command]
pub(crate) fn get_syndicate_stores(state: State<AppState>) -> Vec<Store> {
    let holdings = crate::commands::items::holdings(&state);
    hexdesk_data::syndicate_stores(&state.catalogue.current(), &holdings)
}

#[tauri::command]
pub(crate) fn get_research_lab_stores(state: State<AppState>) -> Vec<Store> {
    let holdings = crate::commands::items::holdings(&state);
    hexdesk_data::research_lab_stores(&state.catalogue.current(), &holdings)
}
