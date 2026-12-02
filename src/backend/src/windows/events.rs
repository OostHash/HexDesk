//! Events of the main window and the Modular pop-out: keeps their geometry
//! saved and exits the app when the main window is destroyed.

use tauri::Manager;

use crate::app::state::AppState;
use crate::windows::state::save_window_state;
use crate::{app::logging, windows::tray};

pub(crate) fn handle(window: &tauri::Window, event: &tauri::WindowEvent) {
    let label = window.label().to_string();
    if label != "main" && label != "modular-popout" {
        return;
    }

    let prefix = if label == "main" {
        "window"
    } else {
        "modularWin"
    };
    match event {
        tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
            let app = window.app_handle();
            if label == "main" && matches!(event, tauri::WindowEvent::Resized(_)) {
                tray::on_main_resized(app);
            }
            if let Some(webview) = app.get_webview_window(&label) {
                let state = app.state::<AppState>();
                save_window_state(&webview, &state.settings, prefix);
            }
        }
        tauri::WindowEvent::CloseRequested { .. } => {
            // State is saved on every move and resize event.
        }
        tauri::WindowEvent::Destroyed if label == "main" => {
            logging::shutdown();
            std::process::exit(0);
        }
        _ => {}
    }
}
