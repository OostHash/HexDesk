//! The worldstate commands: the state as it stands now and the fissures the
//! player watches.

use serde_json::Value;
use tauri::State;

use crate::app::state::AppState;
use crate::runtime::worldstate::{parse_worldstate, parsed_worldstate};

/// The worldstate as it stands now, with the news. Fails until the first
/// worldstate was fetched.
#[tauri::command]
pub(crate) async fn fetch_worldstate(state: State<'_, AppState>) -> Result<Value, String> {
    let raw = state
        .worldstate
        .raw()
        .ok_or("The worldstate has not been loaded yet")?;
    let names = state.worldstate.names();
    let news = state.worldstate.news();
    let catalogue = state.catalogue.current();
    tokio::task::spawn_blocking(move || {
        let mut result = parse_worldstate(&raw, &names, &catalogue);
        if let Some(obj) = result.as_object_mut() {
            let news = news.map_or_else(|| Value::Array(Vec::new()), |n| n.as_ref().clone());
            obj.insert("news".to_string(), news);
        }
        result
    })
    .await
    .map_err(|e| format!("task error: {e}"))
}

/// The active fissures the saved watches match, Lith first. Empty until the
/// first worldstate was fetched.
#[tauri::command]
pub(crate) fn get_watched_fissures(
    state: State<'_, AppState>,
) -> Vec<hexdesk_worldstate::ActiveFissure> {
    let Some(worldstate) = parsed_worldstate(&state) else {
        return Vec::new();
    };
    let settings = state.settings.snapshot();
    let watches = hexdesk_worldstate::watches_from(settings.get("fissureWatches"));
    hexdesk_worldstate::watched_fissures(
        &hexdesk_worldstate::active_fissures(&worldstate),
        &watches,
    )
}
