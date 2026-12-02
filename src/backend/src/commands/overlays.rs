//! Overlay commands: which overlays are on, the overlay key, and what the
//! overlay windows report back to the overlay runtime.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::State;

use crate::app::state::AppState;
use crate::runtime;

/// Stores a switch and hands every switch to the overlay runtime.
fn switch(state: &AppState, flag: &AtomicBool, enabled: bool) {
    flag.store(enabled, Ordering::SeqCst);
    runtime::overlays::sync_switches(state);
}

#[tauri::command]
pub(crate) fn set_overlays_enabled(state: State<AppState>, enabled: bool) {
    switch(&state, &state.overlays.enabled, enabled);
}

#[tauri::command]
pub(crate) fn set_overlay_manual(state: State<AppState>, enabled: bool) {
    switch(&state, &state.overlays.manual, enabled);
}

#[tauri::command]
pub(crate) fn set_relic_pick_enabled(state: State<AppState>, enabled: bool) {
    switch(&state, &state.overlays.relic_pick, enabled);
}

#[tauri::command]
pub(crate) fn set_relic_reward_enabled(state: State<AppState>, enabled: bool) {
    switch(&state, &state.overlays.relic_reward, enabled);
}

#[tauri::command]
pub(crate) fn set_riven_enabled(state: State<AppState>, enabled: bool) {
    switch(&state, &state.overlays.riven, enabled);
}

/// Sets the overlay key and starts the global keyboard hook when needed.
#[tauri::command]
pub(crate) fn set_overlay_key(app: tauri::AppHandle, vk: u32) {
    runtime::input::set_overlay_key(app, vk);
}

/// Reports that the player closed an overlay with its close button.
#[tauri::command]
pub(crate) fn overlay_closed() {
    runtime::overlays::closed_by_player();
}

/// Reports that an overlay window drew a view: its overlay name
/// ("relic_pick"), the view number it was sent and a one-line summary of
/// what it shows.
#[tauri::command]
pub(crate) fn overlay_rendered(overlay: String, view: u64, summary: String) {
    runtime::overlays::rendered(&overlay, view, summary);
}

/// Runs a riven check: "Check Riven" in the app and "New roll" in the
/// overlay.
#[tauri::command]
pub(crate) fn check_riven() {
    runtime::overlays::check_riven();
}

/// Takes the last reward cards sent to the overlay. The overlay asks on
/// mount, so cards sent before it listened are not lost
/// (`src/frontend/src/screens/overlays/RelicRewardOverlay.tsx`).
#[tauri::command]
pub(crate) fn get_pending_relic_rewards(state: State<'_, AppState>) -> Option<serde_json::Value> {
    state.overlays.pending_rewards.lock().ok()?.take()
}
