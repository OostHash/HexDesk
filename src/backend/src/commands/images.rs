//! Item-image commands: the local cache URL and the background download that
//! fills the cache. The image system itself lives in `hexdesk-image`.

use tauri::State;

use crate::app::state::AppState;

/// Returns the base URL of the local image server, e.g. "http://127.0.0.1:51234".
/// Frontend uses this as `${baseUrl}/${imageName}` to load cached images from disk.
#[tauri::command]
pub(crate) fn get_img_cache_dir(state: State<AppState>) -> String {
    let port = *state.images.port.lock().unwrap();
    format!("http://127.0.0.1:{}", port)
}

/// Downloads images for all craftable items that aren't already cached to disk.
/// Returns immediately — downloads happen on background threads, with the
/// cache and the source rules in `hexdesk-image`. Safe to call every startup;
/// already-cached files are skipped.
#[tauri::command]
pub(crate) async fn prewarm_image_cache(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let names: Vec<String> = state
        .catalogue
        .current()
        .items
        .iter()
        .filter_map(|item| item.image_name.clone())
        .collect();
    let cache = hexdesk_image::ImageCache::new(state.images.dir.clone());
    let client = crate::app::net::client();

    tokio::task::spawn_blocking(move || {
        hexdesk_image::prewarm(&cache, client, &names);
    }); // intentionally not awaited — fire and forget

    Ok(())
}
