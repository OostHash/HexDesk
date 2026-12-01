//! The worldstate the Timers screen, the Modular window and the fissure
//! alerts show: fetched and published by the refresh tasks, parsed for each
//! request at the current time. Parsing lives in `src/backend/crates/worldstate`.

use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use hexdesk_data::{Fetched, Source};
use hexdesk_worldstate::Names;
use serde_json::Value;
use tauri::{Emitter, Manager, State};

use crate::app::state::AppState;
use crate::app::{clock, events};

/// The worldstate, its names and the news as last fetched.
#[derive(Default)]
pub(crate) struct Published {
    raw: RwLock<Option<Arc<Value>>>,
    names: RwLock<Arc<Names>>,
    news: RwLock<Option<Arc<Value>>>,
}

impl Published {
    /// Starts with the names stored in `cache_dir`, so they are known before
    /// the first fetch and when it fails.
    pub(crate) fn new(cache_dir: &Path) -> Published {
        Published {
            names: RwLock::new(Arc::new(stored_names(cache_dir))),
            ..Published::default()
        }
    }

    fn raw(&self) -> Option<Arc<Value>> {
        self.raw.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn names(&self) -> Arc<Names> {
        Arc::clone(&self.names.read().unwrap_or_else(|e| e.into_inner()))
    }

    fn news(&self) -> Option<Arc<Value>> {
        self.news.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// A stored WFCD names file: the body and the ETag it came with.
struct NamesFile {
    label: &'static str,
    body: &'static str,
    etag: &'static str,
}

const LANGUAGES: NamesFile = NamesFile {
    label: "languages",
    body: "worldstate_languages.json",
    etag: "worldstate_languages.etag",
};

const SOL_NODES: NamesFile = NamesFile {
    label: "solar nodes",
    body: "worldstate_sol_nodes.json",
    etag: "worldstate_sol_nodes.etag",
};

fn read_json(path: &Path) -> Value {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null)
}

/// The names stored in `cache_dir`; empty for a file that is missing.
fn stored_names(cache_dir: &Path) -> Names {
    Names::new(
        &read_json(&cache_dir.join(LANGUAGES.body)),
        &read_json(&cache_dir.join(SOL_NODES.body)),
    )
}

fn set_status(state: &AppState, name: &str, source: Source, warning: Option<String>) {
    state.cache.report(name, source, warning, clock::now_unix());
}

/// Reports a failed refresh: the last data stays in use when there is any.
fn failed(state: &AppState, name: &str, had_data: bool, error: String) -> Result<(), String> {
    let source = if had_data {
        Source::Stale
    } else {
        Source::Fallback
    };
    set_status(
        state,
        name,
        source,
        Some(format!("{name}: the refresh failed: {error}")),
    );
    Err(error)
}

/// DE's worldstate is about 1 MB.
const WORLDSTATE_TIMEOUT: Duration = Duration::from_secs(20);
const NEWS_TIMEOUT: Duration = Duration::from_secs(10);

/// Every 55 s: fetches the worldstate and publishes it when it is one.
pub fn refresh_worldstate(app: &tauri::AppHandle, _force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let had_data = state.worldstate.raw().is_some();
    let raw = match crate::net::get_json::<Value>(
        &hexdesk_worldstate::api::worldstate().url,
        Some(WORLDSTATE_TIMEOUT),
    ) {
        Ok(raw) if hexdesk_worldstate::is_worldstate(&raw) => raw,
        Ok(_) => {
            return failed(
                &state,
                "worldstate",
                had_data,
                "the answer is not a worldstate".into(),
            )
        }
        Err(e) => return failed(&state, "worldstate", had_data, e),
    };
    *state
        .worldstate
        .raw
        .write()
        .unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(raw));
    set_status(&state, "worldstate", Source::Refreshed, None);
    let _ = app.emit(events::WORLDSTATE_UPDATED, ());
    Ok(())
}

/// Every 30 minutes: fetches the Steam news and publishes it.
pub fn refresh_news(app: &tauri::AppHandle, _force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let had_data = state.worldstate.news().is_some();
    let answer = match crate::net::get_json::<Value>(
        &hexdesk_worldstate::api::news().url,
        Some(NEWS_TIMEOUT),
    ) {
        Ok(answer) if answer["appnews"]["newsitems"].is_array() => answer,
        Ok(_) => return failed(&state, "news", had_data, "the answer lists no news".into()),
        Err(e) => return failed(&state, "news", had_data, e),
    };
    let news = Value::from(hexdesk_worldstate::parse_news(&answer));
    *state
        .worldstate
        .news
        .write()
        .unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(news));
    set_status(&state, "news", Source::Refreshed, None);
    let _ = app.emit(events::WORLDSTATE_UPDATED, ());
    Ok(())
}

