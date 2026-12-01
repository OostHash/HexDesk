//! Market snapshots: stored prices, the warframe.market item list and daily
//! bulk-price refreshes.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hexdesk_data::{Fetched, Source};
use hexdesk_market::{MarketIndex, PriceStore};
use tauri::{Emitter, Manager};
use tracing::{info, warn};

use crate::app::state::AppState;
use crate::app::{clock, events};

/// Where the last `/v2/items` answer is kept, and the ETag it came with.
const ITEMS_FILE: &str = "market_items.json";
const ETAG_FILE: &str = "market_items.etag";
const BULK_DIR: &str = "bulk_prices";
const SOURCE_TIMEOUT: Duration = Duration::from_secs(300);

fn get_conditional(url: &str, etag: Option<&str>) -> Result<Fetched<String>, String> {
    let response = crate::app::net::client()
        .get_conditional(url, etag, Some(SOURCE_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let Some(response) = response else {
        return Ok(Fetched::NotModified);
    };
    if !response.is_success() {
        return Err(format!("{url}: HTTP {}", response.status));
    }
    let etag = response.header("etag").map(str::to_string);
    let body = String::from_utf8(response.body).map_err(|error| format!("{url}: {error}"))?;
    Ok(Fetched::New(body, etag))
}

/// The price store kept at `path`; empty when there is none.
pub(crate) fn load_price_store(path: &Path) -> PriceStore {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes `store` to `path` in one atomic write.
pub(crate) fn save_price_store(path: &Path, store: &Mutex<PriceStore>) {
    let bytes = {
        let store = store.lock().unwrap_or_else(|error| error.into_inner());
        serde_json::to_vec(&*store)
    };
    match bytes {
        Ok(bytes) => {
            if let Err(error) = hexdesk_persist::atomic_write(path, &bytes) {
                warn!("cannot store the prices: {error}");
            }
        }
        Err(error) => warn!("cannot serialize the prices: {error}"),
    }
}

/// The index of the stored `/v2/items` answer; empty when none is stored.
pub(crate) fn load_index(cache_dir: &Path) -> MarketIndex {
    std::fs::read(cache_dir.join(ITEMS_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .and_then(|json| MarketIndex::parse(&json))
        .unwrap_or_default()
}

/// Daily: downloads the item list when it changed, keeps it on disk and
/// publishes its index.
pub fn refresh_market_items(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = crate::app::paths::cache_dir();
    let stored_etag = std::fs::read_to_string(dir.join(ETAG_FILE)).ok();
    let send_etag = if force || state.market().is_empty() {
        None
    } else {
        stored_etag.as_deref()
    };
    let fetched = get_conditional(&hexdesk_market::api::items().url, send_etag);
    let status = |source, warning: Option<String>| {
        state
            .cache
            .report("market-items", source, warning, clock::now_unix())
    };
    let (body, etag) = match fetched {
        Ok(Fetched::NotModified) => {
            status(Source::Fresh, None);
            return Ok(());
        }
        Ok(Fetched::New(body, etag)) => (body, etag),
        Err(e) => {
            let source = if state.market().is_empty() {
                Source::Fallback
            } else {
                Source::Stale
            };
            status(
                source,
                Some(format!("market items: the refresh failed: {e}")),
            );
            return Err(e);
        }
    };
    let index = serde_json::from_str(&body)
        .ok()
        .and_then(|json| MarketIndex::parse(&json))
        .ok_or_else(|| "market items: the answer lists no items".to_string())?;
    if let Err(e) = hexdesk_persist::atomic_write(&dir.join(ITEMS_FILE), body.as_bytes()) {
        warn!("cannot store the market items: {e}");
    }
    match etag {
        Some(tag) => {
            let _ = hexdesk_persist::atomic_write(&dir.join(ETAG_FILE), tag.as_bytes());
        }
        None => {
            let _ = std::fs::remove_file(dir.join(ETAG_FILE));
        }
    }
    info!(target: "hexdesk::market", items = index.len(), "market items refreshed");
    state.publish_market(Arc::new(index));
    status(Source::Refreshed, None);
    // The screens read slugs with the catalogue, so they refresh on this event.
    let _ = app.emit(events::CATALOGUE_UPDATED, state.catalogue().items.len());
    Ok(())
}

/// One bulk price file: downloaded when its ETag changed, else the stored
/// copy, with whether it was downloaded.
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
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    };
    let etag = if force {
        None
    } else {
        etags.get(name).cloned()
    };
    match get_conditional(url, etag.as_deref())? {
        Fetched::NotModified => Ok((stored(), false)),
        Fetched::New(body, new_etag) => {
            if let Err(error) = hexdesk_persist::atomic_write(&path, body.as_bytes()) {
                warn!("cannot store {name}: {error}");
            }
            match new_etag {
                Some(tag) => etags.insert(name.to_string(), tag),
                None => etags.remove(name),
            };
            Ok((serde_json::from_str(&body).ok(), true))
        }
    }
}

/// Puts the bulk prices of the day in the price store when either source file
/// changed or the store holds no current bulk price.
pub(crate) fn refresh_bulk_prices(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = crate::app::paths::cache_dir().join(BULK_DIR);
    let _ = std::fs::create_dir_all(&dir);
    let etags_path = dir.join("etags.json");
    let mut etags: HashMap<String, String> = std::fs::read(&etags_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();

    let report = |source, warning: Option<String>| {
        state
            .cache
            .report("bulk-prices", source, warning, clock::now_unix())
    };
    let has_bulk = |now| {
        state
            .prices
            .lock()
            .unwrap_or_else(|error| error.into_inner())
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
        Err(error) => {
            let source = if has_bulk(clock::now_unix()) {
                Source::Stale
            } else {
                Source::Fallback
            };
            report(
                source,
                Some(format!("bulk prices: the refresh failed: {error}")),
            );
            return Err(error);
        }
    };

    let now = clock::now_unix();
    if !items_new && !prices_new && has_bulk(now) {
        report(Source::Fresh, None);
        return Ok(());
    }
    let by_slug =
        hexdesk_market::bulk::parse(&items.unwrap_or_default(), &prices.unwrap_or_default())
            .map_err(|error| {
                let message = format!("bulk prices: {error}");
                report(Source::Stale, Some(message.clone()));
                message
            })?;
    info!(target: "hexdesk::market", prices = by_slug.len(), "bulk prices stored");
    state
        .prices
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .set_bulk(by_slug, now);
    save_price_store(&state.prices_path, &state.prices);
    report(Source::Refreshed, None);
    let _ = app.emit(events::BULK_PRICES_UPDATED, ());
    Ok(())
}
