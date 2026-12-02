//! The worldstate command: the state as it stands now.

use serde_json::Value;
use tauri::State;

use crate::app::state::AppState;

/// The worldstate as it stands now, with the news. Fails until the first
/// worldstate was fetched.
#[tauri::command]
pub(crate) async fn fetch_worldstate(state: State<'_, AppState>) -> Result<Value, String> {
    let raw = state
        .worldstate
        .raw()
        .ok_or("The worldstate has not been loaded yet")?;
    let names = state.worldstate.names();
    let news = state.worldstate.news();
    let catalogue = state.catalogue.current();
    tokio::task::spawn_blocking(move || {
        let catalog: std::collections::HashMap<String, String> = catalogue
            .items
            .iter()
            .map(|i| (i.unique_name.clone(), i.name.clone()))
            .collect();
        let now_ms = jiff::Timestamp::now().as_millisecond();
        let mut result = hexdesk_worldstate::parse(&raw, now_ms, &names, &catalog);
        if let Some(obj) = result.as_object_mut() {
            let news = news.map_or_else(|| Value::Array(Vec::new()), |n| n.as_ref().clone());
            obj.insert("news".to_string(), news);
        }
        result
    })
    .await
    .map_err(|e| format!("task error: {e}"))
}