/// Fetches one names file when it changed and stores it with its ETag.
/// Returns whether a new copy was stored. Without `have_all`, some names are
/// missing, so the file is fetched whole.
fn fetch_names_file(
    dir: &Path,
    file: &NamesFile,
    url: &str,
    force: bool,
    have_all: bool,
) -> Result<bool, String> {
    let etag_path = dir.join(file.etag);
    let stored_etag = std::fs::read_to_string(&etag_path).ok();
    let send_etag = if force || !have_all {
        None
    } else {
        stored_etag.as_deref()
    };
    let (body, etag) = match crate::net::get_conditional(url, send_etag)? {
        Fetched::NotModified => return Ok(false),
        Fetched::New(body, etag) => (body, etag),
    };
    let has_entries = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| v.as_object().map(|o| !o.is_empty()))
        .unwrap_or(false);
    if !has_entries {
        return Err(format!("the {} answer holds no names", file.label));
    }
    hexdesk_persist::atomic_write(&dir.join(file.body), body.as_bytes())
        .map_err(|e| format!("the {} could not be stored: {e}", file.label))?;
    match etag {
        Some(tag) => {
            let _ = hexdesk_persist::atomic_write(&etag_path, tag.as_bytes());
        }
        None => {
            let _ = std::fs::remove_file(&etag_path);
        }
    }
    Ok(true)
}

/// Daily: fetches the language and node names when they changed, stores them
/// and publishes them. A failure is retried through the task's backoff, so
/// missing names are fetched again within minutes.
pub fn refresh_worldstate_names(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = crate::app::paths::cache_dir();
    let have_all = !state.worldstate.names().is_incomplete();
    let languages = fetch_names_file(
        &dir,
        &LANGUAGES,
        &hexdesk_worldstate::api::languages().url,
        force,
        have_all,
    );
    let nodes = fetch_names_file(
        &dir,
        &SOL_NODES,
        &hexdesk_worldstate::api::sol_nodes().url,
        force,
        have_all,
    );
    let changed = matches!(languages, Ok(true)) || matches!(nodes, Ok(true));
    if changed {
        *state
            .worldstate
            .names
            .write()
            .unwrap_or_else(|e| e.into_inner()) = Arc::new(stored_names(&dir));
        let _ = app.emit(events::WORLDSTATE_UPDATED, ());
    }
    if let Err(e) = languages.and(nodes) {
        let have_any = !state.worldstate.names().is_incomplete();
        return failed(&state, "worldstate-names", have_any, e);
    }
    let source = if changed {
        Source::Refreshed
    } else {
        Source::Fresh
    };
    set_status(&state, "worldstate-names", source, None);
    Ok(())
}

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
    let catalogue = state.catalogue();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_names_name_nodes_without_the_network() {
        let dir = std::env::temp_dir().join("hexdesk-worldstate-names");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(LANGUAGES.body),
            r#"{ "/Lotus/Language/Events/Example": { "value": "Example Event" } }"#,
        )
        .unwrap();
        std::fs::write(
            dir.join(SOL_NODES.body),
            r#"{ "SolNode1": { "value": "Galatea (Neptune)", "enemy": "Corpus", "type": "Capture" } }"#,
        )
        .unwrap();

        let published = Published::new(&dir);
        let names = published.names();
        assert!(!names.is_incomplete());
        assert_eq!(names.node_name("SolNode1"), "Galatea (Neptune)");
        assert_eq!(
            names.text("/Lotus/Language/Events/Example"),
            "Example Event"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_names_files_leave_the_names_incomplete() {
        let dir = std::env::temp_dir().join("hexdesk-worldstate-no-names");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(Published::new(&dir).names().is_incomplete());
    }
}
