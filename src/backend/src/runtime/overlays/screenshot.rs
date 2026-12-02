//! Screenshots of overlay windows, saved for the activity console and the
//! screen-reading tests.

use hexdesk_overlays::{Overlay, VisitId};
use tauri::Manager;
use tracing::Span;

use super::window_label;

/// Saves only the overlay window after its WebView confirmed that it drew.
/// This stays on the runtime thread so a closing flow cannot remove its visit
/// before the image is written.
pub(super) fn save(app: &tauri::AppHandle, overlay: Overlay, visit: VisitId, op: Span) {
    let _guard = op.enter();
    let started = std::time::Instant::now();
    let shot = app
        .get_webview_window(window_label(overlay))
        .ok_or_else(|| format!("{} window not found", overlay.name()))
        .and_then(|window| crate::runtime::captures::window::capture(&window));
    let capture_ms = started.elapsed().as_millis() as u64;
    match shot {
        Ok(frame) => {
            let prefix = format!("screenshot-{}", overlay.name().replace('_', "-"));
            let bmp = frame.to_bmp();
            crate::runtime::captures::samples::save_overlay_window(visit, overlay, &bmp);
            if crate::runtime::captures::screenshots() {
                if let Some(capture) = crate::runtime::captures::save(&prefix, &bmp) {
                    info_for!(overlay, capture_ms, capture = %capture, "Overlay screenshot saved");
                }
            }
        }
        Err(reason) => {
            info_for!(overlay, capture_ms, reason = %reason, "Overlay screenshot not saved")
        }
    }
}
