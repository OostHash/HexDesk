use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

pub(crate) use hexdesk_catalogue::rules::fix_category;
use hexdesk_catalogue::rules::prime_set_prefix;
pub(crate) use hexdesk_catalogue::CatalogItem;
use hexdesk_catalogue::{Catalogue, CorrectionEntry, FetchResult};
use hexdesk_model::ItemId;
use tauri::{Emitter, Manager, State};
use tracing::{info, warn};

use crate::app_state::AppState;
use crate::events;
use crate::inventory_state::{persist_inventory_state_cache, CachedItem};
use crate::wfcd::RecipeComponent;
use crate::{cache, wfcd};

use crate::monitor::CraftingJob;

fn get_all_items_inner(state: &AppState) -> Vec<CatalogItem> {
    let catalogue = state.catalogue();
    let owned_paths: Vec<String> = state
        .current_quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .keys()
        .cloned()
        .collect();
    let mut list = catalogue.list.clone();
    let owned = hexdesk_catalogue::owned_blueprints(&list, &owned_paths);
    list.extend(owned);
    list
}

#[tauri::command]
pub(crate) fn get_all_items(state: State<AppState>) -> Vec<CatalogItem> {
    get_all_items_inner(&state)
}

/// Return catalog items for the given unique-name paths plus all set-sibling items
/// (every item whose name shares the same "X Prime" prefix).  Used by the relic
/// overlay so it never needs the full 19 000-item catalog at startup.
#[tauri::command]
pub(crate) fn get_items_by_paths(paths: Vec<String>, state: State<AppState>) -> Vec<CatalogItem> {
    let all = get_all_items_inner(&state);

    let requested: std::collections::HashSet<ItemId> =
        paths.iter().map(|p| ItemId::from_path(p)).collect();

    // Collect the prime-set prefixes of the directly-matched items (e.g. "Lex Prime").
    let prefixes: Vec<String> = all
        .iter()
        .filter(|i| requested.contains(&ItemId::from_path(&i.unique_name)))
        .filter_map(|i| prime_set_prefix(&i.name))
        .collect();

    // Keep an item if it was requested directly OR its name shares a set prefix.
    all.into_iter()
        .filter(|i| {
            if requested.contains(&ItemId::from_path(&i.unique_name)) {
                return true;
            }
            let iname = i.name.to_lowercase();
            prefixes
                .iter()
                .any(|p| iname.starts_with(&p.to_lowercase()))
        })
        .collect()
}

#[tauri::command]
pub(crate) fn get_current_quantities(state: State<AppState>) -> HashMap<String, i64> {
    let mut q = state
        .current_quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let uq = state
        .unique_quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    for (name, &qty) in uq.iter() {
        q.entry(name.clone()).or_insert(qty);
    }
    let mods = state.current_mods.lock().unwrap_or_else(|e| e.into_inner());
    for (path, mc) in mods.iter() {
        q.entry(path.clone()).or_insert(mc.total);
    }
    q
}

#[tauri::command]
pub(crate) fn get_player_name(state: State<AppState>) -> Option<String> {
    state
        .local_player_name
        .lock()
        .ok()
        .and_then(|name| name.clone())
}

