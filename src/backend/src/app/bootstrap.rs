use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use super::paths;
use super::state::{load_corrections, AppState, CatalogueSnapshot, CorrectionEntry, Published};
use crate::runtime;
use crate::runtime::market::client::Wfm;
use hexdesk_persist::migrate_player_state;

struct InitialState {
    catalogue: hexdesk_catalogue::Catalogue,
    player: hexdesk_player::PlayerState,
    quantities: HashMap<String, i64>,
    unique: HashMap<String, i64>,
    mods: HashMap<String, hexdesk_blob::ModCount>,
    auction_ids: Vec<String>,
    corrections: HashMap<String, CorrectionEntry>,
}

struct InitialCachePaths<'a> {
    catalogue: &'a Path,
    inventory: &'a Path,
    auction_ids: &'a Path,
    corrections: &'a Path,
}

/// The modification time of `path` as Unix seconds, for data stored there.
fn stored_at(path: &Path) -> Option<u64> {
    use std::time::UNIX_EPOCH;
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|elapsed| elapsed.as_secs())
}

fn load_initial_state(paths: InitialCachePaths<'_>) -> InitialState {
    let player = migrate_player_state(paths.inventory);
    let quantities = player.quantities();
    let unique = player.unique();
    let mods = player.mods();
    let auction_ids = std::fs::read_to_string(paths.auction_ids)
        .ok()
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default();
    let corrections = load_corrections(paths.corrections);
    let catalogue = runtime::catalogue::load_catalogue(paths.catalogue, corrections.clone());

    InitialState {
        catalogue,
        player,
        quantities,
        unique,
        mods,
        auction_ids,
        corrections,
    }
}

pub(super) fn state() -> AppState {
    let config_dir = paths::config_dir();
    let data_dir = paths::data_dir();
    let cache_dir = paths::cache_dir();

    hexdesk_capture::set_model_dir(cache_dir.join("ocr_models"));
    runtime::rivens::load_stored(&cache_dir);
    let cache = hexdesk_data::CacheStatuses::new();
    for (source, file) in [
        ("catalogue", "catalogue.json"),
        ("market-items", "market_items.json"),
        ("bulk-prices", "prices.json"),
        ("worldstate-names", "worldstate_languages.json"),
        ("riven-db", "riven_db.json"),
    ] {
        if let Some(stored_at) = stored_at(&cache_dir.join(file)) {
            cache.mark_cached(source, stored_at);
        }
    }

    let db_path = data_dir.join("data.db");
    let catalogue_path = cache_dir.join("catalogue.json");
    let quantities_cache_path = cache_dir.join("quantities_cache.json");
    let inventory_state_cache_path = cache_dir.join("inventory_state_cache.json");
    let settings_path = config_dir.join("settings.json");
    let settings = Arc::new(hexdesk_persist::Settings::new(&settings_path));
    let wfm_top_cache_path = cache_dir.join("wfm_top_cache.json");
    let img_cache_dir = cache_dir.join("img_cache");
    let _ = std::fs::create_dir_all(&img_cache_dir);
    let auction_ids_path = data_dir.join("auction_ids.json");
    let prices_path = cache_dir.join("prices.json");

    let reset_marker = paths::factory_reset_marker();
    if reset_marker.exists() {
        let _ = std::fs::remove_file(&reset_marker);
        for suffix in ["data.db", "data.db-wal", "data.db-shm"] {
            let _ = std::fs::remove_file(data_dir.join(suffix));
        }
    }

    // A reset removes both files. Existing installations have at least one and
    // must not see onboarding again during an upgrade.
    let fresh_install = !settings_path.exists() && !db_path.exists();
    settings
        .initialize_installation(fresh_install)
        .expect("settings directory was just created");
    crate::commands::settings::load_ocr_models_setting(settings.snapshot().map());

    let database =
        hexdesk_persist::Database::open(&db_path).expect("Failed to initialize database");

    // Version changes invalidate derived data but preserve user-owned state.
    const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
    if settings.snapshot().last_version() != Some(CURRENT_VERSION) {
        let _ = std::fs::remove_file(&catalogue_path);
        for name in [
            "items_cache.json",
            "recipes_cache.json",
            "relic_drops_cache.json",
            "relic_rewards_cache.json",
            "syndicate_catalog.json",
            "drop-data-v1.json",
            "relics_run_prices.json",
        ] {
            let _ = std::fs::remove_file(cache_dir.join(name));
        }
        runtime::catalogue::clear_cached_etags();
        let _ = settings.merge(|map| {
            map.insert(
                hexdesk_persist::settings::keys::LAST_VERSION.to_string(),
                serde_json::Value::String(CURRENT_VERSION.to_string()),
            );
        });
    }

    let initial = load_initial_state(InitialCachePaths {
        catalogue: &catalogue_path,
        inventory: &inventory_state_cache_path,
        auction_ids: &auction_ids_path,
        corrections: &config_dir.join("corrections.json"),
    });

    AppState {
        db_path,
        catalogue_path,
        quantities_cache_path,
        inventory_state_cache_path,
        settings,
        cache,
        database: Mutex::new(database),
        catalogue_snapshot: std::sync::RwLock::new(CatalogueSnapshot::new(Arc::new(
            initial.catalogue,
        ))),
        market_index: std::sync::RwLock::new(Arc::new(runtime::market::load_index(&cache_dir))),
        current_quantities: Arc::new(Mutex::new(initial.quantities)),
        unique_quantities: Arc::new(Mutex::new(initial.unique)),
        current_mods: Arc::new(Mutex::new(initial.mods)),
        current_crafting: Arc::new(Mutex::new(vec![])),
        monitor_active: Arc::new(AtomicBool::new(false)),
        wfm: Arc::new(Wfm::new()),
        wfm_price_queue: Arc::new(Mutex::new(std::collections::VecDeque::new())),
        wfm_priority_queue: Arc::new(Mutex::new(std::collections::VecDeque::new())),
        wfm_queue_started: Arc::new(AtomicBool::new(false)),
        wfm_top_cache_path,
        auction_ids: Mutex::new(initial.auction_ids),
        auction_ids_path,
        img_cache_dir,
        img_server_port: Mutex::new(0),
        local_player_name: Arc::new(Mutex::new(None)),
        pending_relic_rewards: Mutex::new(None),
        prices: Arc::new(Mutex::new(runtime::market::load_price_store(&prices_path))),
        prices_path,
        worldstate: Published::new(runtime::worldstate::stored_names(&cache_dir)),
        player: std::sync::RwLock::new(Arc::new(initial.player)),
        corrections: initial.corrections,
        force_pid_check: Arc::new(AtomicBool::new(false)),
        game_running: Arc::new(AtomicBool::new(false)),
        relic_pick_overlay_enabled: Arc::new(AtomicBool::new(false)),
        riven_overlay_enabled: Arc::new(AtomicBool::new(false)),
        overlay_manual: Arc::new(AtomicBool::new(false)),
        relic_reward_overlay_enabled: Arc::new(AtomicBool::new(false)),
        overlays_enabled: Arc::new(AtomicBool::new(false)),
    }
}
