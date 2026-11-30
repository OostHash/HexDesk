use std::collections::HashMap;
use std::path::PathBuf;

pub(crate) use hexdesk_catalogue::rules::fix_category;
use hexdesk_catalogue::rules::{patch_item_category, patch_item_name, prime_set_prefix};
pub(crate) use hexdesk_catalogue::CatalogItem;
use hexdesk_model::ItemId;
use tauri::{Emitter, Manager, State};
use tracing::info;

use crate::app_state::AppState;
use crate::events;
use crate::inventory_state::{persist_inventory_state_cache, CachedItem};
use crate::wfcd::{RecipeComponent, WfcdItem};
use crate::{cache, wfcd};

use crate::monitor::CraftingJob;

use hexdesk_catalogue::rules::dedup_known_aliases;
pub(crate) use hexdesk_catalogue::rules::patch_items;

fn get_all_items_inner(state: &AppState) -> Vec<CatalogItem> {
    // Clone data and release locks immediately: building the list takes a
    // while, and holding the locks blocks the monitor thread and other commands.
    let items: Vec<wfcd::WfcdItem> = state
        .wfcd_items
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let bp_names: HashMap<String, (String, Option<u32>)> = state
        .blueprint_to_result
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let owned_paths: Vec<String> = state
        .current_quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .keys()
        .cloned()
        .collect();
    let mut list = hexdesk_catalogue::build_list(&items, &bp_names, &state.corrections);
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
    let items = state.wfcd_items.lock().unwrap_or_else(|e| e.into_inner());
    let recipes = state.recipes.lock().unwrap_or_else(|e| e.into_inner());
    // Sample a few recipe keys for diagnostics
    let sample: Vec<&String> = recipes.keys().take(3).collect();
    serde_json::json!({
        "count": items.len(),
        "recipe_count": recipes.len(),
        "recipe_sample": sample,
    })
}

#[tauri::command]
pub(crate) async fn fetch_item_list(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    force: Option<bool>,
) -> Result<usize, String> {
    // An ETag can outlive a deleted or invalid local catalogue. In that state a
    // conditional request returns Not Modified and leaves the 15-item fallback
    // active until the user manually forces a refresh.
    let has_fallback_only = state.wfcd_items.lock().map_err(|e| e.to_string())?.len() <= 15;
    let has_no_recipes = state.recipes.lock().map_err(|e| e.to_string())?.is_empty();
    let has_no_relic_rewards = state
        .relic_rewards
        .lock()
        .map_err(|e| e.to_string())?
        .is_empty();
    let force =
        force.unwrap_or(false) || has_fallback_only || has_no_recipes || has_no_relic_rewards;
    let fetched = tauri::async_runtime::spawn_blocking(move || wfcd::fetch_items(None, force))
        .await
        .map_err(|e| e.to_string())??;
    let result = match fetched {
        cache::Fetched::New(result, _) => result,
        cache::Fetched::NotModified => {
            return Ok(state.wfcd_items.lock().map_err(|e| e.to_string())?.len());
        }
    };

    let count = apply_catalogue(&state, result)?;
    let _ = app.emit(events::CATALOGUE_UPDATED, count);
    Ok(count)
}

