//! Observation controls: starting the memory-monitor worker.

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
