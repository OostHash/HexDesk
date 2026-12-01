//! The warframe.market item list, and the market item of each catalogue item.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use hexdesk_data::{Fetched, Source};
use hexdesk_market::MarketIndex;
use tauri::{Emitter, Manager, State};
use tracing::{info, warn};

use crate::app::state::AppState;
use crate::app::{clock, events};

/// The market entry of a catalogue item, and the entry of each catalogue item.
pub(crate) use hexdesk_market::{entries, entry_of, MarketEntry};

/// Where the last `/v2/items` answer is kept, and the ETag it came with.
const ITEMS_FILE: &str = "market_items.json";
const ETAG_FILE: &str = "market_items.etag";

/// The index of the stored `/v2/items` answer; empty when none is stored.
pub(crate) fn load_index(cache_dir: &Path) -> MarketIndex {
    std::fs::read(cache_dir.join(ITEMS_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .and_then(|json| MarketIndex::parse(&json))
        .unwrap_or_default()
}

/// The market entry of every catalogue item warframe.market lists, by
/// unique name.
#[tauri::command]
pub(crate) fn get_market_items(state: State<AppState>) -> HashMap<String, MarketEntry> {
    entries(&state.catalogue(), &state.market())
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
    let fetched = crate::net::get_conditional(&hexdesk_market::api::items().url, send_etag);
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
