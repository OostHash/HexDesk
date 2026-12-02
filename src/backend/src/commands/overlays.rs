//! Overlay input command adapters.

use crate::runtime;

/// Sets the overlay key and starts the global keyboard hook when needed.
#[tauri::command]
pub(crate) fn set_overlay_key(app: tauri::AppHandle, vk: u32) {
    runtime::input::set_overlay_key(app, vk);
}

/// Sets the keys that answer the testing prompt.
#[tauri::command]
pub(crate) fn set_testing_keys(correct: u32, wrong: u32) -> Result<(), String> {
    runtime::input::set_testing_keys(correct, wrong)
}
