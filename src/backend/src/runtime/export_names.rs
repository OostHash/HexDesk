//! The Public Export's English item and node names: their stored copies and
//! the daily refresh that rides on the image manifest's index fetch.
//!
//! The export follows a game update the day it ships, while the catalogue
//! and node sources can take days. These names fill in for items the
//! catalogue does not know and for nodes the worldstate names lack; they
//! never replace a name those sources give.

use std::path::Path;
use std::sync::{Arc, RwLock};

use hexdesk_diag::{info, warn};
use hexdesk_export::{
    parse_blueprint_results, parse_item_names, parse_node_names, BlueprintResults, ContentHash,
    Index, ItemNames, ItemTable, NodeNames, REGIONS,
};

/// The name its status is kept under, which the frontend reads.
pub(crate) const STATUS: &str = "export-names";
/// The stored node name table, as the export served it.
const NODES_FILE: &str = "export_regions_en.json";

/// The stored copy of an item table, as the export served it.
pub(crate) fn item_file(table: ItemTable) -> String {
    format!(
        "export_{}_en.json",
        table.key().trim_start_matches("Export").to_lowercase()
    )
}

struct Published<T> {
    table: Arc<T>,
    hash: ContentHash,
}

/// The published tables. Commands and the worldstate read them outside the
/// app state, like the image manifest.
static ITEM_TABLES: RwLock<Vec<(ItemTable, Published<ItemNames>)>> = RwLock::new(Vec::new());
static RECIPES: RwLock<Option<Published<BlueprintResults>>> = RwLock::new(None);
/// The item tables merged, with blueprints named after what they build;
/// rebuilt whenever one of the tables changes.
static ITEMS: RwLock<Option<Arc<ItemNames>>> = RwLock::new(None);
static NODES: RwLock<Option<Published<NodeNames>>> = RwLock::new(None);

/// The English item names of every published item table.
pub(crate) fn items() -> Option<Arc<ItemNames>> {
    ITEMS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The solar node names, once a table was loaded or fetched.
pub(crate) fn nodes() -> Option<Arc<NodeNames>> {
    NODES
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|published| Arc::clone(&published.table))
}

fn item_hash(table: ItemTable) -> Option<ContentHash> {
    ITEM_TABLES
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(t, _)| *t == table)
        .map(|(_, published)| published.hash)
}

fn publish_items(table: ItemTable, names: ItemNames, hash: ContentHash) {
    {
        let mut tables = ITEM_TABLES.write().unwrap_or_else(|e| e.into_inner());
        tables.retain(|(t, _)| *t != table);
        tables.push((
            table,
            Published {
                table: Arc::new(names),
                hash,
            },
        ));
    }
    rebuild_items();
}

fn publish_recipes(results: BlueprintResults, hash: ContentHash) {
    *RECIPES.write().unwrap_or_else(|e| e.into_inner()) = Some(Published {
        table: Arc::new(results),
        hash,
    });
    rebuild_items();
}

fn recipes_hash() -> Option<ContentHash> {
    RECIPES
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|published| published.hash)
}

/// Merges the published item tables and names the blueprints of the recipe
/// table.
fn rebuild_items() {
    let tables = ITEM_TABLES.read().unwrap_or_else(|e| e.into_inner());
    if tables.is_empty() {
        return;
    }
    // Merged in the order of `ItemTable::ALL`, so an item two tables list
    // always takes the same entry.
    let ordered = ItemTable::ALL
        .iter()
        .filter_map(|t| tables.iter().find(|(p, _)| p == t))
        .map(|(_, published)| published.table.as_ref());
    let mut merged = ItemNames::merged(ordered);
    if let Some(recipes) = RECIPES.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        merged.name_blueprints(&recipes.table);
    }
    *ITEMS.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(merged));
}

fn publish_nodes(names: NodeNames, hash: ContentHash) {
    *NODES.write().unwrap_or_else(|e| e.into_inner()) = Some(Published {
        table: Arc::new(names),
        hash,
    });
}

type Get<'a> = &'a dyn Fn(&hexdesk_net::Request) -> Result<Vec<u8>, String>;

/// Fetches, checks and stores the file the index names as `index_name`
/// when its hash is not `published`. Returns the bytes and their hash, or
/// `None` when the published copy is current.
fn fetch_changed(
    index: &Index,
    index_name: &str,
    published: Option<ContentHash>,
    get: Get<'_>,
) -> Result<Option<(Vec<u8>, ContentHash)>, String> {
    let file = index
        .file(index_name)
        .ok_or_else(|| format!("the export index does not name {index_name}"))?;
    if published == Some(file.hash) {
        return Ok(None);
    }
    let bytes = get(&hexdesk_export::api::file(file))?;
    Ok(Some((bytes, file.hash)))
}

/// Stores an accepted table and records where it came from. A table that
/// cannot be stored is still used for this run.
fn store(cache_dir: &Path, file: &str, index_name: &str, bytes: &[u8], hash: ContentHash) {
    match hexdesk_persist::atomic_write(&cache_dir.join(file), bytes) {
        Ok(()) => super::provenance::record_stored(
            index_name,
            &String::from_utf8_lossy(bytes),
            Some(&hash.to_string()),
        ),
        Err(e) => warn!(catalogue, file, error = %e, "The name table could not be stored"),
    }
}