#[tauri::command]
pub(crate) fn get_current_crafting(state: State<AppState>) -> Vec<CraftingJob> {
    state
        .current_crafting
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[tauri::command]
pub(crate) fn get_item_list_status(state: State<AppState>) -> serde_json::Value {
    let catalogue = state.catalogue();
    // Sample a few recipe keys for diagnostics
    let sample: Vec<&String> = catalogue.recipes.keys().take(3).collect();
    serde_json::json!({
        "count": catalogue.items.len(),
        "recipe_count": catalogue.recipes.len(),
        "recipe_sample": sample,
    })
}

/// Whether `catalogue` lacks what a build always has: more than the fallback
/// items, recipes and relic rewards.
fn is_incomplete(catalogue: &Catalogue) -> bool {
    catalogue.items.len() <= 15
        || catalogue.recipes.is_empty()
        || catalogue.relic_rewards.is_empty()
}

#[tauri::command]
pub(crate) async fn fetch_item_list(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    force: Option<bool>,
) -> Result<usize, String> {
    // An ETag can outlive a deleted or invalid local catalogue. In that state a
    // conditional request returns Not Modified and leaves the fallback active
    // until the user manually forces a refresh.
    let force = force.unwrap_or(false) || is_incomplete(&state.catalogue());
    let fetched = tauri::async_runtime::spawn_blocking(move || wfcd::fetch_items(None, force))
        .await
        .map_err(|e| e.to_string())?;
    report_status(&state, &fetched);
    let (result, details) = match fetched? {
        cache::Fetched::New(built, _) => built,
        cache::Fetched::NotModified => return Ok(state.catalogue().items.len()),
    };

    let count = apply_catalogue(&state, result, details);
    let _ = app.emit(events::CATALOGUE_UPDATED, count);
    Ok(count)
}

/// Records how a catalogue refresh went, for the source status the UI shows.
fn report_status<T>(state: &AppState, fetched: &Result<cache::Fetched<T>, String>) {
    let stored_at = || {
        let modified = std::fs::metadata(&state.catalogue_path)
            .ok()?
            .modified()
            .ok()?;
        Some(
            modified
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs(),
        )
    };
    let (source, last_updated, warning) = match fetched {
        Ok(cache::Fetched::New(..)) => (cache::Source::Refreshed, Some(cache::now_unix()), None),
        Ok(cache::Fetched::NotModified) => (cache::Source::Fresh, Some(cache::now_unix()), None),
        Err(e) if is_incomplete(&state.catalogue()) => (
            cache::Source::Fallback,
            None,
            Some(format!(
                "catalogue: nothing stored and the refresh failed: {e}"
            )),
        ),
        Err(e) => (
            cache::Source::Stale,
            stored_at(),
            Some(format!(
                "catalogue: showing the stored copy, the refresh failed: {e}"
            )),
        ),
    };
    cache::set_status(
        "catalogue",
        cache::CacheStatus {
            source,
            last_updated,
            warning,
        },
    );
}

/// Stores and publishes a new build as one snapshot. Dispositions, wiki
/// reward names and syndicate offerings that came back empty keep their
/// previous values: those sources are optional and an outage should not
/// erase what the last build had.
fn apply_catalogue(
    state: &AppState,
    mut result: FetchResult,
    details: hexdesk_items::Index,
) -> usize {
    let previous = state.catalogue();
    if result.weapon_dispositions.is_empty() {
        result.weapon_dispositions = previous.weapon_dispositions.clone();
    }
    if result.wiki_reward_names.is_empty() {
        result.wiki_reward_names = previous.wiki_reward_names.clone();
    }
    if result.syndicate_catalog.is_empty() {
        result.syndicate_catalog = previous.syndicate_catalog.clone();
    }
    let catalogue = Catalogue::from_parts(result, details, state.corrections.clone());
    let count = catalogue.items.len();

    store_catalogue(&state.catalogue_path, &catalogue);
    store_level_caps(&state.inventory_state_cache_path, &catalogue);
    state.publish_catalogue(Arc::new(catalogue));
    count
}

/// Write mod_max_rank and the level cap into inventory_state_cache.json for
/// every mod and levelable item, so they are known at startup before the
/// catalogue is loaded.
fn store_level_caps(path: &std::path::PathBuf, catalogue: &Catalogue) {
    let _ = persist_inventory_state_cache(path, |inv| {
        for item in catalogue.items.iter().filter(|i| {
            i.fusion_limit.is_some() || i.max_level_cap.is_some() || {
                let cat = fix_category(
                    &i.name,
                    &i.item_type,
                    &i.product_category,
                    &i.category,
                    &i.unique_name,
                );
                matches!(
                    cat.as_str(),
                    "Warframes"
                        | "Primary"
                        | "Secondary"
                        | "Melee"
                        | "Companions"
                        | "Archwing"
                        | "Operator Weapons"
                )
            }
        }) {
            let entry = inv
                .items
                .entry(item.unique_name.clone())
                .or_insert_with(|| CachedItem {
                    unique_name: item.unique_name.clone(),
                    ..Default::default()
                });
            if entry.name.is_empty() {
                entry.name = item.name.clone();
            }
            if item.fusion_limit.is_some() {
                entry.mod_max_rank = item.fusion_limit;
            }
            // Effective level cap: use WFCD's explicit value when present (e.g. 40 for
            // Necramechs/Paracesis), otherwise fall back to the standard rank-30 cap for
            // all levelable categories. Non-levelable items get no entry.
            let effective_cap = item.max_level_cap.or_else(|| {
                let cat = fix_category(
                    &item.name,
                    &item.item_type,
                    &item.product_category,
                    &item.category,
                    &item.unique_name,
                );
                match cat.as_str() {
                    "Warframes" | "Primary" | "Secondary" | "Melee" | "Companions" | "Archwing"
                    | "Operator Weapons" => Some(30),
                    _ => None,
                }
            });
            if effective_cap.is_some() {
                entry.max_level_cap = effective_cap;
            }
        }
    });
}

// ─── Foundry / Recipes ────────────────────────────────────────────────────────

/// See [`hexdesk_catalogue::weapon_list`].
#[tauri::command]
pub(crate) fn get_weapon_catalog(state: State<AppState>) -> Vec<CatalogItem> {
    state.catalogue().weapons()
}

/// See [`hexdesk_catalogue::craftable_list`].
#[tauri::command]
pub(crate) fn get_craftable_items(state: State<AppState>) -> Vec<CatalogItem> {
    state.catalogue().craftable()
}

#[tauri::command]
pub(crate) fn get_recipes_bulk(
    state: State<AppState>,
    unique_names: Vec<String>,
) -> HashMap<String, Vec<RecipeComponent>> {
    let catalogue = state.catalogue();
    unique_names
        .into_iter()
        .map(|name| {
            let r = catalogue.recipes.get(&name).cloned().unwrap_or_default();
            (name, r)
        })
        .collect()
}

/// Every prime item with its relic parts. See [`hexdesk_catalogue::prime_sets`].
#[tauri::command]
pub(crate) fn get_prime_sets(state: State<AppState>) -> Vec<hexdesk_catalogue::PrimeSet> {
    state.catalogue().prime_sets()
}

/// Every relic with its rewards. See [`hexdesk_catalogue::relic_list`].
#[tauri::command]
pub(crate) fn get_relics(state: State<AppState>) -> Vec<hexdesk_catalogue::Relic> {
    state.catalogue().relics()
}

/// Returns the relic drop map: component unique_name → relic unique_names.
#[tauri::command]
pub(crate) fn get_relic_drops(state: State<AppState>) -> HashMap<String, Vec<String>> {
    state.catalogue().relic_drops.clone()
}

/// Bump this whenever a parsing-logic change (not an upstream data change)
/// makes a stored catalogue wrong or incomplete, so upgrading users get a
/// forced one-time rebuild: the normal refresh only rebuilds when an upstream
/// ETag changes, which a local logic fix never triggers.
const CATALOGUE_SCHEMA: u32 = 2;

/// The stored form of a snapshot. The details index is not stored: it is
/// built from the category files the catalogue keeps (see
/// [`wfcd::stored_details`]).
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
            if let Err(e) = hexdesk_persist::atomic_write(path, &bytes) {
                warn!("cannot store the catalogue: {e}");
            }
        }
        Err(e) => warn!("cannot serialize the catalogue: {e}"),
    }
}

