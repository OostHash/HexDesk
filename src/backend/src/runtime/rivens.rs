//! The Riven database: its stored copy, its daily refresh and the published
//! rules the Rivens screen and the overlay read.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock};

use hexdesk_data::Source as CacheSource;
use hexdesk_diag::{info, warn};
use hexdesk_rivens::{check_tabs, Database, RivenAnalysis};
use tauri::{Emitter, Manager};

use crate::app::clock;
use crate::app::events;
use crate::app::state::AppState;

/// Where the CSV of every tab of the last complete fetch is kept, as one
/// JSON object by tab id, so a write never mixes two fetches.
const STORED_FILE: &str = "riven_db.json";

/// The published database. The riven overlay reads it outside any command,
/// so it is not part of the app state.
static DATABASE: RwLock<Option<Arc<Database>>> = RwLock::new(None);

/// The published database; empty until one was stored or fetched.
pub(crate) fn database() -> Arc<Database> {
    DATABASE
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

fn publish(database: Database) {
    *DATABASE.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(database));
}

fn get_text(url: &str) -> Result<String, String> {
    let response = crate::app::net::client()
        .send(&hexdesk_net::Request::get(url))
        .map_err(|error| error.to_string())?;
    if !response.is_success() {
        return Err(format!("{url}: HTTP {}", response.status));
    }
    String::from_utf8(response.body).map_err(|error| error.to_string())
}

/// The tabs of a stored file, by tab id.
fn read_stored(path: &Path) -> Option<HashMap<u64, String>> {
    let bytes = std::fs::read(path).ok()?;
    let by_id: HashMap<String, String> = serde_json::from_slice(&bytes).ok()?;
    by_id
        .into_iter()
        .map(|(id, csv)| id.parse().ok().map(|id| (id, csv)))
        .collect()
}

/// Publishes the database stored in `cache_dir`, so an offline start has
/// one. Nothing is published when none is stored or it is incomplete.
pub(crate) fn load_stored(cache_dir: &Path) {
    let Some(tabs) = read_stored(&cache_dir.join(STORED_FILE)) else {
        return;
    };
    match Database::from_tabs(&tabs) {
        Ok(stored) => publish(stored),
        Err(e) => warn!(riven, error = %e, "The stored riven database is not used"),
    }
}

/// Fetches every tab. Fails on the first tab that does not load.
fn fetch_tabs() -> Result<HashMap<u64, String>, String> {
    hexdesk_rivens::api::TABS
        .iter()
        .map(|&gid| {
            get_text(&hexdesk_rivens::api::tab(gid).url)
                .map(|csv| (gid, csv))
                .map_err(|e| format!("riven database tab {gid}: {e}"))
        })
        .collect()
}

/// Fetches the whole database, and stores and publishes it only when every
/// tab loaded and lists weapons. Otherwise the published database stays.
pub(crate) fn refresh_now(app: &tauri::AppHandle) -> Result<usize, String> {
    let state = app.state::<AppState>();
    let had_data = !database().is_empty();
    let fetched = fetch_tabs().and_then(|tabs| {
        let checked = check_tabs(&tabs)
            .map_err(|e| e.to_string())
            .and_then(|()| Database::from_tabs(&tabs));
        match checked {
            Ok(database) => Ok((tabs, database)),
            Err(e) => {
                let bytes: usize = tabs.values().map(String::len).sum();
                warn!(riven, source = "riven-db", reason = %e, bytes, "Source body rejected");
                Err(e)
            }
        }
    });
    let (tabs, fresh) = match fetched {
        Ok(fetched) => fetched,
        Err(e) => {
            let source = if had_data {
                CacheSource::Stale
            } else {
                CacheSource::Fallback
            };
            state.cache.report(
                "riven-db",
                source,
                Some(format!("riven-db: the refresh failed: {e}")),
                clock::now_unix(),
            );
            return Err(e);
        }
    };
    let by_id: HashMap<String, &String> =
        tabs.iter().map(|(id, csv)| (id.to_string(), csv)).collect();
    let stored = serde_json::to_vec(&by_id)
        .map_err(|e| e.to_string())
        .and_then(|json| {
            hexdesk_persist::atomic_write(&crate::app::paths::cache_dir().join(STORED_FILE), &json)
                .map_err(|e| e.to_string())
        });
    match stored {
        Ok(()) => {
            for (gid, csv) in &tabs {
                super::provenance::record_stored(&format!("riven-db/{gid}"), csv, None);
            }
        }
        Err(e) => warn!(riven, error = %e, "The riven database could not be stored"),
    }
    let count = fresh.len();
    info!(riven, weapons = count, "Riven database refreshed");
    let unknown = fresh.unknown_stats();
    if !unknown.is_empty() {
        warn!(
            riven,
            stats = %unknown.join(", "),
            "The riven database names stats HexDesk does not know; no roll can match them"
        );
    }
    publish(fresh);
    state
        .cache
        .report("riven-db", CacheSource::Refreshed, None, clock::now_unix());
    let _ = app.emit(events::RIVEN_DB_UPDATED, count);
    Ok(count)
}

/// Daily: fetches the database. A failure is retried through the task's
/// backoff.
pub(crate) fn refresh(app: &tauri::AppHandle, _force: bool) -> Result<(), String> {
    refresh_now(app).map(|_| ())
}

/// The roll rated against the weapon's recommendations; None when the weapon
/// is not in the database. Stats are full names, such as "Critical Damage".
pub(crate) fn analyze(
    weapon: &str,
    positives: &[String],
    negatives: &[String],
) -> Option<RivenAnalysis> {
    let database = database();
    let entry = database.get(weapon)?;
    Some(hexdesk_rivens::analyze(entry, positives, negatives))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(dir: &Path, gids: &[u64]) {
        std::fs::create_dir_all(dir).unwrap();
        let by_id: HashMap<String, String> = gids
            .iter()
            .map(|gid| {
                let csv = std::fs::read_to_string(format!(
                    "{}/tests/fixtures/baseline/rivens/tab-{gid}.csv",
                    env!("CARGO_MANIFEST_DIR")
                ))
                .unwrap();
                (gid.to_string(), csv)
            })
            .collect();
        std::fs::write(dir.join(STORED_FILE), serde_json::to_vec(&by_id).unwrap()).unwrap();
    }

    /// One test, because both cases publish to the one database.
    #[test]
    fn a_start_publishes_only_a_complete_stored_database() {
        let incomplete = std::env::temp_dir().join("hexdesk-riven-db-incomplete");
        stored(&incomplete, &hexdesk_rivens::api::TABS[..4]);
        load_stored(&incomplete);
        assert!(database().is_empty());

        let complete = std::env::temp_dir().join("hexdesk-riven-db-complete");
        stored(&complete, hexdesk_rivens::api::TABS);
        load_stored(&complete);
        assert!(!database().is_empty());

        load_stored(&incomplete);
        assert!(
            !database().is_empty(),
            "an incomplete file keeps the database"
        );

        let _ = std::fs::remove_dir_all(&incomplete);
        let _ = std::fs::remove_dir_all(&complete);
    }
}
