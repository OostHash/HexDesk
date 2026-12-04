//! Wires the app together once Tauri runs: logging, diagnostics, the single
//! instance guard, the tray, the main window and the long-running services.

use std::sync::Arc;

use tauri::Manager;
use tracing::info;

use super::{logging, paths, single_instance, state::AppState};
use crate::windows::geometry;
use crate::{commands, runtime, windows::tray};

/// Called once from Tauri's setup hook.
pub(crate) fn run(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    crate::app::clock::app_started();
    let settings = Arc::clone(&app.state::<AppState>().settings);
    logging::init(settings.snapshot().log_retention_days());
    settings.on_change(|changes, written| {
        if changes.contains(hexdesk_persist::settings::keys::LOG_RETENTION_DAYS) {
            if let Err(error) = logging::set_retention(written.log_retention_days()) {
                tracing::warn!(error = %error, "log retention could not be applied to the active logger");
            }
        }
    });
    commands::diagnostics::forward_entries_to(app.handle().clone());
    runtime::fissure_alerts::start(app.handle());
    single_instance::listen(app.handle());
    hexdesk_diag::diagnostics::remove_old_debug_files(&paths::cache_dir(), &std::env::temp_dir());
    runtime::images::remove_old_cache(&paths::cache_dir());

    match paths::root() {
        Some(root) => info!("app root: {} (dev)", root.display()),
        None => info!("app root: user directories (production)"),
    }

    let img_cache_dir = app.state::<AppState>().images.dir.clone();
    // The origin every window loads from: the dev server in development,
    // Tauri's own scheme in a build. Only it may read the images' pixels.
    let app_origin = app
        .get_webview_window("main")
        .and_then(|window| window.url().ok())
        .map(|url| url.origin().ascii_serialization());
    let std_listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = std_listener.local_addr().map_err(|e| e.to_string())?.port();
    *app.state::<AppState>().images.port.lock().unwrap() = port;
    let icons = Arc::new(runtime::images::AppIcons::new(app.handle().clone()));
    tauri::async_runtime::spawn(async move {
        std_listener.set_nonblocking(true).ok();
        if let Ok(tokio_listener) = tokio::net::TcpListener::from_std(std_listener) {
            hexdesk_image::serve(
                tokio_listener,
                hexdesk_image::ImageCache::new(img_cache_dir),
                icons,
                app_origin,
            )
            .await;
        }
    });

    if let Some(window) = app.get_webview_window("main") {
        let icon = tauri::image::Image::from_bytes(include_bytes!("../../icons/icon.png"))
            .map_err(|e| e.to_string())?;
        window.set_icon(icon).map_err(|e| e.to_string())?;

        let state = app.state::<AppState>();
        geometry::restore(app.handle(), &window, &state.settings, "window", 400, 300);
        if tray::start_hidden(&state.settings) {
            info!("main window starts hidden in the tray");
        } else {
            let _ = window.show();
        }
    }
    tray::create(app.handle())?;
    tray::follow_autostart(&settings);

    // The single EE.log tailer feeds the overlay runtime, trade completion and
    // market whispers for the whole application lifetime. Only reward-card
    // reads follow the memory scanner setting.
    {
        let state = app.state::<AppState>();
        let relic_rewards_map = state.catalogue.current().relic_rewards.clone();
        runtime::overlays::start(app.handle().clone());
        runtime::game::spawn(app.handle().clone());
        runtime::ee_log::spawn(runtime::ee_log::Deps {
            app: app.handle().clone(),
            flag: state.inventory.active.clone(),
            relic_rewards: relic_rewards_map,
        });
    }

    runtime::refresh::spawn(app.handle().clone());
    runtime::market::presence::start(app.handle());
    Ok(())
}
