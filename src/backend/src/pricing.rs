//! Market prices: the one price store, kept on disk, and the daily bulk
//! prices that fill it.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use hexdesk_market::PriceStore;
use tauri::{Emitter, Manager, State};
use tracing::{info, warn};

use crate::app_state::AppState;
use crate::{cache, refresh};

/// Where the bulk price files and their ETags are kept between refreshes.
const BULK_DIR: &str = "bulk_prices";

/// The price store kept at `path`; empty when there is none.
pub(crate) fn load_store(path: &Path) -> PriceStore {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes `store` to `path` in one atomic write.
pub(crate) fn save_store(path: &Path, store: &Mutex<PriceStore>) {
    let bytes = {
        let store = store.lock().unwrap_or_else(|e| e.into_inner());
        serde_json::to_vec(&*store)
    };
    match bytes {
        Ok(bytes) => {
            if let Err(e) = hexdesk_persist::atomic_write(path, &bytes) {
                warn!("cannot store the prices: {e}");
            }
        }
        Err(e) => warn!("cannot serialize the prices: {e}"),
    }
}

/// The current price of every catalogue item warframe.market lists, by
/// unique name. Items without a current price are left out.
#[tauri::command]
pub(crate) fn get_item_prices(state: State<'_, AppState>) -> HashMap<String, u32> {
    item_prices(&state)
}

/// See [`get_item_prices`].
pub(crate) fn item_prices(state: &AppState) -> HashMap<String, u32> {
    let now = cache::now_unix();
    let entries = crate::market::entries(&state.catalogue(), &state.market());
    let store = state.prices.lock().unwrap_or_else(|e| e.into_inner());
    entries
        .into_iter()
        .filter_map(|(unique, entry)| {
            let plat = store.get(&entry.item?.slug, now)?.plat?;
            Some((unique, plat))
        })
        .collect()
}

/// Fetches the bulk prices again, whether or not they changed.
#[tauri::command]
pub(crate) async fn refresh_bulk_prices(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || refresh_bulk_prices_task(&app, true))
        .await
        .map_err(|e| e.to_string())?
}

/// One bulk price file: downloaded when its ETag changed, else the stored
/// copy, with whether it was downloaded. The body is `None` when it is
/// neither downloaded nor stored.
fn bulk_file(
    dir: &Path,
    name: &str,
    url: &str,
    etags: &mut HashMap<String, String>,
    force: bool,
) -> Result<(Option<serde_json::Value>, bool), String> {
    let path = dir.join(format!("{name}.json"));
    let stored = || {
        std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
    };
    let etag = if force {
        None
    } else {
        etags.get(name).cloned()
    };
    match cache::get_conditional(url, etag.as_deref())? {
        cache::Fetched::NotModified => Ok((stored(), false)),
        cache::Fetched::New(body, new_etag) => {
            if let Err(e) = hexdesk_persist::atomic_write(&path, body.as_bytes()) {
                warn!("cannot store {name}: {e}");
            }
            match new_etag {
                Some(tag) => etags.insert(name.to_string(), tag),
                None => etags.remove(name),
            };
            Ok((serde_json::from_str(&body).ok(), true))
        }
    }
}

/// Puts the bulk prices of the day in the price store when a bulk file
/// changed, or when the store holds no current bulk price. A price file
/// without its item list is refused: its prices would land under guessed
/// slugs.
pub fn refresh_bulk_prices_task(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = crate::paths::cache_dir().join(BULK_DIR);
    let _ = std::fs::create_dir_all(&dir);
    let etags_path = dir.join("etags.json");
    let mut etags: HashMap<String, String> = std::fs::read(&etags_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();

    let report = |source, warning: Option<String>| {
        cache::set_status(
            "bulk-prices",
            cache::CacheStatus {
                source,
                last_updated: Some(cache::now_unix()),
                warning,
            },
        )
    };
    let has_bulk = |now| {
        state
            .prices
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .has_bulk(now)
    };

    let fetched = bulk_file(
        &dir,
        "items",
        &hexdesk_market::bulk::items().url,
        &mut etags,
        force,
    )
    .and_then(|items| {
        let prices = bulk_file(
            &dir,
            "prices",
            &hexdesk_market::bulk::prices().url,
            &mut etags,
            force,
        )?;
        Ok((items, prices))
    });
    if let Ok(bytes) = serde_json::to_vec(&etags) {
        let _ = hexdesk_persist::atomic_write(&etags_path, &bytes);
    }
    let ((items, items_new), (prices, prices_new)) = match fetched {
        Ok(files) => files,
        Err(e) => {
            let source = if has_bulk(cache::now_unix()) {
                cache::Source::Stale
            } else {
                cache::Source::Fallback
            };
            report(
                source,
                Some(format!("bulk prices: the refresh failed: {e}")),
            );
            return Err(e);
        }
    };

    let now = cache::now_unix();
    if !items_new && !prices_new && has_bulk(now) {
        report(cache::Source::Fresh, None);
        return Ok(());
    }
    let by_slug =
        hexdesk_market::bulk::parse(&items.unwrap_or_default(), &prices.unwrap_or_default())
            .map_err(|e| {
                let message = format!("bulk prices: {e}");
                report(cache::Source::Stale, Some(message.clone()));
                message
            })?;
    info!(target: "hexdesk::market", prices = by_slug.len(), "bulk prices stored");
    state
        .prices
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .set_bulk(by_slug, now);
    save_store(&state.prices_path, &state.prices);
    report(cache::Source::Refreshed, None);
    let _ = app.emit(crate::events::BULK_PRICES_UPDATED, ());
    Ok(())
}

// ─── Cache status commands ────────────────────────────────────────────────────

#[tauri::command]
pub(crate) fn get_cache_statuses() -> HashMap<String, cache::CacheStatus> {
    cache::statuses()
}

#[tauri::command]
pub(crate) fn refresh_all_caches() {
    refresh::force_all();
}
