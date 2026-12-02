//! Observation command adapters.

use std::sync::atomic::Ordering;

use hexdesk_persist::load_player_state;
use tauri::State;

use crate::app::state::AppState;
use crate::runtime;

#[tauri::command]
pub(crate) async fn start_monitor(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    runtime::observation::start(&app, state.inner())
}

#[tauri::command]
pub(crate) fn stop_monitor(state: State<AppState>) {
    state.monitor_active.store(false, Ordering::SeqCst);
}

#[tauri::command]
pub(crate) fn poke_scan(state: State<AppState>) {
    state.force_pid_check.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub(crate) fn set_relic_pick_enabled(state: State<AppState>, enabled: bool) {
    state
        .relic_pick_overlay_enabled
        .store(enabled, Ordering::SeqCst);
    crate::runtime::overlays::sync_switches(&state);
}

#[tauri::command]
pub(crate) fn set_relic_reward_enabled(state: State<AppState>, enabled: bool) {
    state
        .relic_reward_overlay_enabled
        .store(enabled, Ordering::SeqCst);
    crate::runtime::overlays::sync_switches(&state);
}

#[tauri::command]
pub(crate) fn set_overlay_manual(state: State<AppState>, enabled: bool) {
    state.overlay_manual.store(enabled, Ordering::SeqCst);
    crate::runtime::overlays::sync_switches(&state);
}

#[tauri::command]
pub(crate) fn set_riven_enabled(state: State<AppState>, enabled: bool) {
    state.riven_overlay_enabled.store(enabled, Ordering::SeqCst);
    crate::runtime::overlays::sync_switches(&state);
}

#[tauri::command]
pub(crate) fn set_overlays_enabled(state: State<AppState>, enabled: bool) {
    state.overlays_enabled.store(enabled, Ordering::SeqCst);
    crate::runtime::overlays::sync_switches(&state);
}

#[tauri::command]
pub(crate) fn get_monitor_status(state: State<AppState>) -> bool {
    state.monitor_active.load(Ordering::SeqCst)
}

/// Returns the rivens from the stored player state without blocking the UI.
#[tauri::command]
pub(crate) async fn get_rivens(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<hexdesk_blob::BlobRivenEntry>, String> {
    let path = state.inventory_state_cache_path.clone();
    tauri::async_runtime::spawn_blocking(move || load_player_state(&path).rivens)
        .await
        .map_err(|error| error.to_string())
}

/// Forgets durable and in-memory observation state.
#[tauri::command]
pub(crate) fn clear_cache(state: State<AppState>) -> Result<(), String> {
    let database = state.database.lock().map_err(|error| error.to_string())?;
    database
        .clear_quantity_changes()
        .map_err(|error| error.to_string())?;
    drop(database);

    state
        .current_quantities
        .lock()
        .map_err(|error| error.to_string())?
        .clear();
    state
        .unique_quantities
        .lock()
        .map_err(|error| error.to_string())?
        .clear();
    state
        .current_mods
        .lock()
        .map_err(|error| error.to_string())?
        .clear();

    let _ = std::fs::remove_file(&state.quantities_cache_path);
    let _ = std::fs::remove_file(&state.inventory_state_cache_path);
    let _ = std::fs::remove_file(crate::runtime::observation::scan_state_path(
        &state.inventory_state_cache_path,
    ));

    Ok(())
}
