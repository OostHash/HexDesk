//! Builds the application state before Tauri starts: the data folders,
//! the settings, the database and each capability's stored data.

use std::path::Path;
use std::sync::{Arc, Mutex};

use super::paths;
use super::state::{AppState, Images};
use crate::runtime;
use crate::runtime::catalogue::Catalogues;
use crate::runtime::market::Market;
use crate::runtime::scan::Inventory;
use crate::runtime::worldstate::Worldstate;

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

/// The application state for this run, after any pending factory reset and
/// version cleanup.
pub(super) fn state() -> AppState {
    let config_dir = paths::config_dir();
    let data_dir = paths::data_dir();
    let cache_dir = paths::cache_dir();

    hexdesk_capture::set_model_dir(cache_dir.join("ocr_models"));
    runtime::rivens::load_stored(&cache_dir);
    runtime::images::load_stored(&cache_dir);
    runtime::export_names::load_stored(&cache_dir);
    let cache = hexdesk_data::CacheStatuses::new();
    for (source, file) in [
        ("catalogue", runtime::catalogue::STORED_FILE),
        ("market-items", "market_items.json"),
        ("bulk-prices", "prices.json"),
        ("worldstate-names", "worldstate_languages.json"),
        ("riven-db", "riven_db.json"),
        ("image-manifest", "export_manifest.json"),
    ] {
        if let Some(stored_at) = stored_at(&cache_dir.join(file)) {
            cache.mark_cached(source, stored_at);
        }
    }
    let resources = runtime::export_names::item_file(hexdesk_export::ItemTable::Resources);
    if let Some(stored_at) = stored_at(&cache_dir.join(resources)) {
        cache.mark_cached(runtime::export_names::STATUS, stored_at);
    }

    let db_path = data_dir.join("data.db");
    let settings_path = config_dir.join("settings.json");
    let settings = Arc::new(hexdesk_persist::Settings::new(&settings_path));
    let img_cache_dir = cache_dir.join(runtime::images::CACHE_DIR);
    let _ = std::fs::create_dir_all(&img_cache_dir);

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
    hexdesk_capture::set_ocrs_fallback_allowed(settings.snapshot().ocr_models_allowed());

    let database =
        hexdesk_persist::Database::open(&db_path).expect("Failed to initialize database");

    // Version changes invalidate derived data but preserve user-owned state.
    const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
    if settings.snapshot().last_version() != Some(CURRENT_VERSION) {
        let _ = std::fs::remove_file(cache_dir.join(runtime::catalogue::STORED_FILE));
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

    AppState {
        settings,
        database: Mutex::new(database),
        db_path,
        cache,
        catalogue: Catalogues::load(&cache_dir, &config_dir),
        inventory: Inventory::load(&cache_dir),
        market: Market::load(&cache_dir, &data_dir),
        worldstate: Worldstate::load(&cache_dir),
        game: Default::default(),
        overlays: Default::default(),
        images: Images {
            dir: img_cache_dir,
            port: Mutex::new(0),
            version: Default::default(),
        },
    }
}
