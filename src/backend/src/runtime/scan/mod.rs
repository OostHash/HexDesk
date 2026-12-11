//! The inventory scan: composes the catalogue facts a scan needs and
//! supervises the scan thread that reads the game's memory.

pub(crate) mod memory;
mod scan_state;
mod unmatched;
mod worker;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use hexdesk_model::ItemId;
use hexdesk_persist::{load_player_state, migrate_player_state, QuantityChange};
use hexdesk_player::{is_unique_path, Millis, PlayerState};

use crate::app::state::AppState;
use hexdesk_catalogue::CorrectionEntry;

pub(crate) use scan_state::scan_state_path;

/// What the scans know of the player's inventory, shared by the scan worker,
/// the commands and the overlays.
pub(crate) struct Inventory {
    player: RwLock<Arc<PlayerState>>,
    /// Last-known stackable quantities from memory scans.
    pub quantities: Arc<Mutex<HashMap<String, i64>>>,
    /// Stable unique items seen in consecutive scans.
    pub unique: Arc<Mutex<HashMap<String, i64>>>,
    /// Mod and arcane counts, including copies by rank.
    pub mods: Arc<Mutex<HashMap<String, hexdesk_blob::ModCount>>>,
    /// Last-known crafting jobs from memory scans.
    pub crafting: Arc<Mutex<Vec<hexdesk_player::CraftingJob>>>,
    /// Whether the scan loop runs.
    pub active: Arc<AtomicBool>,
    pub quantities_path: PathBuf,
    /// Where the player state is stored between runs.
    pub state_path: PathBuf,
    /// Account name observed in EE.log.
    pub account_name: Arc<Mutex<Option<String>>>,
    /// When the last inventory scan was applied; None while the counts come
    /// from the saved scan.
    scan_at: Mutex<Option<Millis>>,
    /// Rewards EE.log reported since the last scan: when, which item, how many.
    rewards: Mutex<Vec<(Millis, String, i64)>>,
}

impl Inventory {
    /// Loads the stored player state, migrating an older format.
    pub(crate) fn load(cache_dir: &Path) -> Inventory {
        let state_path = cache_dir.join("inventory_state_cache.json");
        let player = migrate_player_state(&state_path);
        Inventory {
            quantities: Arc::new(Mutex::new(player.quantities())),
            unique: Arc::new(Mutex::new(player.unique())),
            mods: Arc::new(Mutex::new(player.mods())),
            crafting: Arc::default(),
            player: RwLock::new(Arc::new(player)),
            active: Arc::default(),
            quantities_path: cache_dir.join("quantities_cache.json"),
            state_path,
            account_name: Arc::default(),
            scan_at: Mutex::new(None),
            rewards: Mutex::default(),
        }
    }

    /// The player state published by the last scan.
    pub(crate) fn player(&self) -> Arc<PlayerState> {
        Arc::clone(&self.player.read().unwrap_or_else(|e| e.into_inner()))
    }

    pub(crate) fn publish_player(&self, player: PlayerState) {
        *self.player.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(player);
    }

    /// Records that an inventory scan at `at` replaced the counts; it holds
    /// every reward before it.
    pub(crate) fn scan_applied(&self, at: Millis) {
        *self.scan_at.lock().unwrap_or_else(|e| e.into_inner()) = Some(at);
        self.rewards
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Records a reward EE.log reported at `at`, added to the counts.
    pub(crate) fn reward_applied(&self, path: &str, count: i64, at: Millis) {
        self.rewards
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((at, path.to_string(), count));
    }

    /// Every count by game path: stackable items first, then unique items
    /// and mods where no stackable count exists.
    pub(crate) fn counts(&self) -> HashMap<String, i64> {
        let mut counts = self
            .quantities
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        for (path, &count) in self.unique.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            counts.entry(path.clone()).or_insert(count);
        }
        for (path, copies) in self.mods.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            counts.entry(path.clone()).or_insert(copies.total);
        }
        counts
    }

    /// The player rules' view: counts of stackable and unique items by item
    /// id, the rewards since the last scan and Foundry jobs.
    pub(crate) fn for_player(&self) -> hexdesk_player::Inventory {
        let mut counts: HashMap<String, i64> = HashMap::new();
        for (path, &n) in self
            .quantities
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
        {
            *counts
                .entry(ItemId::from_path(path).to_string())
                .or_insert(0) += n;
        }
        for (path, &n) in self.unique.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            counts
                .entry(ItemId::from_path(path).to_string())
                .or_insert(n);
        }
        let mut crafting: HashMap<String, i64> = HashMap::new();
        for job in self
            .crafting
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
        {
            *crafting
                .entry(ItemId::from_path(&job.unique_name).to_string())
                .or_insert(0) += 1;
        }
        hexdesk_player::Inventory {
            scan_at: *self.scan_at.lock().unwrap_or_else(|e| e.into_inner()),
            counts,
            rewards: self
                .rewards
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
            crafting,
        }
    }
}

