use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use hexdesk_catalogue::Catalogue;
pub use hexdesk_catalogue::CorrectionEntry;
use hexdesk_market::MarketIndex;

use crate::wfm::Wfm;

use crate::monitor::CraftingJob;

type WorldstateCache = (
    std::time::Instant,
    Arc<serde_json::Value>,
    Arc<serde_json::Value>,
);

/// Bundled corrections file embedded at compile time. Never absent at runtime.
const BUNDLED_CORRECTIONS: &str = include_str!("../resources/corrections.json");

/// The bundled corrections, overridden per path by the user's file.
pub(crate) fn load_corrections(user_path: &std::path::Path) -> HashMap<String, CorrectionEntry> {
    let user = std::fs::read_to_string(user_path).ok();
    hexdesk_catalogue::merge_corrections(BUNDLED_CORRECTIONS, user.as_deref())
}

pub struct AppState {
    pub db_path: PathBuf,
    /// Where the catalogue snapshot is stored between runs.
    pub catalogue_path: PathBuf,
    pub quantities_cache_path: PathBuf,
    pub inventory_state_cache_path: PathBuf,
    pub settings: Arc<hexdesk_persist::Settings>,
    pub conn: Mutex<rusqlite::Connection>,
    /// The current catalogue and the player rules' view of it, built from
    /// the same snapshot. Read them with [`AppState::catalogue`] and
    /// [`AppState::player_catalogue`]; replace both with
    /// [`AppState::publish_catalogue`].
    pub catalogue_snapshot: RwLock<CatalogueSnapshot>,
    /// The warframe.market item list by game item. Read it with
    /// [`AppState::market`].
    pub market_index: RwLock<Arc<MarketIndex>>,
    /// Last-known quantities from memory scans. Shared with monitor thread.
    pub current_quantities: Arc<Mutex<HashMap<String, i64>>>,
    /// Stable unique items (weapons/warframes) seen in 2+ consecutive scans.
    /// Exposed so get_current_quantities can return them for overlay ownership checks.
    pub unique_quantities: Arc<Mutex<HashMap<String, i64>>>,
    /// Mod/arcane inventory: unique_name → {total, by_rank}. Shared with monitor thread.
    /// API data is merged in when available; falls back to scanner-only totals.
    pub current_mods: Arc<Mutex<HashMap<String, hexdesk_blob::ModCount>>>,
    /// Last-known crafting jobs from memory scans. Shared with monitor thread.
    pub current_crafting: Arc<Mutex<Vec<CraftingJob>>>,
    pub monitor_active: Arc<AtomicBool>,
    /// The warframe.market client: session, rate limiters, and the slug → price
    /// cache all live behind this one seam, shared (Arc) with the prefetch thread.
    pub wfm: Arc<Wfm>,
    /// Slugs waiting for a price fetch (normal priority). Drained by the WFM queue thread.
    pub wfm_price_queue: Arc<Mutex<std::collections::VecDeque<String>>>,
    /// High-priority slugs (popup / on-demand). Drained before wfm_price_queue.
    pub wfm_priority_queue: Arc<Mutex<std::collections::VecDeque<String>>>,
    /// Set to true once the WFM queue drain thread has been started.
    pub wfm_queue_started: Arc<AtomicBool>,
    /// Path to the persisted top-WFM-items cache (survives restarts).
    pub wfm_top_cache_path: PathBuf,
    /// IDs of riven auctions created via HexDesk — persisted so hidden auctions survive restarts.
    pub auction_ids: Mutex<Vec<String>>,
    pub auction_ids_path: PathBuf,
    /// Local image cache directory — craftable item images downloaded here on first run.
    pub img_cache_dir: PathBuf,
    /// Port of the local HTTP image server (set in setup hook, 0 until started).
    pub img_server_port: Mutex<u16>,
    /// Local Warframe account name extracted from EE.log "Logged in NAME".
    /// Used to filter the player's own name from OCR captures and to display in the UI.
    pub local_player_name: Arc<Mutex<Option<String>>>,
    /// Last successfully locked relic reward payload { items, positions }.
    /// Written when the OCR loop emits relic-rewards; cleared on dismiss or when read.
    /// Overlay.tsx pulls this on mount so it never misses rewards that arrived before
    /// its relic-rewards listener was registered.
    pub pending_relic_rewards: Mutex<Option<serde_json::Value>>,
    /// Every market price by slug, live and bulk. Shared with the price
    /// queue thread.
    pub prices: Arc<Mutex<hexdesk_market::PriceStore>>,
    /// Where `prices` is kept between runs.
    pub prices_path: PathBuf,
    /// Raw worldstate + Steam news from the last upstream fetch, with the time it
    /// was taken. Every window polls worldstate on its own timer, so without this
    /// two open windows mean two fetch pairs a minute against DE and Steam.
    /// Only the network payload is cached — parsing still runs per call, so
    /// activation/expiry filtering stays anchored to the current time. Held
    /// behind `Arc` so serving a hit shares the ~1MB tree instead of cloning it.
    pub worldstate_cache: Mutex<Option<WorldstateCache>>,
    /// Merged bundled + user corrections: path → entry.
    /// Bundled file is embedded at compile time; user file from data dir overrides on a per-path basis.
    pub corrections: HashMap<String, CorrectionEntry>,
    /// Set by `poke_scan` to look for the game process at once instead of
    /// waiting for the next look (`src/backend/src/game_watch.rs`).
    pub force_pid_check: Arc<AtomicBool>,
    /// Whether the game runs, kept by `src/backend/src/game_watch.rs`.
    pub game_running: Arc<AtomicBool>,
    /// When false, the Relic Pick Overlay is suppressed even when EE.log triggers it.
    pub relic_pick_overlay_enabled: Arc<AtomicBool>,
    /// When false, the reward cards are not read on the fissure reward screen.
    pub relic_reward_overlay_enabled: Arc<AtomicBool>,
    /// Manual mode: only the overlay key opens an overlay; EE.log lines
    /// still close one.
    pub overlay_manual: Arc<AtomicBool>,
    /// When false, the riven check does not run on a riven screen.
    pub riven_overlay_enabled: Arc<AtomicBool>,
    /// When false, all automatically-triggered overlays are suppressed.
    pub overlays_enabled: Arc<AtomicBool>,
}

