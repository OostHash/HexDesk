//! Inventory scan commands: starting and stopping the scan loop, the rivens
//! from the stored player state, and forgetting what scans recorded.

use std::sync::atomic::Ordering;

use hexdesk_persist::load_player_state;
use tauri::State;

use crate::app::state::AppState;
use crate::runtime;

/// Starts the inventory scan loop.
#[tauri::command]
pub(crate) async fn start_monitor(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    runtime::scan::start(&app, state.inner())
}

/// Stops the inventory scan loop.
#[tauri::command]
pub(crate) fn stop_monitor(state: State<AppState>) {
    state.inventory.active.store(false, Ordering::SeqCst);
}

/// Asks the game-presence supervisor to look for the game now.
#[tauri::command]
pub(crate) fn poke_scan(state: State<AppState>) {
    state.game.look_now.store(true, Ordering::SeqCst);
}

/// Whether the inventory scan loop runs.
#[tauri::command]
pub(crate) fn get_monitor_status(state: State<AppState>) -> bool {
    state.inventory.active.load(Ordering::SeqCst)
}

/// Returns the rivens from the stored player state without blocking the UI.
#[tauri::command]
pub(crate) async fn get_rivens(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<hexdesk_blob::BlobRivenEntry>, String> {
    let path = state.inventory.state_path.clone();
    tauri::async_runtime::spawn_blocking(move || load_player_state(&path).rivens)
        .await
        .map_err(|error| error.to_string())
}

/// Forgets durable and in-memory scan state.
#[tauri::command]
pub(crate) fn clear_cache(state: State<AppState>) -> Result<(), String> {
    let database = state.database.lock().map_err(|error| error.to_string())?;
    database
        .clear_quantity_changes()
        .map_err(|error| error.to_string())?;
    drop(database);

    state
        .inventory
        .quantities
        .lock()
        .map_err(|error| error.to_string())?
        .clear();
    state
        .inventory
        .unique
        .lock()
        .map_err(|error| error.to_string())?
        .clear();
    state
        .inventory
        .mods
        .lock()
        .map_err(|error| error.to_string())?
        .clear();

    let _ = std::fs::remove_file(&state.inventory.quantities_path);
    let _ = std::fs::remove_file(&state.inventory.state_path);
    let _ = std::fs::remove_file(crate::runtime::scan::scan_state_path(
        &state.inventory.state_path,
    ));

    Ok(())
}
