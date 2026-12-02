//! Market snapshots: stored prices, the warframe.market item list and daily
//! bulk-price refreshes.

pub(crate) mod client;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use hexdesk_catalogue::WfcdItem;
use hexdesk_data::{Fetched, Source};
use hexdesk_diag::{debug, info as diag_info, DiagError, Kind, Source as DiagSource};
use hexdesk_market::{entry_of, MarketIndex, PriceStore, WfmTopItem};
use tauri::{Emitter, Manager};
use tracing::{info, warn};

use crate::app::state::AppState;
use crate::app::{clock, events};
use client::sanitize_display_name;

/// Market state shared by the market commands and workers.
pub(crate) struct Market {
    /// The warframe.market client with its session and caches.
    pub client: Arc<client::Wfm>,
    /// The warframe.market item list indexed by game item.
    index: RwLock<Arc<MarketIndex>>,
    /// Live and bulk market prices by slug.
    pub prices: Arc<Mutex<PriceStore>>,
    pub prices_path: PathBuf,
    /// Normal-priority market slugs waiting for a price fetch.
    pub price_queue: Arc<Mutex<VecDeque<String>>>,
    /// Price slugs requested by a foreground item view.
    pub priority_queue: Arc<Mutex<VecDeque<String>>>,
    pub queue_started: Arc<AtomicBool>,
    /// Where the top-items scan is stored between runs.
    pub top_path: PathBuf,
    /// IDs of Riven auctions created through HexDesk.
    pub auction_ids: Mutex<Vec<String>>,
    pub auction_ids_path: PathBuf,
}

impl Market {
    /// Loads the stored index, prices and auction ids.
    pub(crate) fn load(cache_dir: &Path, data_dir: &Path) -> Market {
        let prices_path = cache_dir.join("prices.json");
        let auction_ids_path = data_dir.join("auction_ids.json");
        let auction_ids = std::fs::read_to_string(&auction_ids_path)
            .ok()
            .and_then(|contents| serde_json::from_str(&contents).ok())
            .unwrap_or_default();
        Market {
            client: Arc::new(client::Wfm::new()),
            index: RwLock::new(Arc::new(load_index(cache_dir))),
            prices: Arc::new(Mutex::new(load_price_store(&prices_path))),
            prices_path,
            price_queue: Arc::default(),
            priority_queue: Arc::default(),
            queue_started: Arc::default(),
            top_path: cache_dir.join("wfm_top_cache.json"),
            auction_ids: Mutex::new(auction_ids),
            auction_ids_path,
        }
    }

    /// The current market item index.
    pub(crate) fn index(&self) -> Arc<MarketIndex> {
        Arc::clone(&self.index.read().unwrap_or_else(|e| e.into_inner()))
    }

    pub(crate) fn publish_index(&self, index: Arc<MarketIndex>) {
        *self.index.write().unwrap_or_else(|e| e.into_inner()) = index;
    }

    /// The known price of every catalogue item that has one, by game path.
    pub(crate) fn item_prices(
        &self,
        catalogue: &hexdesk_catalogue::Catalogue,
    ) -> HashMap<String, u32> {
        let now = clock::now_unix();
        let entries = hexdesk_market::entries(catalogue, &self.index());
        let store = self
            .prices
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        entries
            .into_iter()
            .filter_map(|(unique, entry)| {
                let plat = store.get(&entry.item?.slug, now)?.plat?;
                Some((unique, plat))
            })
            .collect()
    }
}

/// Where the last `/v2/items` answer is kept, and the ETag it came with.
const ITEMS_FILE: &str = "market_items.json";
const ETAG_FILE: &str = "market_items.etag";
const BULK_DIR: &str = "bulk_prices";
const SOURCE_TIMEOUT: Duration = Duration::from_secs(300);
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

#[derive(serde::Serialize, Clone)]
struct WfmPriceUpdate {
    url_name: String,
    sell_median: Option<u32>,
    tradeable: bool,
}

type ArcaneCandidate = (String, String, Option<String>);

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
fn load_price_store(path: &Path) -> PriceStore {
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

/// Starts the rate-limited live-price worker unless it is already running.
pub(crate) fn start_price_queue(app: tauri::AppHandle, state: &AppState) -> Result<(), String> {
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

/// The index of the stored `/v2/items` answer; empty when none is stored.
fn load_index(cache_dir: &Path) -> MarketIndex {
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
    let (body, etag) = match fetched {
        Ok(Fetched::NotModified) => {
            status(Source::Fresh, None);
            return Ok(());
        }
        Ok(Fetched::New(body, etag)) => (body, etag),
        Err(e) => {
            let source = if state.market.index().is_empty() {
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
    state.market.publish_index(Arc::new(index));
    status(Source::Refreshed, None);
    // The screens read slugs with the catalogue, so they refresh on this event.
    let _ = app.emit(
        events::CATALOGUE_UPDATED,
        state.catalogue.current().items.len(),
    );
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

fn start_top_scan(app: tauri::AppHandle) {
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
                    catalogue_item.image_name.clone(),
                ))
            })
            .collect();
        drop(market);
        let image_index = index_images(&catalogue.items);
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
                        image_name: None,
                        unit_price: price,
                        daily_volume,
                        total_value_7d: (price as f64 * daily_volume * 7.0) as u64,
                    });
                }
                completed += 1;
                report_progress(completed);
            }

            for (name, slug, image_name) in &arcane_candidates {
                if let Some((price, daily_volume)) = wfm.stats_7day(slug) {
                    items.push(WfmTopItem {
                        name: name.clone(),
                        url_name: slug.clone(),
                        image_name: image_name.clone(),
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
            backfill_images(&mut items, &image_index);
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

fn index_images(items: &[WfcdItem]) -> HashMap<String, String> {
    items
        .iter()
        .filter_map(|item| Some((item.name.to_lowercase(), item.image_name.clone()?)))
        .collect()
}

fn image_index(state: &AppState) -> HashMap<String, String> {
    index_images(&state.catalogue.current().items)
}

fn backfill_images(items: &mut [WfmTopItem], index: &HashMap<String, String>) {
    for item in items.iter_mut() {
        if item.image_name.is_some() {
            continue;
        }
        let lower = item.name.to_lowercase();
        let Some(base) = lower.strip_suffix(" set") else {
            continue;
        };
        item.image_name = index.get(base).cloned();
    }
}

pub(crate) async fn top_items(app: tauri::AppHandle) -> Result<Vec<WfmTopItem>, String> {
    let state = app.state::<AppState>();
    if let Some(items) = state.market.client.cached_top_items(TOP_TTL) {
        return Ok(items);
    }

    let disk_cache_path = state.market.top_path.clone();
    if let Ok(contents) = std::fs::read_to_string(&disk_cache_path) {
        if let Ok(mut cache) = serde_json::from_str::<TopDiskCache>(&contents) {
            if !cache.items.is_empty() {
                backfill_images(&mut cache.items, &image_index(&state));
                let fresh = clock::now_unix().saturating_sub(cache.saved_at) < TOP_TTL.as_secs();
                state.market.client.set_top_items(cache.items.clone());
                if fresh {
                    return Ok(cache.items);
                }
            }
        }
    }

    if let Some(items) = state.market.client.top_items() {
        start_top_scan(app.clone());
        return Ok(items);
    }

    start_top_scan(app.clone());
    for _ in 0..150u32 {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if let Some(items) = state.market.client.cached_top_items(TOP_TTL) {
            return Ok(items);
        }
    }
    Err("WFM top items scan timed out".to_string())
}

pub(crate) fn refresh_wfm_top(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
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
    start_top_scan(app.clone());
    Ok(())
}
