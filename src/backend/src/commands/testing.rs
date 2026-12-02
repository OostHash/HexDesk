//! Screen-reading test commands: the answer keys and the test report.

use crate::runtime;

/// Sets the keys that answer the testing prompt.
#[tauri::command]
pub(crate) fn set_testing_keys(correct: u32, wrong: u32) -> Result<(), String> {
    runtime::input::set_testing_keys(correct, wrong)
}

/// How many reported testing flows wait for an export.
#[tauri::command]
pub(crate) fn test_report_flows() -> usize {
    runtime::testing::kept()
}

/// Writes every reported testing flow into one zip in Downloads and returns
/// its path. Runs off the main thread, since writing the zip takes a moment.
#[tauri::command]
pub(crate) async fn export_test_report() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(runtime::overlays::export_test_report)
        .await
        .map_err(|error| error.to_string())?
}

/// Removes every reported testing flow without writing a report.
#[tauri::command]
pub(crate) async fn discard_test_report() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(runtime::overlays::discard_test_report)
        .await
        .map_err(|error| error.to_string())?
}