#[derive(serde::Serialize, Clone)]
pub(crate) struct BlobStatusPayload {
    pub stage: String,
    pub detail: String,
}

#[derive(serde::Serialize, Clone)]
pub(crate) struct InventoryUpdate {
    pub quantities: HashMap<String, i64>,
    pub crafting: Vec<hexdesk_player::CraftingJob>,
    pub mastery_rank: Option<u32>,
    pub mastery_data: HashMap<String, u32>,
    pub changes: Vec<QuantityChange>,
    pub warframe_running: bool,
    pub scanned_at: i64,
    /// Warframe paths read from `InfestedFoundry.ConsumedSuits`.
    pub consumed_suits: Vec<String>,
    /// Mod and arcane copies, including their rank distribution.
    pub mods: HashMap<String, hexdesk_blob::ModCount>,
    /// The whole snapshot of socketed Archon Shards and Forma counts.
    #[serde(flatten)]
    pub upgrades: hexdesk_player::ItemUpgrades,
    /// Account name observed in EE.log, when available.
    pub player_name: Option<String>,
}

/// The catalogue facts a scan needs to name, group and alias the game paths
/// it reads.
pub(crate) struct ScanCatalog {
    pub path_to_name: HashMap<String, String>,
    pub crafting_names: HashMap<String, String>,
    pub path_to_category: HashMap<String, String>,
    pub alias_excluded: HashSet<String>,
    pub ignored_paths: HashSet<String>,
    pub stackable_paths: HashSet<String>,
    pub path_aliases: HashMap<String, String>,
}

/// What the scan loop starts from: the counts and player details of the
/// last run.
pub(crate) struct ScanStart {
    pub known: HashMap<String, i64>,
    pub prev_mods: HashMap<String, hexdesk_blob::ModCount>,
    pub unique_stable: HashMap<String, u8>,
    pub confirmed_unique: HashSet<String>,
    pub known_mods: HashMap<String, hexdesk_blob::ModCount>,
    pub current_mastery_rank: Option<u32>,
    pub current_mastery_data: HashMap<String, u32>,
    pub current_consumed_suits: Vec<String>,
    pub current_socketed_shards: HashMap<String, Vec<hexdesk_blob::ArchonShard>>,
    pub current_forma_counts: HashMap<String, u32>,
}

/// Starts the inventory scan loop unless it is already running.
pub(crate) fn start(app: &tauri::AppHandle, state: &AppState) -> Result<(), String> {
    if state.inventory.active.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let catalog = {
        let catalogue = state.catalogue.current();
        let export_names = crate::runtime::export_names::items();
        scan_catalog(
            &catalogue.items,
            &state.catalogue.corrections,
            export_names.as_deref(),
        )
    };

    let flag = state.inventory.active.clone();
    let (blob_tx, blob_rx) = std::sync::mpsc::channel::<hexdesk_blob::BlobRead>();

    worker::spawn(
        worker::Deps {
            app: app.clone(),
            flag: flag.clone(),
            db_path: state.db_path.clone(),
            inventory_state_cache_path: state.inventory.state_path.clone(),
            shared_quantities: state.inventory.quantities.clone(),
            shared_unique: state.inventory.unique.clone(),
            shared_mods: state.inventory.mods.clone(),
            shared_crafting: state.inventory.crafting.clone(),
            game_running: state.game.running.clone(),
            blob_rx,
            blob_tx,
        },
        catalog,
    );

    // The log tailer is application-lived; only its reward trigger follows
    // the scan loop's enabled state.
    Ok(())
}

