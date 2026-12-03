//! The top-items scan: the items traded most by volume over seven days,
//! cached in memory and on disk and refreshed every few hours.

use std::collections::HashMap;
use std::time::Duration;

use hexdesk_catalogue::WfcdItem;
use hexdesk_diag::{info as diag_info, DiagError, Kind, Source as DiagSource};
use hexdesk_market::{entry_of, WfmTopItem};
use tauri::{Emitter, Manager};

use super::client::sanitize_display_name;
use crate::app::state::AppState;
use crate::app::{clock, events};

const TOP_TTL: Duration = Duration::from_secs(3 * 3600);

#[derive(serde::Serialize, serde::Deserialize)]
struct TopDiskCache {
    saved_at: u64,
    items: Vec<WfmTopItem>,
}

#[derive(serde::Serialize, Clone)]
struct TopProgress {
    completed: usize,
    total: usize,
    refreshing: bool,
}

static TOP_SCAN_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// An arcane to rank: its name, market slug and catalogue unique name.
type ArcaneCandidate = (String, String, String);

fn start_scan(app: tauri::AppHandle) {
    use std::sync::atomic::Ordering;

    if TOP_SCAN_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let previous = state.market.client.top_items();
        let refreshing = previous.is_some();
        let disk_cache_path = state.market.top_path.clone();
        let catalogue = state.catalogue.current();
        let market = state.market.index();
        let arcane_candidates: Vec<ArcaneCandidate> = catalogue
            .items
            .iter()
            .filter(|item| item.category == "Arcanes")
            .filter_map(|catalogue_item| {
                let market_item =
                    entry_of(&catalogue, &market, &catalogue_item.unique_name)?.item?;
                Some((
                    sanitize_display_name(&catalogue_item.name),
                    market_item.slug,
                    catalogue_item.unique_name.clone(),
                ))
            })
            .collect();
        drop(market);
        let icon_index = index_icons(&catalogue.items);
        drop(catalogue);
        let wfm = state.market.client.clone();
        let progress_app = app.clone();
        let scan_result = tokio::task::spawn_blocking(move || {
            let prime_sets = wfm.prime_sets();
            let total = prime_sets.len() + arcane_candidates.len();
            let mut completed = 0;
            let mut items = Vec::new();
            let report_progress = |completed| {
                let _ = progress_app.emit(
                    events::WFM_TOP_PROGRESS,
                    TopProgress {
                        completed,
                        total,
                        refreshing,
                    },
                );
            };
            report_progress(completed);

            for (name, url_name) in &prime_sets {
                if let Some((price, daily_volume)) = wfm.stats_7day(url_name) {
                    items.push(WfmTopItem {
                        name: name.clone(),
                        url_name: url_name.clone(),
                        unique_name: None,
                        unit_price: price,
                        daily_volume,
                        total_value_7d: (price as f64 * daily_volume * 7.0) as u64,
                    });
                }
                completed += 1;
                report_progress(completed);
            }

            for (name, slug, unique_name) in &arcane_candidates {
                if let Some((price, daily_volume)) = wfm.stats_7day(slug) {
                    items.push(WfmTopItem {
                        name: name.clone(),
                        url_name: slug.clone(),
                        unique_name: Some(unique_name.clone()),
                        unit_price: price,
                        daily_volume,
                        total_value_7d: (price as f64 * daily_volume * 7.0) as u64,
                    });
                }
                completed += 1;
                report_progress(completed);
            }
            items.sort_by_key(|item| std::cmp::Reverse(item.total_value_7d));
            items.truncate(10);
            backfill_icons(&mut items, &icon_index);
            items
        })
        .await;

        TOP_SCAN_RUNNING.store(false, Ordering::SeqCst);
        let results = match scan_result {
            Ok(results) => results,
            Err(error) => {
                let _ = DiagError::new(
                    DiagSource::Market,
                    Kind::Internal,
                    "Top-items scan stopped: its worker thread failed",
                )
                .caused_by_text(error)
                .log();
                return;
            }
        };
        if results.is_empty() {
            let _ = DiagError::new(
                DiagSource::Market,
                Kind::Unavailable,
                "Top-items scan found no market data",
            )
            .log();
            return;
        }

        let changed = previous.as_ref().is_none_or(|old| {
            old.iter()
                .map(|item| &item.url_name)
                .ne(results.iter().map(|item| &item.url_name))
        });
        if let Ok(json) = serde_json::to_string(&TopDiskCache {
            saved_at: clock::now_unix(),
            items: results.clone(),
        }) {
            let _ = hexdesk_persist::atomic_write(&disk_cache_path, json.as_bytes());
        }
        state.market.client.set_top_items(results.clone());
        diag_info!(
            market,
            changed,
            items = results.len(),
            "Top-items ranking refreshed"
        );
        let _ = app.emit(events::WFM_TOP_UPDATED, results);
    });
}

/// Each catalogue item by its lower-cased name.
fn index_icons(items: &[WfcdItem]) -> HashMap<String, String> {
    items
        .iter()
        .map(|item| (item.name.to_lowercase(), item.unique_name.clone()))
        .collect()
}

fn icon_index(state: &AppState) -> HashMap<String, String> {
    index_icons(&state.catalogue.current().items)
}

/// Gives each set the icon of its main item ("Nekros Prime Set" shows
/// "Nekros Prime").
fn backfill_icons(items: &mut [WfmTopItem], index: &HashMap<String, String>) {
    for item in items.iter_mut() {
        if item.unique_name.is_some() {
            continue;
        }
        let lower = item.name.to_lowercase();
        let Some(base) = lower.strip_suffix(" set") else {
            continue;
        };
        item.unique_name = index.get(base).cloned();
    }
}

pub(crate) async fn list(app: tauri::AppHandle) -> Result<Vec<WfmTopItem>, String> {
    let state = app.state::<AppState>();
    if let Some(items) = state.market.client.cached_top_items(TOP_TTL) {
        return Ok(items);
    }

    let disk_cache_path = state.market.top_path.clone();
    if let Ok(contents) = std::fs::read_to_string(&disk_cache_path) {
        if let Ok(mut cache) = serde_json::from_str::<TopDiskCache>(&contents) {
            if !cache.items.is_empty() {
                backfill_icons(&mut cache.items, &icon_index(&state));
                let fresh = clock::now_unix().saturating_sub(cache.saved_at) < TOP_TTL.as_secs();
                state.market.client.set_top_items(cache.items.clone());
                if fresh {
                    return Ok(cache.items);
                }
            }
        }
    }

    if let Some(items) = state.market.client.top_items() {
        start_scan(app.clone());
        return Ok(items);
    }

    start_scan(app.clone());
    for _ in 0..150u32 {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if let Some(items) = state.market.client.cached_top_items(TOP_TTL) {
            return Ok(items);
        }
    }
    Err("WFM top items scan timed out".to_string())
}

pub(crate) fn refresh(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    if !force
        && app
            .state::<AppState>()
            .market
            .client
            .cached_top_items(TOP_TTL)
            .is_some()
    {
        return Ok(());
    }
    start_scan(app.clone());
    Ok(())
}