/// The snapshot stored by the last build, or the fallback items when there
/// is none or it was stored with another schema. Called once at startup.
pub(crate) fn load_catalogue(
    path: &Path,
    corrections: HashMap<String, CorrectionEntry>,
) -> Catalogue {
    let stored = std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<StoredCatalogue>(&bytes).ok())
        .filter(|s| s.schema == CATALOGUE_SCHEMA);
    match stored {
        Some(stored) => Catalogue::from_parts(stored.result, wfcd::stored_details(), corrections),
        None => {
            info!("no usable stored catalogue; starting from the fallback items");
            let result = FetchResult {
                items: wfcd::fallback_items(),
                recipes: HashMap::new(),
                relic_drops: HashMap::new(),
                relic_rewards: HashMap::new(),
                blueprint_names: HashMap::new(),
                blueprint_results: HashMap::new(),
                wiki_reward_names: Default::default(),
                syndicate_catalog: HashMap::new(),
                weapon_dispositions: HashMap::new(),
            };
            Catalogue::from_parts(result, hexdesk_items::Index::default(), corrections)
        }
    }
}

/// Daily pass for long-running sessions. The launch probe belongs to the
/// frontend (`fetch_item_list` at mount), so `refresh::spawn` holds this task
/// back for one full interval instead of running it at the launch tick.
pub fn refresh_catalogue(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    // A valid ETag is not enough when the stored catalogue is gone: an
    // unchanged answer would leave it empty until the sources change.
    let cache_missing = !state.catalogue_path.exists();
    let fetched = wfcd::fetch_items(None, force || cache_missing);
    report_status(&state, &fetched);
    let (result, details) = match fetched? {
        cache::Fetched::New(built, _) => built,
        cache::Fetched::NotModified => return Ok(()),
    };
    let count = apply_catalogue(&state, result, details);
    info!(items = count, "catalogue refreshed in background");
    let _ = app.emit(events::CATALOGUE_UPDATED, count);
    Ok(())
}

