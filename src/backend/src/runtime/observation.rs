//! Supervises the memory-monitor worker.

use std::sync::atomic::Ordering;

use crate::app::state::AppState;
use crate::{blob_capture, monitor};

/// Starts the inventory scan loop unless it is already running.
pub(crate) fn start(app: &tauri::AppHandle, state: &AppState) -> Result<(), String> {
    if state.monitor_active.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let catalog = {
        let catalogue = state.catalogue();
        monitor::build_monitor_catalog(&catalogue.items, &state.corrections)
    };

    let flag = state.monitor_active.clone();
    let (blob_tx, blob_rx) = std::sync::mpsc::channel::<hexdesk_blob::BlobRead>();

    blob_capture::spawn_blob_capture_thread(
        blob_capture::BlobCaptureDeps {
            app: app.clone(),
            flag: flag.clone(),
            db_path: state.db_path.clone(),
            inventory_state_cache_path: state.inventory_state_cache_path.clone(),
            shared_quantities: state.current_quantities.clone(),
            shared_unique: state.unique_quantities.clone(),
            shared_mods: state.current_mods.clone(),
            shared_crafting: state.current_crafting.clone(),
            game_running: state.game_running.clone(),
            blob_rx,
            blob_tx,
        },
        catalog,
    );

    // The EE.log tailer runs for the whole application lifetime; only its
    // relic-reward OCR trigger follows the memory scanner's on/off state.
    Ok(())
}