/// The [`ScanCatalog`] of `wfcd_items` with the user's `corrections`. Items
/// neither names are named from `export_names`, so changes to items of a new
/// update are logged with their game name.
pub(crate) fn scan_catalog(
    wfcd_items: &[hexdesk_catalogue::WfcdItem],
    corrections: &HashMap<String, CorrectionEntry>,
    export_names: Option<&hexdesk_export::ItemNames>,
) -> ScanCatalog {
    let mut crafting_names: HashMap<String, String> = wfcd_items
        .iter()
        .map(|item| (item.unique_name.clone(), item.name.clone()))
        .collect();
    for (path, name) in [
        ("/_currency/Endo", "Endo"),
        ("/_currency/Credits", "Credits"),
        ("/_currency/Platinum", "Platinum"),
        ("/_currency/PlatinumGift", "Platinum (Gift)"),
    ] {
        crafting_names.insert(path.to_string(), name.to_string());
    }

    let path_aliases: HashMap<String, String> = [
        (
            "/Lotus/Powersuits/SiriusOrion/OrionSuit".to_string(),
            "/Lotus/Powersuits/SiriusOrion/SiriusSuit".to_string(),
        ),
        (
            "/Lotus/Powersuits/SiriusOrion/OrionSuitBlueprint".to_string(),
            "/Lotus/Types/Recipes/WarframeRecipes/SiriusOrionBlueprint".to_string(),
        ),
    ]
    .into_iter()
    .collect();

    let mut alias_excluded: HashSet<String> = path_aliases.keys().cloned().collect();
    let mut path_to_name = crafting_names.clone();
    for (alternate, primary) in &path_aliases {
        if let Some(name) = path_to_name.get(primary).cloned() {
            path_to_name.insert(alternate.clone(), name);
        }
    }

    let mut path_to_category: HashMap<String, String> = wfcd_items
        .iter()
        .map(|item| {
            (
                item.unique_name.clone(),
                hexdesk_catalogue::rules::fix_category(
                    &item.name,
                    &item.item_type,
                    &item.product_category,
                    &item.category,
                    &item.unique_name,
                ),
            )
        })
        .collect();

    for (path, name) in [
        ("/_currency/Endo", "Endo"),
        ("/_currency/Credits", "Credits"),
        ("/_currency/Platinum", "Platinum"),
        ("/_currency/PlatinumGift", "Platinum (Gift)"),
    ] {
        path_to_name.insert(path.to_string(), name.to_string());
        path_to_category.insert(path.to_string(), "Miscellaneous".to_string());
    }

    let ignored_paths: HashSet<String> = corrections
        .iter()
        .filter(|(_, correction)| correction.category.as_deref() == Some("Ignored"))
        .map(|(path, _)| path.clone())
        .collect();
    let stackable_paths: HashSet<String> = corrections
        .iter()
        .filter(|(_, correction)| correction.is_stackable == Some(true))
        .map(|(path, _)| path.clone())
        .collect();

    for path in &ignored_paths {
        path_to_name.remove(path);
        path_to_category.remove(path);
    }
    for (path, correction) in corrections {
        if ignored_paths.contains(path) {
            continue;
        }
        if let Some(name) = correction.name.as_ref().filter(|name| !name.is_empty()) {
            path_to_name.insert(path.clone(), name.clone());
        }
        if let Some(category) = &correction.category {
            path_to_category.insert(path.clone(), category.clone());
        }
    }
    for (path, item) in export_names.into_iter().flat_map(|names| names.iter()) {
        if !ignored_paths.contains(path) {
            path_to_name
                .entry(path.to_string())
                .or_insert_with(|| item.name.clone());
        }
    }
    alias_excluded.extend(ignored_paths.iter().cloned());

    ScanCatalog {
        path_to_name,
        crafting_names,
        path_to_category,
        alias_excluded,
        ignored_paths,
        stackable_paths,
        path_aliases,
    }
}

fn ranked_mods(player: &PlayerState) -> HashMap<String, hexdesk_blob::ModCount> {
    player
        .items
        .iter()
        .filter_map(|(path, item)| {
            item.ranks().map(|by_rank| {
                let total = by_rank.values().sum();
                (path.to_string(), hexdesk_blob::ModCount { total, by_rank })
            })
        })
        .collect()
}

