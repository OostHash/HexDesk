//! Catalogue source storage and the network adapter for catalogue builds.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use hexdesk_catalogue::sources::BodyStore;
use hexdesk_catalogue::{Catalogue, CorrectionEntry, FetchResult};
use hexdesk_data::Fetched;
use hexdesk_items::Index;
use tauri::{Emitter, Manager};
use tracing::{info, warn};

use crate::app::events;
use crate::app::state::AppState;

/// The stored catalogue snapshot, in the cache directory.
pub(crate) const STORED_FILE: &str = "catalogue.json";

/// Bundled corrections file embedded at compile time. Never absent at runtime.
const BUNDLED_CORRECTIONS: &str = include_str!("../../resources/corrections.json");

/// The current catalogue, shared by every command and worker.
pub(crate) struct Catalogues {
    snapshot: RwLock<Snapshot>,
    /// Where the catalogue snapshot is stored between runs.
    pub path: PathBuf,
    /// Bundled corrections, overridden per path by the user's file.
    pub corrections: HashMap<String, CorrectionEntry>,
}

/// The catalogue and the player rules' view built from it, swapped together
/// so a reader never sees one without the other.
struct Snapshot {
    catalogue: Arc<Catalogue>,
    player: Arc<hexdesk_player::Catalogue>,
}

impl Snapshot {
    fn new(catalogue: Arc<Catalogue>) -> Snapshot {
        let player = Arc::new(player_catalogue(&catalogue));
        Snapshot { catalogue, player }
    }

    fn read(lock: &RwLock<Snapshot>) -> std::sync::RwLockReadGuard<'_, Snapshot> {
        lock.read().unwrap_or_else(|error| error.into_inner())
    }
}

/// The player rules' view of a catalogue snapshot: every item, and the first
/// level of each recipe.
fn player_catalogue(snapshot: &Catalogue) -> hexdesk_player::Catalogue {
    let items = snapshot
        .items
        .iter()
        .map(|i| hexdesk_player::Item {
            path: i.unique_name.clone(),
            name: i.name.clone(),
            category: i.category.clone(),
            vaulted: i.vaulted,
            ducats: i.ducats,
        })
        .collect();
    let recipes = snapshot
        .recipes
        .iter()
        .map(|(built, lines)| {
            let lines = lines
                .iter()
                .map(|l| hexdesk_player::RecipeLine {
                    path: l.unique_name.clone(),
                    name: l.name.clone(),
                    count: l.count,
                })
                .collect();
            (built.clone(), lines)
        })
        .collect();
    hexdesk_player::Catalogue::new(items, recipes)
}

impl Catalogues {
    /// Loads the stored snapshot and the corrections.
    pub(crate) fn load(cache_dir: &Path, config_dir: &Path) -> Catalogues {
        let path = cache_dir.join(STORED_FILE);
        let user = std::fs::read_to_string(config_dir.join("corrections.json")).ok();
        let corrections =
            hexdesk_catalogue::merge_corrections(BUNDLED_CORRECTIONS, user.as_deref());
        let catalogue = load_catalogue(&path, corrections.clone());
        Catalogues {
            snapshot: RwLock::new(Snapshot::new(Arc::new(catalogue))),
            path,
            corrections,
        }
    }

    /// One coherent catalogue snapshot.
    pub(crate) fn current(&self) -> Arc<Catalogue> {
        Arc::clone(&Snapshot::read(&self.snapshot).catalogue)
    }

    /// The player rules' view of the same snapshot.
    pub(crate) fn for_player(&self) -> Arc<hexdesk_player::Catalogue> {
        Arc::clone(&Snapshot::read(&self.snapshot).player)
    }

    pub(crate) fn publish(&self, catalogue: Arc<Catalogue>) {
        let snapshot = Snapshot::new(catalogue);
        *self
            .snapshot
            .write()
            .unwrap_or_else(|error| error.into_inner()) = snapshot;
    }
}

const SOURCE_TIMEOUT: Duration = Duration::from_secs(300);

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

/// The details index of the category files the last build stored. A file
/// not stored yet leaves its items out.
pub(crate) fn stored_details() -> Index {
    let files: Vec<(&str, serde_json::Value)> = hexdesk_catalogue::DETAIL_CATEGORIES
        .iter()
        .filter_map(|category| {
            Some((
                *category,
                serde_json::from_str(&cached_body(category)?).ok()?,
            ))
        })
        .collect();
    let refs: Vec<(&str, &serde_json::Value)> = files
        .iter()
        .map(|(category, value)| (*category, value))
        .collect();
    hexdesk_catalogue::details_index(&refs)
}

/// Where the raw upstream bodies live between builds.
///
/// Keeping them means an upstream commit to one file re-downloads that file
/// rather than all twenty-three.
struct DiskStore;

