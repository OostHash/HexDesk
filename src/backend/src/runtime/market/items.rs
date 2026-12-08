//! The warframe.market item list: its stored copy, its daily refresh and the
//! index of game items it is published as.

use std::path::Path;
use std::sync::Arc;

use hexdesk_data::{Fetched, Source};
use hexdesk_market::MarketIndex;
use tauri::{Emitter, Manager};
use tracing::{info, warn};

use super::get_conditional;
use crate::app::state::AppState;
use crate::app::{clock, events};

/// Where the last `/v2/items` answer is kept, and the ETag it came with.
const ITEMS_FILE: &str = "market_items.json";

const ETAG_FILE: &str = "market_items.etag";

/// The index of the stored `/v2/items` answer; empty when no usable one is
/// stored.
pub(super) fn load_index(cache_dir: &Path) -> MarketIndex {
    std::fs::read_to_string(cache_dir.join(ITEMS_FILE))
        .ok()
        .and_then(|body| MarketIndex::from_answer(&body).ok())
        .unwrap_or_default()
}

/// Daily: downloads the item list when it changed, keeps it on disk and
/// publishes its index.
pub(crate) fn refresh(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = crate::app::paths::cache_dir();
    let stored_etag = std::fs::read_to_string(dir.join(ETAG_FILE)).ok();
    let send_etag = if force || state.market.index().is_empty() {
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
    let failed = |e: String| {
        let source = if state.market.index().is_empty() {
            Source::Fallback
        } else {
            Source::Stale
        };
        status(
            source,
            Some(format!("market items: the refresh failed: {e}")),
        );
        Err(e)
    };
    let (body, etag) = match fetched {
        Ok(Fetched::NotModified) => {
            status(Source::Fresh, None);
            return Ok(());
        }
        Ok(Fetched::New(body, etag)) => (body, etag),
        Err(e) => return failed(e),
    };
    let index = match MarketIndex::from_answer(&body) {
        Ok(index) => index,
        Err(e) => {
            super::reject("market-items", &e, body.len());
            return failed(e.to_string());
        }
    };
    match hexdesk_persist::atomic_write(&dir.join(ITEMS_FILE), body.as_bytes()) {
        Ok(()) => crate::runtime::provenance::record_stored("market-items", &body, etag.as_deref()),
        Err(e) => warn!("cannot store the market items: {e}"),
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
    state.market.publish_index(Arc::new(index));
    status(Source::Refreshed, None);
    // The screens read slugs with the catalogue, so they refresh on this event.
    let _ = app.emit(
        events::CATALOGUE_UPDATED,
        state.catalogue.current().items.len(),
    );
    Ok(())
}