/// A published catalogue with the player rules' view of it, so the view is
/// built once per snapshot and never mixes two of them.
pub struct CatalogueSnapshot {
    catalogue: Arc<Catalogue>,
    player: Arc<hexdesk_player::Catalogue>,
}

impl CatalogueSnapshot {
    pub fn new(catalogue: Arc<Catalogue>) -> CatalogueSnapshot {
        let player = Arc::new(crate::player::catalogue_of(&catalogue));
        CatalogueSnapshot { catalogue, player }
    }
}

impl AppState {
    /// The current catalogue snapshot. Every part of it comes from the same
    /// build, and it stays whole while the caller holds it, whatever is
    /// published meanwhile.
    pub fn catalogue(&self) -> Arc<Catalogue> {
        Arc::clone(
            &self
                .catalogue_snapshot
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .catalogue,
        )
    }

    /// The player rules' view of the current catalogue snapshot.
    pub fn player_catalogue(&self) -> Arc<hexdesk_player::Catalogue> {
        Arc::clone(
            &self
                .catalogue_snapshot
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .player,
        )
    }

    /// The current market index.
    pub fn market(&self) -> Arc<MarketIndex> {
        Arc::clone(&self.market_index.read().unwrap_or_else(|e| e.into_inner()))
    }

    /// Replaces the market index at once.
    pub fn publish_market(&self, index: Arc<MarketIndex>) {
        *self.market_index.write().unwrap_or_else(|e| e.into_inner()) = index;
    }

    /// Replaces the catalogue snapshot at once.
    pub fn publish_catalogue(&self, catalogue: Arc<Catalogue>) {
        let snapshot = CatalogueSnapshot::new(catalogue);
        *self
            .catalogue_snapshot
            .write()
            .unwrap_or_else(|e| e.into_inner()) = snapshot;
    }
}
