//! The tray icon, and the main window going into it and coming back.
//!
//! A hidden main window keeps the app running: overlays, the trade watcher,
//! timers and notifications carry on. Only Quit or closing the window with
//! "On close" set to Quit ends the process.

use std::sync::Arc;
use std::time::Duration;

use hexdesk_diag::{info, warn};
use hexdesk_persist::settings::{keys, Settings};
use hexdesk_platform::{autostart, shell};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::app::events;
use crate::app::state::AppState;

/// The name of the sign-in entry. Debug builds use their own, so a dev build
/// never replaces the entry of the installed app.
const AUTOSTART_NAME: &str = if cfg!(debug_assertions) {
    "HexDesk Dev"
} else {
    "HexDesk"
};

/// Quit from the tray lets the main window finish first (going invisible on
/// warframe.market can take up to 8 s); after this long the process exits
/// anyway.
const QUIT_FALLBACK: Duration = Duration::from_secs(10);

/// The emblem without background, white for a dark taskbar and black for a
/// light one, at the sizes in `assets/branding/exports`.
const TRAY_ICONS: [(u32, &[u8], &[u8]); 4] = [
    (
        16,
        include_bytes!("../../../../assets/branding/exports/hexdesk-logo-white-16.png"),
        include_bytes!("../../../../assets/branding/exports/hexdesk-logo-black-16.png"),
    ),
    (
        24,
        include_bytes!("../../../../assets/branding/exports/hexdesk-logo-white-24.png"),
        include_bytes!("../../../../assets/branding/exports/hexdesk-logo-black-24.png"),
    ),
    (
        32,
        include_bytes!("../../../../assets/branding/exports/hexdesk-logo-white-32.png"),
        include_bytes!("../../../../assets/branding/exports/hexdesk-logo-black-32.png"),
    ),
    (
        48,
        include_bytes!("../../../../assets/branding/exports/hexdesk-logo-white-48.png"),
        include_bytes!("../../../../assets/branding/exports/hexdesk-logo-black-48.png"),
    ),
];

/// The tray icon for the taskbar's theme at the display scale HexDesk starts
/// with, so Windows does not have to scale it.
fn tray_icon() -> &'static [u8] {
    let sizes = TRAY_ICONS.map(|(size, _, _)| size);
    let size = shell::pick_size(&sizes, shell::small_icon_size()).unwrap_or(16);
    let (_, white, black) = TRAY_ICONS
        .iter()
        .find(|(s, _, _)| *s == size)
        .unwrap_or(&TRAY_ICONS[0]);
    if shell::taskbar_is_light() {
        black
    } else {
        white
    }
}

const MENU_OPEN: &str = "open";
const MENU_CHECK_UPDATE: &str = "check-update";
const MENU_QUIT: &str = "quit";

/// Adds the tray icon with its menu. Call once during setup.
pub(crate) fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, MENU_OPEN, "Open HexDesk", true, None::<&str>)?,
            &MenuItem::with_id(
                app,
                MENU_CHECK_UPDATE,
                "Check for updates",
                true,
                None::<&str>,
            )?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>)?,
        ],
    )?;
    let icon = tauri::image::Image::from_bytes(tray_icon())?;
    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("HexDesk")
        .menu(&menu)
        .show_menu_on_left_click(false)
        // Shown from the click below: by itself the menu opens at the cursor,
        // over the taskbar. While a game fills the screen the taskbar is drawn
        // on top of it and hides the last items.
        .show_menu_on_right_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_OPEN => show_main(app),
            MENU_CHECK_UPDATE => {
                show_main(app);
                let _ = app.emit_to("main", events::TRAY_CHECK_UPDATE, ());
            }
            MENU_QUIT => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                ..
            } = event
            else {
                return;
            };
            match button {
                MouseButton::Left => toggle_main(tray.app_handle()),
                // Opens it upwards from the top of the icon.
                MouseButton::Right => {
                    if let Err(error) = tray.show_menu() {
                        warn!(app, error = %error, "Tray menu could not be shown");
                    }
                }
                MouseButton::Middle => {}
            }
        })
        .build(app)?;
    Ok(())
}

/// Shows the main window, restored and in front.
pub(crate) fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Hides the main window in the tray. The first time, a notification says
/// that HexDesk is still running.
pub(crate) fn hide_main(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.hide();
    info!(app, "Main window hidden in the tray");
    let settings = &app.state::<AppState>().settings;
    if settings.snapshot().tray_notice_shown() {
        return;
    }
    let shown = app
        .notification()
        .builder()
        .title("HexDesk is still running")
        .body("It keeps running in the tray. Click the tray icon to open it, or right-click it to quit.")
        .show();
    if let Err(error) = shown {
        warn!(app, error = %error, "Tray notice could not be shown");
    }
    if let Err(error) = settings.merge(|map| {
        map.insert(keys::TRAY_NOTICE_SHOWN.into(), true.into());
    }) {
        warn!(app, error = %error, "Tray notice could not be marked as shown");
    }
}

fn toggle_main(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let in_front = window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
    if in_front {
        hide_main(app);
    } else {
        show_main(app);
    }
}

/// Asks the main window to quit, so it can finish what closing does, and
/// exits when it does not within [`QUIT_FALLBACK`].
fn quit(app: &AppHandle) {
    info!(app, "Quit chosen in the tray menu");
    if app.emit_to("main", events::TRAY_QUIT, ()).is_err() {
        crate::app::exit();
    }
    std::thread::spawn(|| {
        std::thread::sleep(QUIT_FALLBACK);
        crate::app::exit();
    });
}

/// Hides the main window in the tray when it was minimized and "On minimize"
/// is set to Tray.
pub(crate) fn on_main_resized(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if !window.is_minimized().unwrap_or(false) {
        return;
    }
    if app
        .state::<AppState>()
        .settings
        .snapshot()
        .minimize_to_tray()
    {
        // Stays minimized while hidden; show_main restores it when it comes back.
        hide_main(app);
    }
}

/// Whether the main window stays hidden at start: Start minimized is on and
/// the welcome steps are done, so a first start always shows them.
pub(crate) fn start_hidden(settings: &Settings) -> bool {
    let snapshot = settings.snapshot();
    snapshot.start_minimized() && snapshot.onboarding_completed()
}

/// Makes the sign-in entry follow "Start with Windows" now and on every
/// change. Writing it at each start keeps its path right after an update.
pub(crate) fn follow_autostart(settings: &Arc<Settings>) {
    apply_autostart(settings.snapshot().start_with_windows());
    settings.on_change(|changes, written| {
        if changes.contains(keys::START_WITH_WINDOWS) {
            apply_autostart(written.start_with_windows());
        }
    });
}

fn apply_autostart(enabled: bool) {
    let result = if enabled {
        std::env::current_exe().and_then(|exe| autostart::enable(AUTOSTART_NAME, &exe))
    } else {
        autostart::disable(AUTOSTART_NAME)
    };
    match result {
        Ok(()) => info!(app, enabled, "Start with Windows applied"),
        Err(error) => {
            warn!(app, enabled, error = %error, "Start with Windows could not be applied")
        }
    }
}