impl DiskStore {
    fn dir() -> std::path::PathBuf {
        let dir = crate::app::paths::cache_dir().join("catalogue");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn etags_path() -> std::path::PathBuf {
        Self::dir().join("etags.json")
    }

    fn read_etags() -> Option<String> {
        std::fs::read_to_string(Self::etags_path()).ok()
    }

    fn write_etags(etags: &str) {
        if let Err(error) = hexdesk_persist::atomic_write(&Self::etags_path(), etags.as_bytes()) {
            warn!("cannot store catalogue ETags: {error}");
        }
    }
}

fn cached_body(name: &str) -> Option<String> {
    DiskStore.read(name)
}

pub(crate) fn clear_cached_etags() {
    let _ = std::fs::remove_file(DiskStore::etags_path());
}

impl BodyStore for DiskStore {
    fn read(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(Self::dir().join(format!("{name}.json"))).ok()
    }

    fn write(&self, name: &str, body: &str, etag: Option<&str>) {
        let path = Self::dir().join(format!("{name}.json"));
        match hexdesk_persist::atomic_write(&path, body.as_bytes()) {
            Ok(()) => super::provenance::record_stored(&format!("catalogue/{name}"), body, etag),
            Err(error) => warn!("cannot store {name}: {error}"),
        }
    }
}

/// Rebuild the catalogue unless every source says nothing has moved.
///
/// `prev_etags` is what the last successful build stored; `force` asks for the
/// bodies regardless of it, and still uses it to tell an outage apart from a
/// source that was never there. A new build comes with the details index of the
/// same category files.
pub(crate) fn fetch_items(
    prev_etags: Option<&str>,
    force: bool,
) -> Result<Fetched<(FetchResult, Index)>, String> {
    // Keep ETag reads and writes inside the lock so a queued non-forced caller
    // conditionally validates the catalogue produced by the preceding caller.
    static FETCH_LOCK: Mutex<()> = Mutex::new(());
    let _guard = FETCH_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let persisted_etags = DiskStore::read_etags();
    let etags = prev_etags.or(persisted_etags.as_deref());
    let fetched =
        hexdesk_catalogue::sources::fetch_sources(etags, force, &get_conditional, &DiskStore)?;
    if let Fetched::New(_, Some(etags)) = &fetched {
        DiskStore::write_etags(etags);
    }
    Ok(fetched)
}

/// Whether `catalogue` lacks what a build always has: more than the fallback
/// items, recipes, relic rewards and the stats of rivens.
fn is_incomplete(catalogue: &Catalogue) -> bool {
    catalogue.items.len() <= 15
        || catalogue.recipes.is_empty()
        || catalogue.relic_rewards.is_empty()
        || catalogue.riven_stats.is_empty()
}

/// Records how a catalogue refresh went, for the source status the UI shows.
fn report_status<T>(state: &AppState, fetched: &Result<Fetched<T>, String>) {
    let (source, warning) = match fetched {
        Ok(Fetched::New(..)) => (hexdesk_data::Source::Refreshed, None),
        Ok(Fetched::NotModified) => (hexdesk_data::Source::Fresh, None),
        Err(error) if is_incomplete(&state.catalogue.current()) => (
            hexdesk_data::Source::Fallback,
            Some(format!(
                "catalogue: nothing stored and the refresh failed: {error}"
            )),
        ),
        Err(error) => (
            hexdesk_data::Source::Stale,
            Some(format!(
                "catalogue: showing the stored copy, the refresh failed: {error}"
            )),
        ),
    };
    state
        .cache
        .report("catalogue", source, warning, crate::app::clock::now_unix());
}

/// Stores and publishes a new build as one snapshot. Optional sources that
/// came back empty keep their previous values.
fn apply_catalogue(
    state: &AppState,
    mut result: FetchResult,
    details: hexdesk_items::Index,
) -> usize {
    let previous = state.catalogue.current();
    if result.riven_stats.is_empty() {
        result.riven_stats = previous.riven_stats.clone();
    }
    if result.weapon_dispositions.is_empty() {
        result.weapon_dispositions = previous.weapon_dispositions.clone();
    }
    if result.nightwave_challenges.is_empty() {
        result.nightwave_challenges = previous.nightwave_challenges.clone();
    }
    // Two sources share each of these maps, so one can be missing while the map
    // is not empty.
    for (table, parts) in &previous.reward_tables {
        result
            .reward_tables
            .entry(table.clone())
            .or_insert_with(|| parts.clone());
    }
    for (path, bundle) in &previous.currency_bundles {
        result
            .currency_bundles
            .entry(path.clone())
            .or_insert_with(|| bundle.clone());
    }
    if result.bounty_challenges.is_empty() {
        result.bounty_challenges = previous.bounty_challenges.clone();
    }
    if result.syndicate_catalog.is_empty() {
        result.syndicate_catalog = previous.syndicate_catalog.clone();
    }
    if result.vendors.is_empty() {
        result.vendors = previous.vendors.clone();
    }
    let catalogue = Catalogue::from_parts(result, details, state.catalogue.corrections.clone());
    let count = catalogue.items.len();

    store_catalogue(&state.catalogue.path, &catalogue);
    state.catalogue.publish(Arc::new(catalogue));
    count
}

const CATALOGUE_SCHEMA: u32 = 2;

/// The stored form of a snapshot. The details index is rebuilt from the stored
/// category files.
#[derive(serde::Serialize, serde::Deserialize)]
struct StoredCatalogue {
    schema: u32,
    result: FetchResult,
}

/// Writes `catalogue` to `path` in one atomic write.
fn store_catalogue(path: &Path, catalogue: &Catalogue) {
    let stored = StoredCatalogue {
        schema: CATALOGUE_SCHEMA,
        result: catalogue.stored(),
    };
    match serde_json::to_vec(&stored) {
        Ok(bytes) => {
            if let Err(error) = hexdesk_persist::atomic_write(path, &bytes) {
                warn!("cannot store the catalogue: {error}");
            }
        }
        Err(error) => warn!("cannot serialize the catalogue: {error}"),
    }
}

/// The snapshot stored by the last build, or the fallback items when there is
/// none or it was stored with another schema. Called once at startup.
fn load_catalogue(path: &Path, corrections: HashMap<String, CorrectionEntry>) -> Catalogue {
    let stored = std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<StoredCatalogue>(&bytes).ok())
        .filter(|stored| stored.schema == CATALOGUE_SCHEMA);
    match stored {
        Some(stored) => Catalogue::from_parts(stored.result, stored_details(), corrections),
        None => {
            info!("no usable stored catalogue; starting from the fallback items");
            fallback_catalogue(corrections)
        }
    }
}

