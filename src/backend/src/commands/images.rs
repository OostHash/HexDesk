//! Item-icon commands. The image system itself lives in `hexdesk-image`, and
//! where icons come from in `crate::runtime::images`.

use tauri::State;

use crate::app::state::AppState;

/// The base URL of the local image server, e.g. "http://127.0.0.1:51234".
/// The frontend loads an item's icon from `${baseUrl}/icon${uniqueName}`.
#[tauri::command]
pub(crate) fn get_img_cache_dir(state: State<AppState>) -> String {
    let port = *state.images.port.lock().unwrap();
    format!("http://127.0.0.1:{}", port)
}
