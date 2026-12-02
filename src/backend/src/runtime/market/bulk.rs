//! Bulk prices: one stored file per market source, refreshed hourly into
//! the price store.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use hexdesk_data::{Fetched, Source};
use tauri::{Emitter, Manager};
use tracing::{info, warn};

use super::{get_conditional, save_price_store};
use crate::app::state::AppState;
use crate::app::{clock, events};

const BULK_DIR: &str = "bulk_prices";

/// One bulk price file: a new body with its ETag, or the stored copy.
struct BulkFile {
    name: &'static str,
    path: PathBuf,
    body: String,
    /// The ETag of a new body, which is not stored yet.
    new: Option<Option<String>>,
}

impl BulkFile {
    /// Downloads the file when its ETag changed or no copy is stored.
    fn fetch(
        dir: &Path,
        name: &'static str,
        url: &str,
        etags: &HashMap<String, String>,
        force: bool,
    ) -> Result<BulkFile, String> {
        let path = dir.join(format!("{name}.json"));
        let stored = std::fs::read_to_string(&path).ok();
        let etag = etags
            .get(name)
            .filter(|_| !force && stored.is_some())
            .map(String::as_str);
        let (body, new) = match get_conditional(url, etag)? {
            Fetched::New(body, tag) => (body, Some(tag)),
            Fetched::NotModified => (
                stored.ok_or_else(|| format!("{url}: no stored copy"))?,
                None,
            ),
        };
        Ok(BulkFile {
            name,
            path,
            body,
            new,
        })
    }

    /// Stores a new body and notes its ETag.
    fn store(self, etags: &mut HashMap<String, String>) {
        let Some(tag) = self.new else { return };
        if let Err(error) = hexdesk_persist::atomic_write(&self.path, self.body.as_bytes()) {
            warn!("cannot store {}: {error}", self.name);
            etags.remove(self.name);
            return;
        }
        crate::runtime::provenance::record_stored(
            &format!("bulk-prices/{}", self.name),
            &self.body,
            tag.as_deref(),
        );
        match tag {
            Some(tag) => etags.insert(self.name.to_string(), tag),
            None => etags.remove(self.name),
        };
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

    let failed = |error: String| {
        let source = if has_bulk(clock::now_unix()) {
            Source::Stale
        } else {
            Source::Fallback
        };
        report(
            source,
            Some(format!("bulk prices: the refresh failed: {error}")),
        );
        Err(error)
    };
    let fetched = BulkFile::fetch(
        &dir,
        "items",
        &hexdesk_market::bulk::items().url,
        &etags,
        force,
    )
    .and_then(|items| {
        let prices = BulkFile::fetch(
            &dir,
            "prices",
            &hexdesk_market::bulk::prices().url,
            &etags,
            force,
        )?;
        Ok((items, prices))
    });
    let (items, prices) = match fetched {
        Ok(files) => files,
        Err(error) => return failed(error),
    };

    let now = clock::now_unix();
    if items.new.is_none() && prices.new.is_none() && has_bulk(now) {
        report(Source::Fresh, None);
        return Ok(());
    }
    let by_slug = match hexdesk_market::bulk::from_bodies(&items.body, &prices.body) {
        Ok(by_slug) => by_slug,
        Err(error) => {
            super::reject("bulk-prices", &error, items.body.len() + prices.body.len());
            if items.new.is_none() && prices.new.is_none() {
                // The stored copies are unusable, so the next refresh downloads them.
                let _ = std::fs::remove_file(&etags_path);
            }
            return failed(error.to_string());
        }
    };
    items.store(&mut etags);
    prices.store(&mut etags);
    if let Ok(bytes) = serde_json::to_vec(&etags) {
        let _ = hexdesk_persist::atomic_write(&etags_path, &bytes);
    }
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
