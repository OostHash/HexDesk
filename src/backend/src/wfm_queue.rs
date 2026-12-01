use hexdesk_diag::debug;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use tauri::{Emitter, State};

use crate::app::events;
use crate::app::state::AppState;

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

    let queue = state.wfm_price_queue.clone();
    let priority_queue = state.wfm_priority_queue.clone();
    let wfm = state.wfm.clone();
    let prices = state.prices.clone();
    let prices_path = state.prices_path.clone();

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
            if prices
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&slug, crate::app::clock::now_unix())
                .is_some()
            {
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

            prices.lock().unwrap_or_else(|e| e.into_inner()).set_live(
                slug.clone(),
                price,
                crate::app::clock::now_unix(),
            );
            crate::runtime::market::save_price_store(&prices_path, &prices);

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
/// Slugs with a current price are skipped.
#[tauri::command]
pub(crate) fn wfm_queue_prices(state: State<'_, AppState>, url_names: Vec<String>) {
    let mut q = state
        .wfm_price_queue
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let store = state.prices.lock().unwrap_or_else(|e| e.into_inner());
    let now = crate::app::clock::now_unix();
    // Snapshot existing queue entries to deduplicate without holding a borrow during push_back.
    let already_queued: std::collections::HashSet<String> = q.iter().cloned().collect();
    for slug in url_names {
        if store.get(&slug, now).is_none() && !already_queued.contains(&slug) {
            q.push_back(slug);
        }
    }
}

/// Push a single slug to the front of the priority queue (for popup / on-demand fetches).
/// Forces a fresh fetch even when a price is stored.
#[tauri::command]
pub(crate) fn wfm_queue_price_priority(state: State<'_, AppState>, url_name: String) {
    // Forget the stored price so the drain thread fetches a fresh one.
    state
        .prices
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .forget(&url_name);
    state
        .wfm_priority_queue
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push_front(url_name);
}

/// Every current price by slug, live and bulk; `None` for an item the
/// market does not list. The frontend reads it at startup instead of waiting
/// for the queue.
#[tauri::command]
pub(crate) fn wfm_get_cached_prices(state: State<'_, AppState>) -> HashMap<String, Option<u32>> {
    state
        .prices
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .current(crate::app::clock::now_unix())
}
