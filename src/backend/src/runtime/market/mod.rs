//! The market capability: shared state, the stored price store and the
//! warframe.market client, with the item list in `items`, bulk prices in
//! `bulk`, the live price queue in `queue`, the top-items scan in `top` and
//! the sell-order updates after a sale in `sales`, the trade whispers in
//! `whispers` and the session, its connection and the status in `presence`.

pub(crate) mod bulk;
pub(crate) mod client;
pub(crate) mod items;
pub(crate) mod presence;
pub(crate) mod queue;
pub(crate) mod sales;
pub(crate) mod top;
pub(crate) mod whispers;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use hexdesk_data::Fetched;
use hexdesk_market::{MarketIndex, PriceStore};
use tracing::warn;

use crate::app::clock;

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
    /// The trade whispers of this run.
    pub whispers: whispers::Whispers,
    /// The warframe.market connection that stays open while logged in.
    pub presence: presence::Presence,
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
            index: RwLock::new(Arc::new(items::load_index(cache_dir))),
            prices: Arc::new(Mutex::new(load_price_store(&prices_path))),
            prices_path,
            price_queue: Arc::default(),
            priority_queue: Arc::default(),
            queue_started: Arc::default(),
            top_path: cache_dir.join("wfm_top_cache.json"),
            auction_ids: Mutex::new(auction_ids),
            auction_ids_path,
            whispers: whispers::Whispers::default(),
            presence: presence::Presence::default(),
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

pub(super) const SOURCE_TIMEOUT: Duration = Duration::from_secs(300);
pub(super) fn get_conditional(url: &str, etag: Option<&str>) -> Result<Fetched<String>, String> {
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

/// Logs a body that is not used.
pub(super) fn reject(source: &str, reason: &dyn std::fmt::Display, bytes: usize) {
    warn!(target: "hexdesk::market", source, reason = %reason, bytes, "Source body rejected");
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
