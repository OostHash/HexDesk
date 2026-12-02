//! Capturing what a window shows, for overlay screenshots.

/// The pixels of `window` as it is drawn on screen.
pub(crate) fn capture(window: &tauri::WebviewWindow) -> Result<hexdesk_capture::Frame, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let handle = window.window_handle().map_err(|error| error.to_string())?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => hexdesk_capture::capture_window(win32.hwnd.get()),
        _ => Err("Overlay window capture is only available on Windows".to_string()),
    }
}