/// The [`ScanStart`] from the shared counts and the stored player state.
pub(crate) fn scan_start(
    shared_quantities: &std::sync::Arc<std::sync::Mutex<HashMap<String, i64>>>,
    shared_mods: &std::sync::Arc<std::sync::Mutex<HashMap<String, hexdesk_blob::ModCount>>>,
    inventory_state_cache_path: &std::path::Path,
) -> ScanStart {
    let mut known = shared_quantities
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    let startup = load_player_state(inventory_state_cache_path);
    let prev_mods = ranked_mods(&startup);

    for (path, item) in &startup.items {
        if item.amount > 0
            && item.mod_ranks.is_none()
            && (item.is_stackable || !is_unique_path(path.as_str()))
        {
            known.entry(path.to_string()).or_insert(item.amount);
        }
    }
    {
        let mut quantities = shared_quantities
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if quantities.is_empty() && !known.is_empty() {
            *quantities = known.clone();
        }
    }

    let mut unique_stable: HashMap<String, u8> = startup
        .items
        .iter()
        .filter(|(path, item)| {
            item.mod_ranks.is_none()
                && item.amount > 0
                && !item.subsumed
                && !item.is_stackable
                && is_unique_path(path.as_str())
        })
        .map(|(path, _)| (path.to_string(), 4))
        .collect();
    let mut confirmed_unique: HashSet<String> = unique_stable.keys().cloned().collect();

    let known_mods = {
        let from_shared = shared_mods
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        if from_shared.is_empty() {
            prev_mods.clone()
        } else {
            from_shared
        }
    };

    let current_mastery_rank = startup.mastery_rank;
    let current_mastery_data = startup
        .items
        .iter()
        .filter(|(_, item)| item.mastery_rank > 0)
        .map(|(path, item)| (path.to_string(), item.mastery_rank))
        .collect();
    let current_consumed_suits = startup.consumed_suits();
    let current_socketed_shards = startup
        .items
        .iter()
        .filter(|(_, item)| !item.archon_shards.is_empty())
        .map(|(path, item)| (path.to_string(), item.archon_shards.clone()))
        .collect();
    let current_forma_counts = startup
        .items
        .iter()
        .filter_map(|(path, item)| item.forma_count.map(|count| (path.to_string(), count)))
        .collect();

    for suit in &current_consumed_suits {
        confirmed_unique.remove(suit);
        unique_stable.remove(suit);
    }

    ScanStart {
        known,
        prev_mods,
        unique_stable,
        confirmed_unique,
        known_mods,
        current_mastery_rank,
        current_mastery_data,
        current_consumed_suits,
        current_socketed_shards,
        current_forma_counts,
    }
}

#[cfg(test)]
mod scan_catalog_tests {
    use super::*;

    /// A whole export item name table with `extra` entries besides the filler.
    fn export_names(extra: &[(&str, &str)]) -> hexdesk_export::ItemNames {
        let table = hexdesk_export::ItemTable::Resources;
        let mut entries: Vec<String> = (0..table.min_items())
            .map(|i| format!(r#"{{"uniqueName":"/Lotus/Filler/Item{i}","name":"Filler {i}"}}"#))
            .collect();
        for (path, name) in extra {
            entries.push(format!(r#"{{"uniqueName":"{path}","name":"{name}"}}"#));
        }
        let json = format!(r#"{{"ExportResources":[{}]}}"#, entries.join(","));
        let hash = hexdesk_export::ContentHash::of(json.as_bytes());
        hexdesk_export::parse_item_names(table, json.as_bytes(), &hash)
            .unwrap()
            .0
    }

    fn item(path: &str, name: &str) -> hexdesk_catalogue::WfcdItem {
        serde_json::from_value(serde_json::json!({
            "name": name, "unique_name": path, "category": "Resources",
            "item_type": "Resource", "product_category": "", "image_name": null,
            "vaulted": null, "ducats": null, "mastery_req": null,
            "omega_attenuation": null, "fusion_limit": null, "max_level_cap": null,
            "tradable": null, "masterable": null
        }))
        .unwrap()
    }

    #[test]
    fn items_of_a_new_update_are_named_from_the_export() {
        let new = "/Lotus/Types/Gameplay/TauFornax/Resources/TauFornaxDogTagAce";
        let known = "/Lotus/Types/Items/MiscItems/Known";
        let ignored = "/Lotus/Types/Items/MiscItems/Ignored";
        let corrections = HashMap::from([(
            ignored.to_string(),
            CorrectionEntry {
                path: ignored.to_string(),
                name: None,
                category: Some("Ignored".into()),
                tradeable_wfm: None,
                is_stackable: None,
            },
        )]);
        let names = export_names(&[
            (new, "Fornax Alliance Ace Card"),
            (known, "Export Spelling"),
            (ignored, "Ignored Item"),
        ]);

        let catalog = scan_catalog(&[item(known, "Known Item")], &corrections, Some(&names));

        assert_eq!(
            catalog.path_to_name.get(new).map(String::as_str),
            Some("Fornax Alliance Ace Card")
        );
        // The catalogue's name wins, and ignored paths stay unnamed.
        assert_eq!(
            catalog.path_to_name.get(known).map(String::as_str),
            Some("Known Item")
        );
        assert!(!catalog.path_to_name.contains_key(ignored));
    }
}
