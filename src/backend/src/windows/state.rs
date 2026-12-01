//! Main and pop-out window geometry, kept in settings.json.
//!
//! The geometry comes from the operating system's window placement
//! (`src/backend/crates/platform/src/window_placement.rs`): its normal
//! rectangle stays right while the window is maximized, and restoring it
//! before maximizing puts the window back on the monitor it was closed on.

use hexdesk_persist::Settings;
use hexdesk_platform::window_placement::{self, Monitor, Rect};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tracing::{debug, warn};

/// The window's native handle, where the platform has one.
fn native_handle(window: &tauri::WebviewWindow) -> Option<isize> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
        _ => None,
    }
}

/// Stores the geometry of `window` under keys starting with `prefix`: its
/// normal rectangle and whether it is maximized.
pub(crate) fn save_window_state(window: &tauri::WebviewWindow, settings: &Settings, prefix: &str) {
    let Some(hwnd) = native_handle(window) else {
        return;
    };
    let placement = match window_placement::get(hwnd) {
        Ok(placement) => placement,
        Err(e) => {
            debug!(error = %e, "window placement not read; not saving window state");
            return;
        }
    };
    let normal = placement.normal;
    let result = settings.merge(|map| {
        map.insert(format!("{prefix}Maximized"), placement.maximized.into());
        map.insert(format!("{prefix}X"), normal.x.into());
        map.insert(format!("{prefix}Y"), normal.y.into());
        map.insert(format!("{prefix}Width"), normal.width.into());
        map.insert(format!("{prefix}Height"), normal.height.into());
    });
    if let Err(e) = result {
        warn!(error = %e, "not saving window state");
    }
}

/// The connected monitors' work areas, for [`window_placement::fit`].
fn monitors(app: &tauri::AppHandle) -> Vec<Monitor> {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let work = m.work_area();
            Monitor {
                work: Rect {
                    x: work.position.x,
                    y: work.position.y,
                    width: work.size.width as i32,
                    height: work.size.height as i32,
                },
                primary: primary == Some(*m.position()),
            }
        })
        .collect()
}

/// Restores the geometry saved by [`save_window_state`]: the normal rectangle,
/// kept fully on a connected monitor and at least `min_w` by `min_h`
/// physical pixels, then maximized when it was.
pub(crate) fn restore_window_state(
    app: &tauri::AppHandle,
    window: &tauri::WebviewWindow,
    settings: &Settings,
    prefix: &str,
    min_w: u32,
    min_h: u32,
) {
    let Ok(snapshot) = settings.read() else {
        return;
    };
    let map = snapshot.map();
    let number = |key: &str| {
        map.get(&format!("{prefix}{key}"))
            .and_then(|v| v.as_i64())
            .and_then(|v| i32::try_from(v).ok())
    };
    let maximized = map
        .get(&format!("{prefix}Maximized"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if let (Some(x), Some(y), Some(width), Some(height), Some(hwnd)) = (
        number("X"),
        number("Y"),
        number("Width"),
        number("Height"),
        native_handle(window),
    ) {
        let saved = Rect {
            x,
            y,
            width: width.max(min_w as i32),
            height: height.max(min_h as i32),
        };
        if let Some(normal) = window_placement::fit(saved, &monitors(app)) {
            if let Err(e) = window_placement::set(hwnd, normal) {
                warn!(error = %e, "window placement not restored");
            }
        }
    }
    if maximized {
        let _ = window.maximize();
    }
}
