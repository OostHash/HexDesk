//! Window commands: placing, showing and hiding the overlay windows and the
//! main window.

use crate::windows::{overlays as window, tray};

/// Reports that the page in `window` listens for events.
#[tauri::command]
pub(crate) fn overlay_window_ready(window: tauri::WebviewWindow) {
    window::mark_ready(window.label(), true);
}

/// The player dropped the overlay in `window` after dragging it from
/// `from_x`, `from_y` (physical pixels). Puts it on the grid of the game
/// window and saves where it went.
#[tauri::command]
pub(crate) fn overlay_dropped(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    from_x: i32,
    from_y: i32,
) -> Result<(), String> {
    window::dropped(&app, &window, from_x, from_y)
}

/// Returns the Warframe game client area as [x, y, width, height] in screen
/// pixels, the area the OCR captures.
#[tauri::command]
pub(crate) fn get_warframe_window_rect() -> Result<[i32; 4], String> {
    use hexdesk_platform::{Platform, WindowManager};
    Platform::get_warframe_window_rect()
}

/// Places the click-through status line at the top centre of the game window.
#[tauri::command]
pub(crate) async fn show_overlay_status_window(app: tauri::AppHandle) -> Result<(), String> {
    window::off_main(move || window::show_status_line(&app)).await
}

/// Takes the status line off screen once it has nothing to show.
#[tauri::command]
pub(crate) fn park_overlay_status_window(app: tauri::AppHandle) -> Result<(), String> {
    window::release(&app, window::STATUS)
}

/// Places and shows the Relic Pick window without a payload: the outline
/// toggle and live offset changes only need the placement.
#[tauri::command]
pub(crate) async fn show_relic_pick_window(app: tauri::AppHandle) {
    if let Err(reason) = window::off_main(move || window::show_relic_pick(&app)).await {
        hexdesk_diag::debug!(relic_pick, reason = %reason, "Relic Pick preview not shown");
    }
}

/// Takes the Relic Pick window off screen when its Settings preview ends.
#[tauri::command]
pub(crate) fn park_relic_pick_window(app: tauri::AppHandle) -> Result<(), String> {
    window::park_relic_pick(&app)
}

/// Places the Relic Reward window over the game and brings it on screen.
/// The caller passes physical pixels.
#[tauri::command]
pub(crate) async fn show_overlay_window(
    app: tauri::AppHandle,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
) -> Result<(), String> {
    window::off_main(move || window::show_reward(&app, x, y, w, h)).await
}

/// Takes the Relic Reward window off screen.
#[tauri::command]
pub(crate) fn move_overlay_offscreen(app: tauri::AppHandle) -> Result<(), String> {
    window::release(&app, window::RELIC_REWARD)
}

/// Places and shows the riven window for the Settings preview.
#[tauri::command]
pub(crate) async fn show_riven_window(app: tauri::AppHandle) -> Result<(), String> {
    window::off_main(move || window::show_riven(&app)).await
}

/// Takes the riven window off screen: its close button and the end of its
/// Settings preview.
#[tauri::command]
pub(crate) fn hide_riven_window(app: tauri::AppHandle) -> Result<(), String> {
    window::release(&app, window::RIVEN)
}

/// Hides the main window in the tray; for "On close" set to Minimize to tray.
#[tauri::command]
pub(crate) fn hide_main_window(app: tauri::AppHandle) {
    tray::hide_main(&app);
}
