use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use hexdesk_catalogue::Catalogue;
pub use hexdesk_catalogue::CorrectionEntry;
use hexdesk_market::MarketIndex;
use hexdesk_worldstate::Names;

use crate::runtime::market::client::Wfm;

/// Bundled corrections file embedded at compile time. Never absent at runtime.
const BUNDLED_CORRECTIONS: &str = include_str!("../../resources/corrections.json");

/// Bundled corrections, overridden per path by the user's file.
pub(crate) fn load_corrections(user_path: &std::path::Path) -> HashMap<String, CorrectionEntry> {
    let user = std::fs::read_to_string(user_path).ok();
    hexdesk_catalogue::merge_corrections(BUNDLED_CORRECTIONS, user.as_deref())
}

/// The worldstate, its names and the news as last fetched.
#[derive(Default)]
pub(crate) struct Published {
    raw: RwLock<Option<Arc<serde_json::Value>>>,
    names: RwLock<Arc<Names>>,
    news: RwLock<Option<Arc<serde_json::Value>>>,
}

impl Published {
    pub(crate) fn new(names: Names) -> Published {
        Published {
            names: RwLock::new(Arc::new(names)),
            ..Published::default()
        }
    }

    pub(crate) fn raw(&self) -> Option<Arc<serde_json::Value>> {
        self.raw.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn names(&self) -> Arc<Names> {
        Arc::clone(&self.names.read().unwrap_or_else(|e| e.into_inner()))
    }

    pub(crate) fn news(&self) -> Option<Arc<serde_json::Value>> {
        self.news.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn publish_raw(&self, raw: serde_json::Value) {
        *self.raw.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(raw));
    }

    pub(crate) fn publish_news(&self, news: serde_json::Value) {
        *self.news.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(news));
    }

    pub(crate) fn publish_names(&self, names: Names) {
        *self.names.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(names);
    }
}

pub struct AppState {
    pub db_path: PathBuf,
    /// Where the catalogue snapshot is stored between runs.
    pub catalogue_path: PathBuf,
    pub quantities_cache_path: PathBuf,
    pub inventory_state_cache_path: PathBuf,
    pub settings: Arc<hexdesk_persist::Settings>,
    /// Availability and freshness of each data source.
    pub cache: hexdesk_data::CacheStatuses,
    /// Durable user records behind repository methods.
    pub database: Mutex<hexdesk_persist::Database>,
    /// The catalogue and player rules' view built from the same snapshot.
    pub catalogue_snapshot: RwLock<CatalogueSnapshot>,
    /// The warframe.market item list indexed by game item.
    pub market_index: RwLock<Arc<MarketIndex>>,
    /// Last-known stackable quantities from memory scans.
    pub current_quantities: Arc<Mutex<HashMap<String, i64>>>,
    /// Stable unique items seen in consecutive scans.
    pub unique_quantities: Arc<Mutex<HashMap<String, i64>>>,
    /// Mod and arcane counts, including copies by rank.
    pub current_mods: Arc<Mutex<HashMap<String, hexdesk_blob::ModCount>>>,
    /// Last-known crafting jobs from memory scans.
    pub current_crafting: Arc<Mutex<Vec<hexdesk_player::CraftingJob>>>,
    pub monitor_active: Arc<AtomicBool>,
    pub wfm: Arc<Wfm>,
    /// Normal-priority market slugs waiting for a price fetch.
    pub wfm_price_queue: Arc<Mutex<std::collections::VecDeque<String>>>,
    /// Price slugs requested by a foreground item view.
    pub wfm_priority_queue: Arc<Mutex<std::collections::VecDeque<String>>>,
    pub wfm_queue_started: Arc<AtomicBool>,
    pub wfm_top_cache_path: PathBuf,
    /// IDs of Riven auctions created through HexDesk.
    pub auction_ids: Mutex<Vec<String>>,
    pub auction_ids_path: PathBuf,
    pub img_cache_dir: PathBuf,
    /// Port of the local image server; zero until application setup.
    pub img_server_port: Mutex<u16>,
    /// Account name observed in EE.log.
    pub local_player_name: Arc<Mutex<Option<String>>>,
    /// Reward payload retained until its overlay reads it.
    pub pending_relic_rewards: Mutex<Option<serde_json::Value>>,
    /// Live and bulk market prices by slug.
    pub prices: Arc<Mutex<hexdesk_market::PriceStore>>,
    pub prices_path: PathBuf,
    pub player: RwLock<Arc<hexdesk_player::PlayerState>>,
    /// Published worldstate, names and news.
    pub worldstate: Published,
    pub corrections: HashMap<String, CorrectionEntry>,
    /// Wakes the game-process watcher before its scheduled check.
    pub force_pid_check: Arc<AtomicBool>,
    pub game_running: Arc<AtomicBool>,
    pub relic_pick_overlay_enabled: Arc<AtomicBool>,
    pub relic_reward_overlay_enabled: Arc<AtomicBool>,
    pub overlay_manual: Arc<AtomicBool>,
    pub riven_overlay_enabled: Arc<AtomicBool>,
    pub overlays_enabled: Arc<AtomicBool>,
}

pub struct CatalogueSnapshot {
    catalogue: Arc<Catalogue>,
    player: Arc<hexdesk_player::Catalogue>,
}

impl CatalogueSnapshot {
    pub fn new(catalogue: Arc<Catalogue>) -> CatalogueSnapshot {
        let player = Arc::new(crate::commands::player::catalogue_of(&catalogue));
        CatalogueSnapshot { catalogue, player }
    }
}

impl AppState {
    /// Returns one coherent catalogue snapshot.
    pub fn catalogue(&self) -> Arc<Catalogue> {
        Arc::clone(
            &self
                .catalogue_snapshot
                .read()
                .unwrap_or_else(|error| error.into_inner())
                .catalogue,
        )
    }

    /// Returns the player rules' view of the same catalogue snapshot.
    pub fn player_catalogue(&self) -> Arc<hexdesk_player::Catalogue> {
        Arc::clone(
            &self
                .catalogue_snapshot
                .read()
                .unwrap_or_else(|error| error.into_inner())
                .player,
        )
    }

    /// Returns the player state published by the last scan.
    pub fn player(&self) -> Arc<hexdesk_player::PlayerState> {
        Arc::clone(
            &self
                .player
                .read()
                .unwrap_or_else(|error| error.into_inner()),
        )
    }

    /// Returns the current market item index.
    pub fn market(&self) -> Arc<MarketIndex> {
        Arc::clone(
            &self
                .market_index
                .read()
                .unwrap_or_else(|error| error.into_inner()),
        )
    }

    pub fn publish_market(&self, index: Arc<MarketIndex>) {
        *self
            .market_index
            .write()
            .unwrap_or_else(|error| error.into_inner()) = index;
    }

    pub fn publish_catalogue(&self, catalogue: Arc<Catalogue>) {
        let snapshot = CatalogueSnapshot::new(catalogue);
        *self
            .catalogue_snapshot
            .write()
            .unwrap_or_else(|error| error.into_inner()) = snapshot;
    }
}