fn apply_catalogue(state: &AppState, result: wfcd::FetchResult) -> Result<usize, String> {
    let count = result.items.len();
    crate::item_details::invalidate();

    // Persist items cache
    if let Ok(json) = serde_json::to_string(
        &result
            .items
            .iter()
            .map(|i| {
                serde_json::json!({
                    "unique_name": i.unique_name, "name": i.name, "category": i.category,
                    "item_type": i.item_type, "product_category": i.product_category,
                    "image_name": i.image_name, "vaulted": i.vaulted, "ducats": i.ducats,
                    "mastery_req": i.mastery_req, "omega_attenuation": i.omega_attenuation,
                    "fusion_limit": i.fusion_limit, "max_level_cap": i.max_level_cap,
                    "masterable": i.masterable, "ducat_schema": DUCAT_SCHEMA_VERSION
                })
            })
            .collect::<Vec<_>>(),
    ) {
        let _ = hexdesk_persist::atomic_write(&state.items_cache_path, json.as_bytes());
    }

    // Persist recipes cache
    if let Ok(json) = serde_json::to_string(&result.recipes) {
        let _ = hexdesk_persist::atomic_write(&state.recipes_cache_path, json.as_bytes());
    }

    if let Ok(json) = serde_json::to_string(&result.relic_drops) {
        let _ = hexdesk_persist::atomic_write(&state.relic_drops_cache_path, json.as_bytes());
    }
    if let Ok(json) = serde_json::to_string(&result.relic_rewards) {
        let _ = hexdesk_persist::atomic_write(&state.relic_rewards_cache_path, json.as_bytes());
    }
    let deduped = patch_items(result.items);

    // Write mod_max_rank into inventory_state_cache.json for every mod/arcane so it is
    // available at startup without requiring wfcd_items to be loaded first.
    let _ = persist_inventory_state_cache(&state.inventory_state_cache_path, |inv| {
        for item in deduped.iter().filter(|i| {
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

    *state.wfcd_items.lock().map_err(|e| e.to_string())? = deduped;
    *state.recipes.lock().map_err(|e| e.to_string())? = result.recipes;
    *state.relic_drops.lock().map_err(|e| e.to_string())? = result.relic_drops;
    *state.relic_rewards.lock().map_err(|e| e.to_string())? = result.relic_rewards;
    *state
        .blueprint_to_result
        .lock()
        .map_err(|e| e.to_string())? = result.blueprint_names;
    if !result.weapon_dispositions.is_empty() {
        *state
            .weapon_dispositions
            .lock()
            .map_err(|e| e.to_string())? = result.weapon_dispositions;
    }
    if !result.wiki_reward_names.is_empty() {
        *state.wiki_reward_names.lock().map_err(|e| e.to_string())? = result.wiki_reward_names;
    }
    if !result.syndicate_catalog.is_empty() {
        if let Ok(json) = serde_json::to_string(&result.syndicate_catalog) {
            let _ = hexdesk_persist::atomic_write(&state.syndicate_catalog_path, json.as_bytes());
        }
        *state.syndicate_catalog.lock().map_err(|e| e.to_string())? = result.syndicate_catalog;
    }
    Ok(count)
}

// ─── Foundry / Recipes ────────────────────────────────────────────────────────

/// See [`hexdesk_catalogue::weapon_list`].
#[tauri::command]
pub(crate) fn get_weapon_catalog(state: State<AppState>) -> Vec<CatalogItem> {
    let items = state.wfcd_items.lock().unwrap_or_else(|e| e.into_inner());
    hexdesk_catalogue::weapon_list(&items, &state.corrections)
}

/// See [`hexdesk_catalogue::craftable_list`].
#[tauri::command]
pub(crate) fn get_craftable_items(state: State<AppState>) -> Vec<CatalogItem> {
    // Collect recipe keys first, drop the lock, then lock items separately
    // to avoid holding two locks simultaneously (prevents potential deadlock
    // with fetch_item_list which locks in the opposite order).
    let recipe_keys: std::collections::HashSet<String> = {
        let recipes = state.recipes.lock().unwrap_or_else(|e| e.into_inner());
        recipes.keys().cloned().collect()
    };
    let items = state.wfcd_items.lock().unwrap_or_else(|e| e.into_inner());
    hexdesk_catalogue::craftable_list(&items, &recipe_keys, &state.corrections)
}

#[tauri::command]
pub(crate) fn get_recipes_bulk(
    state: State<AppState>,
    unique_names: Vec<String>,
) -> HashMap<String, Vec<RecipeComponent>> {
    let recipes = state.recipes.lock().unwrap_or_else(|e| e.into_inner());
    unique_names
        .into_iter()
        .map(|name| {
            let r = recipes.get(&name).cloned().unwrap_or_default();
            (name, r)
        })
        .collect()
}

/// Returns the relic drop map: component unique_name → relic unique_names.
#[tauri::command]
pub(crate) fn get_relic_drops(state: State<AppState>) -> HashMap<String, Vec<String>> {
    state
        .relic_drops
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Bump this whenever a parsing-logic change (not an upstream data change) makes
/// a cached catalogue wrong or incomplete (its items, their `ducats`, or the
/// relic drops built with them), so upgrading users get a forced one-time
/// rebuild instead of carrying stale data forever (the normal refresh only
/// refetches on an upstream ETag change, which a local logic fix never
/// triggers).
const DUCAT_SCHEMA_VERSION: u32 = 3;

pub(crate) fn load_items_cache(path: &PathBuf) -> Option<Vec<WfcdItem>> {
    let s = std::fs::read_to_string(path).ok()?;
    let arr: Vec<serde_json::Value> = serde_json::from_str(&s).ok()?;
    // If the cache predates the item_type/product_category fields, discard it so
    // a fresh fetch populates the new fields needed by fix_category.
    if arr.first().is_some_and(|v| v.get("item_type").is_none()) {
        let _ = std::fs::remove_file(path);
        return None;
    }
    // If the cache predates masterable persistence, discard it so a fresh
    // fetch populates the flag the Foundry mastery filters depend on.
    if arr.first().is_some_and(|v| v.get("masterable").is_none()) {
        let _ = std::fs::remove_file(path);
        return None;
    }
    // If the cache predates the current ducat-derivation logic, discard it too.
    let cache_ducat_schema = arr
        .first()
        .and_then(|v| v.get("ducat_schema"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    if cache_ducat_schema < DUCAT_SCHEMA_VERSION as u64 {
        let _ = std::fs::remove_file(path);
        return None;
    }
    let items: Vec<WfcdItem> = arr
        .into_iter()
        .filter_map(|v| {
            let unique_name = v["unique_name"].as_str()?.to_string();
            let raw_name = v["name"].as_str()?.to_string();
            let name = patch_item_name(&unique_name, &raw_name);
            let image_name = v["image_name"].as_str().map(|s| s.to_string());
            let vaulted = v["vaulted"].as_bool();
            let ducats = v["ducats"].as_u64().map(|n| n as u32);
            let raw_cat = v["category"].as_str()?.to_string();
            let category = patch_item_category(&name, &raw_cat, &unique_name);
            let item_type = v["item_type"].as_str().unwrap_or("").to_string();
            let product_category = v["product_category"].as_str().unwrap_or("").to_string();
            let mastery_req = v["mastery_req"].as_u64().map(|n| n as u32);
            let omega_attenuation = v["omega_attenuation"].as_f64().map(|n| n as f32);
            let fusion_limit = v["fusion_limit"].as_u64().map(|n| n as u32);
            let max_level_cap = v["max_level_cap"].as_u64().map(|n| n as u32).or_else(|| {
                if unique_name.contains("/EntratiMech/") {
                    Some(40)
                } else {
                    None
                }
            });
            let masterable = v.get("masterable").and_then(|b| b.as_bool());
            Some(WfcdItem {
                unique_name,
                name,
                category,
                item_type,
                product_category,
                image_name,
                vaulted,
                ducats,
                mastery_req,
                omega_attenuation,
                fusion_limit,
                max_level_cap,
                tradable: None,
                masterable,
            })
        })
        .collect();
    if items.is_empty() {
        None
    } else {
        Some(dedup_known_aliases(items))
    }
}

/// Daily pass for long-running sessions. The launch probe belongs to the
/// frontend (`fetch_item_list` at mount), so `refresh::spawn` holds this task
/// back for one full interval instead of running it at the launch tick.
pub fn refresh_catalogue(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    // A valid ETag is not enough when a local cache built from the download is
    // gone: an unchanged answer would leave it empty until the sources change.
    let cache_missing =
        !state.items_cache_path.exists() || !state.relic_rewards_cache_path.exists();
    let fetched = wfcd::fetch_items(None, force || cache_missing)?;
    let result = match fetched {
        cache::Fetched::New(r, _) => r,
        cache::Fetched::NotModified => return Ok(()),
    };
    let count = apply_catalogue(&state, result)?;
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