// ── Unmatched paths ───────────────────────────────────────────────────────────

/// How many example paths an unmatched-paths entry lists per reason.
const UNMATCHED_EXAMPLES: usize = 10;

/// Logs which inventory paths the catalogue could not place: no catalogue entry
/// at all, or an entry that falls back to Miscellaneous. Paths are game data,
/// not personal data.
pub(crate) fn log_unmatched_paths(
    blob: &hexdesk_blob::BlobInventory,
    path_to_name: &HashMap<String, String>,
    path_to_category: &HashMap<String, String>,
    ignored_paths: &std::collections::HashSet<String>,
) {
    let mut no_match: Vec<&str> = Vec::new();
    let mut misc: Vec<&str> = Vec::new();
    let paths = blob
        .stackable_items
        .iter()
        .map(|e| e.item_type.as_str())
        .chain(blob.unique_items.iter().map(|e| e.item_type.as_str()))
        .chain(blob.mods.keys().map(|k| k.as_str()));
    for p in paths {
        if p.starts_with("/_currency/") || ignored_paths.contains(p) {
            continue;
        }
        if !path_to_name.contains_key(p) {
            let inferred = fix_category("", "", "", "", p);
            let blueprint = p.contains("/Recipes/") && p.ends_with("Blueprint");
            if (inferred == "Miscellaneous" || inferred == "Excluded") && !blueprint {
                no_match.push(p);
            }
        } else if path_to_category
            .get(p)
            .map_or("Miscellaneous", String::as_str)
            == "Miscellaneous"
        {
            misc.push(p);
        }
    }
    if no_match.is_empty() && misc.is_empty() {
        return;
    }
    no_match.sort_unstable();
    no_match.dedup();
    misc.sort_unstable();
    misc.dedup();
    let examples = |list: &[&str]| {
        list.iter()
            .take(UNMATCHED_EXAMPLES)
            .copied()
            .collect::<Vec<_>>()
            .join(",")
    };
    hexdesk_diag::debug!(
        catalogue,
        no_catalogue_entry = no_match.len(),
        misc_fallback = misc.len(),
        no_catalogue_entry_examples = %examples(&no_match),
        misc_fallback_examples = %examples(&misc),
        "Inventory items the catalogue could not place"
    );
}

