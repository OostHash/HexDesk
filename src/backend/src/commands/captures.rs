//! Screen capture commands: what is saved for the activity console, and
//! reading a saved capture back.

use hexdesk_diag::{DiagError, Kind, Source};

use crate::runtime;

/// Turns saving the read areas on or off.
#[tauri::command]
pub(crate) fn set_overlay_areas(enabled: bool) {
    runtime::captures::set_areas(enabled);
}

/// Turns saving overlay-window screenshots on or off.
#[tauri::command]
pub(crate) fn set_overlay_screenshot(enabled: bool) {
    runtime::captures::set_screenshots(enabled);
}

/// Turns saving what overlay-key OCR reads on screen on or off.
#[tauri::command]
pub(crate) fn set_overlay_key_capture(enabled: bool) {
    runtime::captures::set_enabled(enabled);
}

/// Returns a saved capture as raw BMP bytes for the activity console.
#[tauri::command]
pub(crate) fn get_capture(name: String) -> Result<tauri::ipc::Response, DiagError> {
    if !hexdesk_capture::valid_capture_name(&name) {
        return Err(
            DiagError::new(Source::Overlay, Kind::Invalid, "Not a capture file name")
                .with("file", &name),
        );
    }
    runtime::captures::read(&name)
        .map(tauri::ipc::Response::new)
        .map_err(|error| {
            DiagError::new(Source::Overlay, Kind::NotFound, "Screen capture not found")
                .with("file", &name)
                .caused_by(&error)
        })
}
