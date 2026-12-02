//! Bulk prices: one stored file per market source, refreshed hourly into
//! the price store.

use std::collections::HashMap;
use std::path::Path;

use hexdesk_data::{Fetched, Source};
use tauri::{Emitter, Manager};
use tracing::{info, warn};

use super::{get_conditional, save_price_store};
use crate::app::state::AppState;
use crate::app::{clock, events};

const BULK_DIR: &str = "bulk_prices";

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
pub(crate) fn refresh(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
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
            .market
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
        .market
        .prices
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .set_bulk(by_slug, now);
    save_price_store(&state.market.prices_path, &state.market.prices);
    report(Source::Refreshed, None);
    let _ = app.emit(events::BULK_PRICES_UPDATED, ());
    Ok(())
}
