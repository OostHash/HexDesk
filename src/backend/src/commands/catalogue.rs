//! The catalogue commands: rebuilding the catalogue from its sources.

use crate::runtime::catalogue as catalogue_runtime;

/// Rebuilds the catalogue. `force`, or a catalogue that is incomplete, ignores
/// the stored ETags. Returns the number of items.
#[tauri::command]
pub(crate) async fn fetch_item_list(
    app: tauri::AppHandle,
    force: Option<bool>,
) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        catalogue_runtime::refresh_now(&app, force.unwrap_or(false))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Empties the catalogue and downloads all of it again; the inventory stays.
/// When that fails, the catalogue from before is back. Returns the number of
/// items.
#[tauri::command]
pub(crate) async fn clear_catalogue(app: tauri::AppHandle) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || catalogue_runtime::clear_and_rebuild(&app))
        .await
        .map_err(|error| error.to_string())?
}
