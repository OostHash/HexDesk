//! Item-icon commands. The image system itself lives in `hexdesk-image`, and
//! where icons come from in `crate::runtime::images`.

use std::sync::atomic::Ordering;

use tauri::{Emitter, State};

use crate::app::{events, state::AppState};

/// The base URL of the local image server, e.g. "http://127.0.0.1:51234/v0".
/// It changes when the images are cleared.
/// The frontend loads an item's icon from `${baseUrl}/icon${uniqueName}`.
#[tauri::command]
pub(crate) fn get_img_cache_dir(state: State<AppState>) -> String {
    let port = *state.images.port.lock().unwrap();
    let version = state.images.version.load(Ordering::SeqCst);
    format!("http://127.0.0.1:{port}/v{version}")
}

/// Removes every stored item image; each is downloaded again when it is next
/// shown.
#[tauri::command]
pub(crate) async fn clear_images(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let cache = hexdesk_image::ImageCache::new(&state.images.dir);
    let cleared = tauri::async_runtime::spawn_blocking(move || cache.clear())
        .await
        .map_err(|error| error.to_string())?;
    // Also after a failure, which can leave part of the images removed.
    state.images.version.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit(events::IMAGES_CLEARED, ());
    cleared
}
