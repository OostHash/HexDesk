//! The catalogue command: rebuilding the catalogue from its sources.

use crate::runtime::catalogue as catalogue_runtime;

/// Rebuilds the catalogue. `force`, or a catalogue that is incomplete, ignores
/// the stored ETags. Returns the number of items.
#[tauri::command]
pub(crate) async fn fetch_item_list(
    app: tauri::AppHandle,
    force: Option<bool>,
) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        catalogue_runtime::refresh_for_command(&app, force.unwrap_or(false))
    })
    .await
    .map_err(|error| error.to_string())?
}