fn rejected(index_name: &str, reason: &dyn std::fmt::Display, bytes: usize) -> String {
    warn!(catalogue, source = index_name, reason = %reason, bytes, "Source body rejected");
    reason.to_string()
}

/// Brings one item table in line with `index`. On any failure the
/// published table stays.
fn update_items(
    table: ItemTable,
    index: &Index,
    cache_dir: &Path,
    get: Get<'_>,
) -> Result<(), String> {
    let index_name = table.file_name();
    let Some((bytes, hash)) = fetch_changed(index, &index_name, item_hash(table), get)? else {
        return Ok(());
    };
    let (names, skipped) = parse_item_names(table, &bytes, &hash)
        .map_err(|e| rejected(&index_name, &e, bytes.len()))?;
    store(cache_dir, &item_file(table), &index_name, &bytes, hash);
    info!(catalogue, source = %index_name, names = names.len(), skipped, "Name table refreshed");
    publish_items(table, names, hash);
    Ok(())
}

/// Brings the recipe table in line with `index`. On any failure the
/// published table stays.
fn update_recipes(index: &Index, cache_dir: &Path, get: Get<'_>) -> Result<(), String> {
    let table = ItemTable::Recipes;
    let index_name = table.file_name();
    let Some((bytes, hash)) = fetch_changed(index, &index_name, recipes_hash(), get)? else {
        return Ok(());
    };
    let (results, skipped) = parse_blueprint_results(&bytes, &hash)
        .map_err(|e| rejected(&index_name, &e, bytes.len()))?;
    store(cache_dir, &item_file(table), &index_name, &bytes, hash);
    info!(catalogue, source = %index_name, blueprints = results.len(), skipped, "Name table refreshed");
    publish_recipes(results, hash);
    Ok(())
}

/// Brings the node table in line with `index`. Returns whether new node
/// names were published; on any failure the published table stays.
fn update_nodes(index: &Index, cache_dir: &Path, get: Get<'_>) -> Result<bool, String> {
    let published = NODES
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|p| p.hash);
    let Some((bytes, hash)) = fetch_changed(index, REGIONS, published, get)? else {
        return Ok(false);
    };
    let (names, skipped) =
        parse_node_names(&bytes, &hash).map_err(|e| rejected(REGIONS, &e, bytes.len()))?;
    store(cache_dir, NODES_FILE, REGIONS, &bytes, hash);
    info!(
        catalogue,
        source = REGIONS,
        names = names.len(),
        skipped,
        "Name table refreshed"
    );
    publish_nodes(names, hash);
    Ok(true)
}

/// Publishes the tables stored in `cache_dir`, so the names are there before
/// the first refresh and offline. A stored copy that is not a whole table is
/// not used.
pub(crate) fn load_stored(cache_dir: &Path) {
    for table in ItemTable::ALL {
        let file = item_file(table);
        let Ok(bytes) = std::fs::read(cache_dir.join(&file)) else {
            continue;
        };
        let hash = ContentHash::of(&bytes);
        match parse_item_names(table, &bytes, &hash) {
            Ok((names, _)) => publish_items(table, names, hash),
            Err(e) => warn!(catalogue, file, error = %e, "The stored name table is not used"),
        }
    }
    let recipes = item_file(ItemTable::Recipes);
    if let Ok(bytes) = std::fs::read(cache_dir.join(&recipes)) {
        let hash = ContentHash::of(&bytes);
        match parse_blueprint_results(&bytes, &hash) {
            Ok((results, _)) => publish_recipes(results, hash),
            Err(e) => {
                warn!(catalogue, file = recipes, error = %e, "The stored name table is not used")
            }
        }
    }
    if let Ok(bytes) = std::fs::read(cache_dir.join(NODES_FILE)) {
        let hash = ContentHash::of(&bytes);
        match parse_node_names(&bytes, &hash) {
            Ok((names, _)) => publish_nodes(names, hash),
            Err(e) => {
                warn!(catalogue, file = NODES_FILE, error = %e, "The stored name table is not used")
            }
        }
    }
}

/// Brings every table in line with `index`. Each table is fetched on its
/// own, so a failure of one still updates the others. Returns whether new
/// node names were published, and the first error after all were tried.
pub(crate) fn update(index: &Index, cache_dir: &Path, get: Get<'_>) -> (bool, Result<(), String>) {
    let mut first_error = None;
    for table in ItemTable::ALL {
        if let Err(e) = update_items(table, index, cache_dir, get) {
            first_error.get_or_insert(e);
        }
    }
    if let Err(e) = update_recipes(index, cache_dir, get) {
        first_error.get_or_insert(e);
    }
    let nodes_changed = match update_nodes(index, cache_dir, get) {
        Ok(changed) => changed,
        Err(e) => {
            first_error.get_or_insert(e);
            false
        }
    };
    (nodes_changed, first_error.map_or(Ok(()), Err))
}

/// Whether any table is published, so a failed refresh leaves names in use.
pub(crate) fn has_any() -> bool {
    items().is_some() || nodes().is_some()
}
