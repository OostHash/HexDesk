use hexdesk_diag::debug;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use tauri::{Emitter, State};

use crate::app_state::AppState;
use crate::events;
use crate::inventory_state::{load_inventory_state_cache, CachedItem};
use hexdesk_persist::atomic_write;

// ─── WFM price queue ──────────────────────────────────────────────────────────
// All warframe.market price fetches are routed through a single background
// thread that enforces the ≤3 req/sec rate limit globally. The frontend enqueues
// slugs via wfm_queue_prices / wfm_queue_price_priority and listens for
// "wfm-price-update" events instead of calling fetch_wfm_price directly.

#[derive(serde::Serialize, Clone)]
struct WfmPriceUpdate {
    url_name: String,
    sell_median: Option<u32>,
    tradeable: bool,
}

/// Start the WFM price queue drain thread (no-op if already running).
/// Must be called after fetch_item_list so wfcd_items is populated.
#[tauri::command]
pub(crate) fn start_wfm_queue(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if state.wfm_queue_started.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    // slug → unique_name of every catalogue item warframe.market lists, so a
    // fetched price can be stored against the item.
    let slug_map: HashMap<String, String> =
        crate::market::entries(&state.catalogue(), &state.market())
            .into_iter()
            .filter_map(|(unique, entry)| Some((entry.item?.slug, unique)))
            .collect();

    // Pre-populate the in-memory price cache from inventory_state_cache.json so that
    // wfm_get_cached_prices() returns previously-fetched prices immediately on startup
    // and the queue drain skips slugs that already have a fresh price.
    {
        let disk = load_inventory_state_cache(&state.inventory_state_cache_path);
        let slug_of: HashMap<&str, &str> = slug_map
            .iter()
            .map(|(s, u)| (u.as_str(), s.as_str()))
            .collect();
        for item in disk.items.values() {
            // Only insert if we have a price; None entries are kept absent so they get re-queued.
            if let (Some(slug), Some(p)) = (slug_of.get(item.unique_name.as_str()), item.wfm_price)
            {
                state.wfm.cache_price(slug.to_string(), Some(p));
            }
        }
    }

    let queue = state.wfm_price_queue.clone();
    let priority_queue = state.wfm_priority_queue.clone();
    let wfm = state.wfm.clone();
    let cache_path = state.inventory_state_cache_path.clone();

    std::thread::spawn(move || {
        loop {
            // Priority queue drains first; fall back to normal queue.
            let slug = {
                let mut pq = priority_queue.lock().unwrap_or_else(|e| e.into_inner());
                pq.pop_front()
            }
            .or_else(|| {
                let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
                q.pop_front()
            });

            let slug = match slug {
                Some(s) => s,
                None => {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    continue;
                }
            };

            // Skip if already cached (avoid redundant API calls within a session).
            if wfm.is_price_cached(&slug) {
                continue;
            }

            // Fetch — the rate limiter inside enforces the 3 req/sec limit.
            let price = match wfm.price_with_fallback(&slug) {
                Ok(p) => p,
                Err(e) => {
                    // The request failure itself is already logged.
                    debug!(market, slug = %slug, error = %e, "Price lookup skipped");
                    continue;
                }
            };
            let tradeable = price.is_some();

            // Update in-memory cache.
            wfm.cache_price(slug.clone(), price);

            // Write price + tradeable_wfm into inventory_state_cache.json if we know the item.
            if let Some(unique_name) = slug_map.get(&slug) {
                let mut inv = load_inventory_state_cache(&cache_path);
                let entry = inv
                    .items
                    .entry(unique_name.clone())
                    .or_insert_with(|| CachedItem {
                        unique_name: unique_name.clone(),
                        ..Default::default()
                    });
                entry.wfm_price = price;
                entry.tradeable_wfm = tradeable;
                if let Ok(json) = serde_json::to_string(&inv) {
                    let _ = atomic_write(&cache_path, json.as_bytes());
                }
            }

            // Notify the frontend.
            let _ = app.emit(
                events::WFM_PRICE_UPDATE,
                WfmPriceUpdate {
                    url_name: slug,
                    sell_median: price,
                    tradeable,
                },
            );
        }
    });

    Ok(())
}

/// Add slugs to the normal-priority WFM price queue.
/// Slugs already cached in-memory are silently skipped.
#[tauri::command]
pub(crate) fn wfm_queue_prices(state: State<'_, AppState>, url_names: Vec<String>) {
    let mut q = state
        .wfm_price_queue
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    // Snapshot existing queue entries to deduplicate without holding a borrow during push_back.
    let already_queued: std::collections::HashSet<String> = q.iter().cloned().collect();
    for slug in url_names {
        if !state.wfm.is_price_cached(&slug) && !already_queued.contains(&slug) {
            q.push_back(slug);
        }
    }
}

/// Push a single slug to the front of the priority queue (for popup / on-demand fetches).
/// Forces a fresh fetch even if cached.
#[tauri::command]
pub(crate) fn wfm_queue_price_priority(state: State<'_, AppState>, url_name: String) {
    // Remove any existing cached entry so the drain thread fetches fresh.
    state.wfm.uncache_price(&url_name);
    state
        .wfm_priority_queue
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push_front(url_name);
}

/// Return the current in-memory WFM price cache (slug → price).
/// Frontend calls this on startup to populate prices without waiting for the queue.
#[tauri::command]
pub(crate) fn wfm_get_cached_prices(state: State<'_, AppState>) -> HashMap<String, Option<u32>> {
    state.wfm.cached_prices()
}