#[cfg(test)]
mod unmatched_paths_tests {
    use super::log_unmatched_paths;
    use hexdesk_blob::{BlobInventory, BlobStackableEntry};
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;
    use tracing_subscriber::layer::SubscriberExt;

    fn item(path: &str) -> BlobStackableEntry {
        BlobStackableEntry {
            item_type: path.to_string(),
            item_count: 1,
            sockets: None,
        }
    }

    fn logged(f: impl FnOnce()) -> Vec<hexdesk_diag::Entry> {
        let collector = Arc::new(hexdesk_diag::Collector::new(hexdesk_diag::Config::default()));
        let subscriber =
            tracing_subscriber::registry().with(hexdesk_diag::DiagLayer::new(collector.clone()));
        tracing::subscriber::with_default(subscriber, f);
        collector.recent(10)
    }

    #[test]
    fn paths_the_catalogue_cannot_place_are_logged_with_examples() {
        let blob = BlobInventory {
            stackable_items: vec![
                item("/Lotus/Types/Items/MiscItems/Known"),
                item("/Lotus/Types/Items/MiscItems/InMisc"),
                item("/Lotus/Types/Unheard/Thing"),
                item("/_currency/Credits"),
            ],
            ..Default::default()
        };
        let names: HashMap<String, String> = [
            ("/Lotus/Types/Items/MiscItems/Known", "Known"),
            ("/Lotus/Types/Items/MiscItems/InMisc", "In Misc"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let categories: HashMap<String, String> = [
            ("/Lotus/Types/Items/MiscItems/Known", "Resources"),
            ("/Lotus/Types/Items/MiscItems/InMisc", "Miscellaneous"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();

        let entries = logged(|| log_unmatched_paths(&blob, &names, &categories, &HashSet::new()));
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.source, "catalogue");
        let field = |k: &str| {
            e.fields
                .iter()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(field("no_catalogue_entry"), Some("1"));
        assert_eq!(field("misc_fallback"), Some("1"));
        assert_eq!(
            field("no_catalogue_entry_examples"),
            Some("/Lotus/Types/Unheard/Thing")
        );
        assert_eq!(
            field("misc_fallback_examples"),
            Some("/Lotus/Types/Items/MiscItems/InMisc")
        );
    }

    #[test]
    fn nothing_is_logged_when_everything_is_placed() {
        let blob = BlobInventory {
            stackable_items: vec![item("/_currency/Credits")],
            ..Default::default()
        };
        let entries = logged(|| {
            log_unmatched_paths(&blob, &HashMap::new(), &HashMap::new(), &HashSet::new())
        });
        assert!(entries.is_empty());
    }
}

#[cfg(test)]
mod store_tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("hexdesk-{name}-{}.json", std::process::id()))
    }

    #[test]
    fn a_stored_catalogue_loads_whole_after_a_restart() {
        let mut result = load_catalogue(Path::new("no stored catalogue"), HashMap::new()).stored();
        result.recipes.insert("/Lotus/Built".into(), Vec::new());
        result.wiki_reward_names.insert("forma blueprint".into());
        let catalogue =
            Catalogue::from_parts(result, hexdesk_items::Index::default(), HashMap::new());
        let path = temp_path("catalogue-roundtrip");
        store_catalogue(&path, &catalogue);

        let loaded = load_catalogue(&path, HashMap::new());
        assert_eq!(loaded.items.len(), catalogue.items.len());
        assert!(loaded.recipes.contains_key("/Lotus/Built"));
        assert!(loaded.wiki_reward_names.contains("forma blueprint"));
        let _ = std::fs::remove_file(path);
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
