//! Tauri adapters for diagnostics: the activity-console feed, the export and
//! the cleanup of old debug output.

use std::cell::Cell;
use std::path::PathBuf;

use hexdesk_diag::diagnostics::{ExportParts, ExportRequest};
use hexdesk_diag::{info, DiagError, Entry, Kind, Source};
use tauri::{Emitter, State};

use crate::app::state::AppState;

/// The most recent log entries, oldest first: what the console shows when it
/// opens. New entries follow as `diag-entry` events.
#[tauri::command]
pub(crate) fn get_recent_logs(limit: Option<usize>) -> Vec<Entry> {
    hexdesk_diag::recent(limit.unwrap_or(usize::MAX))
}

/// Removes local diagnostic history, captures and test data not yet saved as
/// a report, while keeping logging active and leaving every setting unchanged.
#[tauri::command]
pub(crate) async fn remove_logs() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        crate::runtime::captures::remove_all()?;
        crate::runtime::overlays::remove_testing_data()?;
        let files = crate::app::logging::clear()?;
        info!(app, files, "Diagnostic logs and captures removed");
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

thread_local! {
    /// Set while an entry is being forwarded. Emitting can log in turn; those
    /// entries are not forwarded again, so forwarding never recurses.
    static FORWARDING: Cell<bool> = const { Cell::new(false) };
}

/// Sends every new log entry to the main window as a `diag-entry` event.
pub(crate) fn forward_entries_to(app: tauri::AppHandle) {
    let Some(collector) = hexdesk_diag::collector() else {
        return;
    };
    collector.set_listener(move |entry| {
        if FORWARDING.with(|f| f.replace(true)) {
            return;
        }
        // No window yet, or it closed: nothing to show the entry in.
        let _ = app.emit_to("main", crate::app::events::DIAG_ENTRY, entry);
        FORWARDING.with(|f| f.set(false));
    });
}

/// A line from an overlay window (App, relic overlay), so the overlay's own
/// view of a reward screen lands in the same log as the backend's.
#[tauri::command]
pub(crate) fn log_relic_fe(msg: String) {
    hexdesk_diag::debug!(overlay, window_message = %msg, "Overlay window reported");
}

/// The most characters of a refused link that reach the log.
const REFUSED_LINK_CHARS: usize = 200;

/// A link the frontend did not open, and why. The link can come from
/// downloaded data, so only its start is logged.
#[tauri::command]
pub(crate) fn log_refused_link(link: String, reason: String) {
    let link: String = link.chars().take(REFUSED_LINK_CHARS).collect();
    hexdesk_diag::warn!(app, link = %link, reason = %reason, "Link not opened");
}

/// Creates the diagnostics zip with the chosen parts (all when `parts` is
/// absent) and returns its full path.
#[tauri::command]
pub(crate) async fn export_diagnostics(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    parts: Option<ExportParts>,
) -> Result<String, DiagError> {
    let parts = parts.unwrap_or_default();
    let system = if parts.system {
        let ocr_languages = tokio::task::spawn_blocking(hexdesk_capture::languages)
            .await
            .unwrap_or_default();
        Some(system_facts(&app, ocr_languages))
    } else {
        None
    };
    let settings = if parts.settings {
        Some(
            state
                .settings
                .read()
                .map(|snapshot| serde_json::Value::Object(snapshot.into_map()))
                .unwrap_or_else(|e| serde_json::json!({ "_error": e })),
        )
    } else {
        None
    };
    let sources = parts.system.then(crate::runtime::provenance::export);
    let request = ExportRequest {
        parts,
        output_dir: export_dir(),
        logs_dir: crate::app::paths::state_dir().join("logs"),
        system,
        sources,
        settings,
    };
    let path = tokio::task::spawn_blocking(move || hexdesk_diag::diagnostics::export(request))
        .await
        .map_err(|e| {
            DiagError::new(
                Source::App,
                Kind::Internal,
                "Diagnostics export failed: its worker task stopped",
            )
            .caused_by(&e)
            .log()
        })??;
    Ok(path.to_string_lossy().into_owned())
}

/// Opens Explorer with the exported zip selected. Only accepts files this
/// export wrote.
#[tauri::command]
pub(crate) fn show_diagnostics_export(path: String) -> Result<(), DiagError> {
    let path = PathBuf::from(path);
    if !hexdesk_diag::diagnostics::is_export_path(&path) || !path.is_file() {
        return Err(DiagError::new(
            Source::App,
            Kind::Invalid,
            "Not a HexDesk diagnostics export",
        )
        .with("path", path.display())
        .log());
    }
    tauri_plugin_opener::reveal_item_in_dir(&path).map_err(|e| {
        DiagError::new(
            Source::App,
            Kind::Internal,
            "The export folder could not be opened",
        )
        .caused_by(&e)
        .log()
    })
}

/// The Downloads folder, or the app's own diagnostics folder when Windows
/// reports none.
fn export_dir() -> PathBuf {
    dirs::download_dir().unwrap_or_else(|| crate::app::paths::state_dir().join("diagnostics"))
}

fn system_facts(app: &tauri::AppHandle, ocr_languages: Vec<String>) -> serde_json::Value {
    let monitors: Vec<serde_json::Value> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            serde_json::json!({
                "width": m.size().width,
                "height": m.size().height,
                "x": m.position().x,
                "y": m.position().y,
                "scale": m.scale_factor(),
            })
        })
        .collect();
    serde_json::json!({
        "app_version": app.package_info().version.to_string(),
        "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "hexdesk_elevated": crate::runtime::game::elevated_text(),
        "locale": crate::commands::system::get_system_locale(),
        "webview2": tauri::webview_version().ok(),
        "warframe_running": crate::runtime::scan::memory::find_warframe_pid().is_some(),
        "monitors": monitors,
        "ocr_languages": ocr_languages,
        "exported_at": hexdesk_diag::time::rfc3339(&jiff::ZonedDateTime::now()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_export_files_can_be_shown() {
        let err = show_diagnostics_export(r"C:\Windows\System32\cmd.exe".into()).unwrap_err();
        assert_eq!(err.code(), "app.invalid");
    }
}
