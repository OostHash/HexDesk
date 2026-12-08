//! The price queue: fetches live prices for the slugs the UI asks for, item
//! views first, within the warframe.market rate rules.

use std::sync::atomic::Ordering;
use std::time::Duration;

use hexdesk_diag::debug;
use tauri::Emitter;

use super::save_price_store;
use crate::app::state::AppState;
use crate::app::{clock, events};

#[derive(serde::Serialize, Clone)]
struct WfmPriceUpdate {
    url_name: String,
    sell_median: Option<u32>,
    tradeable: bool,
}

#[derive(serde::Serialize, Clone)]
struct WfmPriceSkipped {
    url_name: String,
}

/// Starts the rate-limited live-price worker unless it is already running.
pub(crate) fn start(app: tauri::AppHandle, state: &AppState) -> Result<(), String> {
    if state.market.queue_started.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let queue = state.market.price_queue.clone();
    let priority_queue = state.market.priority_queue.clone();
    let wfm = state.market.client.clone();
    let prices = state.market.prices.clone();
    let prices_path = state.market.prices_path.clone();

    std::thread::spawn(move || loop {
        let slug = priority_queue
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .pop_front()
            .or_else(|| {
                queue
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .pop_front()
            });
        let Some(slug) = slug else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };

        if prices
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(&slug, clock::now_unix())
            .is_some()
        {
            continue;
        }

        let price = match wfm.price_with_fallback(&slug) {
            Ok(price) => price,
            Err(error) => {
                // Request diagnostics are recorded by the client at their source.
                debug!(market, slug = %slug, error = %error, "Price lookup skipped");
                let _ = app.emit(
                    events::WFM_PRICE_SKIPPED,
                    WfmPriceSkipped { url_name: slug },
                );
                continue;
            }
        };
        let tradeable = price.is_some();
        prices
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .set_live(slug.clone(), price, clock::now_unix());
        save_price_store(&prices_path, &prices);
        let _ = app.emit(
            events::WFM_PRICE_UPDATE,
            WfmPriceUpdate {
                url_name: slug,
                sell_median: price,
                tradeable,
            },
        );
    });

    Ok(())
}