/// The few items HexDesk knows without any download.
fn fallback_catalogue(corrections: HashMap<String, CorrectionEntry>) -> Catalogue {
    let result = FetchResult {
        items: hexdesk_catalogue::fallback_items(),
        recipes: HashMap::new(),
        relic_drops: HashMap::new(),
        relic_rewards: HashMap::new(),
        blueprint_names: HashMap::new(),
        blueprint_results: HashMap::new(),
        syndicate_catalog: HashMap::new(),
        vendors: Vec::new(),
        riven_stats: HashMap::new(),
        weapon_dispositions: HashMap::new(),
        nightwave_challenges: HashMap::new(),
        reward_tables: HashMap::new(),
        currency_bundles: HashMap::new(),
        bounty_challenges: HashMap::new(),
    };
    Catalogue::from_parts(result, hexdesk_items::Index::default(), corrections)
}

struct RefreshOutcome {
    count: usize,
    changed: bool,
}

/// Held while the catalogue is built, so a daily refresh and one the player
/// asked for never write the same files at once.
static BUILDING: Mutex<()> = Mutex::new(());

/// Fetches the sources and publishes a new catalogue when they changed.
fn rebuild(app: &tauri::AppHandle, force: bool) -> Result<RefreshOutcome, String> {
    let _building = BUILDING.lock().unwrap_or_else(|e| e.into_inner());
    build_and_publish(app, force)
}

fn build_and_publish(app: &tauri::AppHandle, force: bool) -> Result<RefreshOutcome, String> {
    let state = app.state::<AppState>();
    let fetched = fetch_items(None, force);
    report_status(&state, &fetched);
    let (result, details) = match fetched? {
        Fetched::New(built, _) => built,
        Fetched::NotModified => {
            return Ok(RefreshOutcome {
                count: state.catalogue.current().items.len(),
                changed: false,
            });
        }
    };
    let count = apply_catalogue(&state, result, details);
    let _ = app.emit(events::CATALOGUE_UPDATED, count);
    Ok(RefreshOutcome {
        count,
        changed: true,
    })
}

/// Rebuilds the catalogue now, for the command. An incomplete catalogue is
/// rebuilt whatever its ETags say. Returns the number of items.
pub(crate) fn refresh_now(app: &tauri::AppHandle, force: bool) -> Result<usize, String> {
    let force = {
        let state = app.state::<AppState>();
        force || is_incomplete(&state.catalogue.current())
    };
    rebuild(app, force).map(|outcome| outcome.count)
}

