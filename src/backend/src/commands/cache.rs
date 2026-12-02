//! Cache status and manual refresh commands.

use std::collections::HashMap;

use hexdesk_data::CacheStatus;
use tauri::State;

use crate::app::state::AppState;

#[tauri::command]
pub(crate) fn get_cache_statuses(state: State<'_, AppState>) -> HashMap<String, CacheStatus> {
    state.cache.statuses()
}

#[tauri::command]
pub(crate) fn refresh_all_caches() {
    crate::runtime::refresh::force_all();
}
