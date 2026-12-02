//! Statistics commands: the inventory change log, tracked items and their
//! snapshots.

use tauri::State;

use crate::app::state::AppState;
use hexdesk_persist::{QuantityChange, SnapshotPoint, TrackedItem};

#[tauri::command]
pub(crate) fn get_change_log(
    state: State<AppState>,
    limit: i64,
) -> Result<Vec<QuantityChange>, String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    let ignored_paths: std::collections::HashSet<&str> = state
        .catalogue
        .corrections
        .iter()
        .filter(|(_, correction)| correction.category.as_deref() == Some("Ignored"))
        .map(|(path, _)| path.as_str())
        .collect();
    database
        .quantity_changes(limit)
        .map(|changes| {
            changes
                .into_iter()
                .filter(|change| !ignored_paths.contains(change.unique_name.as_str()))
                .collect()
        })
        .map_err(|e| e.to_string())
}

// ─── Tracked items / snapshots ───────────────────────────────────────────────

#[tauri::command]
pub(crate) fn get_tracked_items(state: State<AppState>) -> Result<Vec<TrackedItem>, String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    database.tracked_items().map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn add_tracked_item(
    state: State<AppState>,
    unique_name: String,
    display_name: String,
) -> Result<(), String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    database
        .add_tracked_item(&unique_name, &display_name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn remove_tracked_item(
    state: State<AppState>,
    unique_name: String,
) -> Result<(), String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    database
        .remove_tracked_item(&unique_name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn get_item_snapshots(
    state: State<AppState>,
    unique_name: String,
    days: Option<u32>,
) -> Result<Vec<SnapshotPoint>, String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    database
        .snapshots(&unique_name, days)
        .map_err(|e| e.to_string())
}