/// Empties the catalogue and builds it again from nothing but new downloads.
/// Every window shows it empty until the build is done. The inventory is not
/// touched. When the build fails, the catalogue from before is back. Returns
/// the number of items.
pub(crate) fn clear_and_rebuild(app: &tauri::AppHandle) -> Result<usize, String> {
    let _building = BUILDING.lock().unwrap_or_else(|e| e.into_inner());
    let state = app.state::<AppState>();
    let previous = state.catalogue.current();
    let bodies = DiskStore::dir();
    let aside = bodies.with_extension("old");
    set_aside(&bodies, &aside)
        .map_err(|error| format!("The stored catalogue could not be removed: {error}"))?;
    info!(items = previous.items.len(), "catalogue cleared");
    state.catalogue.publish(Arc::new(fallback_catalogue(
        state.catalogue.corrections.clone(),
    )));
    let _ = app.emit(events::CATALOGUE_UPDATED, 0);

    let built = build_and_publish(app, true);
    match &built {
        Ok(_) => {
            let _ = std::fs::remove_dir_all(&aside);
        }
        Err(error) => {
            warn!(%error, "catalogue not rebuilt; the one from before is back");
            if let Err(error) = set_aside(&aside, &bodies) {
                warn!(%error, "the downloads of the catalogue from before are lost");
            }
            let items = previous.items.len();
            state.catalogue.publish(previous);
            let _ = app.emit(events::CATALOGUE_UPDATED, items);
        }
    }
    built.map(|outcome| outcome.count)
}

/// Moves the folder `from` to `to`, in place of what is there.
fn set_aside(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        std::fs::remove_dir_all(to)?;
    }
    std::fs::rename(from, to)
}

/// Daily pass for long-running sessions. The launch probe belongs to the
/// frontend, so the refresh supervisor holds this task back for one interval.
pub(crate) fn refresh(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let force = {
        let state = app.state::<AppState>();
        force || !state.catalogue.path.exists()
    };
    let outcome = rebuild(app, force)?;
    if outcome.changed {
        info!(items = outcome.count, "catalogue refreshed in background");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("hexdesk-{name}-{}.json", std::process::id()))
    }

    #[test]
    fn a_stored_catalogue_loads_whole_after_a_restart() {
        let mut result = load_catalogue(Path::new("no stored catalogue"), HashMap::new()).stored();
        result.recipes.insert("/Lotus/Built".into(), Vec::new());
        let catalogue =
            Catalogue::from_parts(result, hexdesk_items::Index::default(), HashMap::new());
        let path = temp_path("catalogue-roundtrip");
        store_catalogue(&path, &catalogue);

        let loaded = load_catalogue(&path, HashMap::new());
        assert_eq!(loaded.items.len(), catalogue.items.len());
        assert!(loaded.recipes.contains_key("/Lotus/Built"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_stored_catalogue_with_a_field_hexdesk_does_not_know_still_loads() {
        let mut result = load_catalogue(Path::new("no stored catalogue"), HashMap::new()).stored();
        result.recipes.insert("/Lotus/Built".into(), Vec::new());
        let catalogue =
            Catalogue::from_parts(result, hexdesk_items::Index::default(), HashMap::new());
        let path = temp_path("catalogue-unknown-field");
        store_catalogue(&path, &catalogue);
        let mut stored: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        stored["result"]["wiki_reward_names"] = serde_json::json!(["forma blueprint"]);
        std::fs::write(&path, stored.to_string()).unwrap();

        let loaded = load_catalogue(&path, HashMap::new());
        assert!(loaded.recipes.contains_key("/Lotus/Built"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_folder_set_aside_comes_back_in_place_of_a_partial_one() {
        let dir = temp_path("catalogue-aside").with_extension("");
        let (bodies, aside) = (dir.join("catalogue"), dir.join("catalogue.old"));
        std::fs::create_dir_all(&bodies).unwrap();
        std::fs::write(bodies.join("Relics.json"), "before").unwrap();

        set_aside(&bodies, &aside).unwrap();
        assert!(!bodies.exists());

        // A build that failed halfway left a folder of its own.
        std::fs::create_dir_all(&bodies).unwrap();
        std::fs::write(bodies.join("Mods.json"), "partial").unwrap();
        set_aside(&aside, &bodies).unwrap();
        assert_eq!(
            std::fs::read_to_string(bodies.join("Relics.json")).unwrap(),
            "before"
        );
        assert!(!bodies.join("Mods.json").exists());
        assert!(!aside.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_fallback_catalogue_counts_as_incomplete() {
        assert!(is_incomplete(&fallback_catalogue(HashMap::new())));
    }

    #[test]
    fn a_catalogue_stored_with_another_schema_is_not_used() {
        let path = temp_path("catalogue-old-schema");
        std::fs::write(&path, r#"{"schema":0,"result":{}}"#).unwrap();
        let loaded = load_catalogue(&path, HashMap::new());
        assert!(is_incomplete(&loaded), "the fallback asks for a rebuild");
        let _ = std::fs::remove_file(path);
    }
}
