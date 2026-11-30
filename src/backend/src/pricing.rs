use std::collections::HashMap;
use std::path::PathBuf;
use tauri::{Emitter, Manager, State};

use crate::app_state::AppState;
use crate::{cache, refresh};

/// Delete the bulk price cache and re-fetch from the HexDeskPricing mirror.
/// Updates both relics_run_prices and the WFM price cache in-place.
#[tauri::command]
pub(crate) async fn refresh_bulk_prices(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let (by_name, by_slug) = tauri::async_runtime::spawn_blocking(fetch_relics_run_data)
        .await
        .map_err(|e| e.to_string())?;

    if by_name.is_empty() {
        return Err("Failed to fetch bulk prices — check your internet connection.".to_string());
    }

    let today = jiff::ZonedDateTime::now().strftime("%Y-%m-%d").to_string();
    let j = serde_json::json!({ "date": today, "by_name": &by_name, "by_slug": &by_slug });
    if let Ok(s) = serde_json::to_string(&j) {
        let _ = hexdesk_persist::atomic_write(&state.relics_run_prices_cache_path, s.as_bytes());
    }

    *state.relics_run_prices.lock().map_err(|e| e.to_string())? = by_name;
    for (slug, price) in by_slug {
        state.wfm.cache_price(slug, Some(price));
    }
    let _ = app.emit(crate::events::BULK_PRICES_UPDATED, ());
    Ok(())
}

/// Return the in-memory bulk price map (lowercase display name → plat).
/// Loaded at startup from relics_run_prices.json and refreshed daily.
#[tauri::command]
pub(crate) fn get_bulk_prices(state: State<'_, AppState>) -> HashMap<String, u32> {
    state
        .relics_run_prices
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Load today's relics.run price cache from disk.
/// Returns (by_name, by_slug) or None if missing/stale.
pub(crate) fn load_relics_run_cache(
    path: &PathBuf,
) -> Option<(HashMap<String, u32>, HashMap<String, u32>)> {
    let s = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&s).ok()?;
    let today = jiff::ZonedDateTime::now().strftime("%Y-%m-%d").to_string();
    if v.get("date").and_then(|d| d.as_str()) != Some(today.as_str()) {
        return None;
    }
    let by_name: HashMap<String, u32> = serde_json::from_value(v["by_name"].clone()).ok()?;
    let by_slug: HashMap<String, u32> = serde_json::from_value(v["by_slug"].clone()).ok()?;
    Some((by_name, by_slug))
}

/// The bulk prices from the HexDeskPricing mirror, as (by lower-cased name,
/// by slug). Empty when a file could not be loaded.
#[tracing::instrument(target = "hexdesk::market", level = "debug", skip_all)]
pub(crate) fn fetch_relics_run_data() -> (HashMap<String, u32>, HashMap<String, u32>) {
    let items =
        crate::net::get_json::<Vec<serde_json::Value>>(&hexdesk_market::bulk::items().url, None)
            .unwrap_or_default();
    let prices: serde_json::Value =
        crate::net::get_json(&hexdesk_market::bulk::prices().url, None).unwrap_or_default();
    hexdesk_market::bulk::parse(items, &prices)
}

pub fn refresh_bulk_prices_task(app: &tauri::AppHandle, _force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let path = state.relics_run_prices_cache_path.clone();
    let (by_name, by_slug) = fetch_relics_run_data();
    if by_name.is_empty() {
        return Err("bulk prices fetch returned no data".to_string());
    }
    let today = jiff::ZonedDateTime::now().strftime("%Y-%m-%d").to_string();
    let j = serde_json::json!({ "date": today, "by_name": &by_name, "by_slug": &by_slug });
    if let Ok(s) = serde_json::to_string(&j) {
        let _ = hexdesk_persist::atomic_write(&path, s.as_bytes());
    }
    *state
        .relics_run_prices
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = by_name;
    for (slug, price) in by_slug {
        state.wfm.cache_price(slug, Some(price));
    }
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
