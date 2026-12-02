//! The app side of `hexdesk-player` (`src/backend/crates/player`): builds its
//! catalogue and inventory from the app state, keeps when the inventory was
//! last scanned and which rewards EE.log reported since, and serves the
//! Relic Reward cards.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use hexdesk_model::ItemId;
use hexdesk_player::{Catalogue, Inventory, Item, Millis, RecipeLine, RewardCard};
use tauri::{Manager, State};

use crate::app::state::AppState;

#[tauri::command]
pub(crate) fn get_current_quantities(state: State<AppState>) -> HashMap<String, i64> {
    let mut quantities = state
        .inventory
        .quantities
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    let unique = state
        .inventory
        .unique
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    for (name, &count) in unique.iter() {
        quantities.entry(name.clone()).or_insert(count);
    }
    let mods = state
        .inventory
        .mods
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    for (path, copies) in mods.iter() {
        quantities.entry(path.clone()).or_insert(copies.total);
    }
    quantities
}

#[tauri::command]
pub(crate) fn get_player_name(state: State<AppState>) -> Option<String> {
    state
        .inventory
        .account_name
        .lock()
        .ok()
        .and_then(|name| name.clone())
}

#[tauri::command]
pub(crate) fn get_current_crafting(state: State<AppState>) -> Vec<hexdesk_player::CraftingJob> {
    state
        .inventory
        .crafting
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

/// When the last inventory scan was applied; None while the counts come from
/// the saved scan.
static SCAN_AT: Mutex<Option<Millis>> = Mutex::new(None);

/// Rewards EE.log reported since the last scan: when, which item, how many.
static REWARDS: Mutex<Vec<(Millis, String, i64)>> = Mutex::new(Vec::new());

/// Records that an inventory scan replaced the counts; it holds every reward
/// before it.
pub(crate) fn scan_applied() {
    *SCAN_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some(crate::runtime::overlays::now());
    REWARDS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Records a reward EE.log reported, added to the counts.
pub(crate) fn reward_applied(path: &str, count: i64) {
    REWARDS.lock().unwrap_or_else(|e| e.into_inner()).push((
        crate::runtime::overlays::now(),
        path.to_string(),
        count,
    ));
}

/// The catalogue of the current snapshot.
pub(crate) fn catalogue(app: &tauri::AppHandle) -> Arc<Catalogue> {
    app.state::<AppState>().catalogue.for_player()
}

/// The player rules' view of a catalogue snapshot: every item, and the first
/// level of each recipe.
pub(crate) fn catalogue_of(snapshot: &hexdesk_catalogue::Catalogue) -> Catalogue {
    let items = snapshot
        .items
        .iter()
        .map(|i| Item {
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
                .map(|l| RecipeLine {
                    path: l.unique_name.clone(),
                    name: l.name.clone(),
                    count: l.count,
                })
                .collect();
            (built.clone(), lines)
        })
        .collect();
    Catalogue::new(items, recipes)
}

/// The inventory: counts of stackable and unique items, the rewards since the
/// last scan and Foundry jobs.
pub(crate) fn inventory(app: &tauri::AppHandle) -> Inventory {
    let state = app.state::<AppState>();
    let mut counts: HashMap<String, i64> = HashMap::new();
    for (path, &n) in state
        .inventory
        .quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
    {
        *counts
            .entry(ItemId::from_path(path).to_string())
            .or_insert(0) += n;
    }
    for (path, &n) in state
        .inventory
        .unique
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
    {
        counts
            .entry(ItemId::from_path(path).to_string())
            .or_insert(n);
    }
    let mut crafting: HashMap<String, i64> = HashMap::new();
    for job in state
        .inventory
        .crafting
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
    {
        *crafting
            .entry(ItemId::from_path(&job.unique_name).to_string())
            .or_insert(0) += 1;
    }
    Inventory {
        scan_at: *SCAN_AT.lock().unwrap_or_else(|e| e.into_inner()),
        counts,
        rewards: REWARDS.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        crafting,
    }
}

/// A time of day for log lines: "13:05:42".
pub(crate) fn time_of_day(at: Millis) -> String {
    jiff::Timestamp::from_millisecond(at)
        .map(|t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|_| at.to_string())
}

/// The Relic Reward cards for reward paths ("?:text" is OCR text that
/// matched no reward). Each card's counts and their sources are logged.
#[tauri::command]
pub(crate) fn get_reward_cards(app: tauri::AppHandle, paths: Vec<String>) -> Vec<RewardCard> {
    let catalogue = catalogue(&app);
    let inventory = inventory(&app);
    paths
        .iter()
        .map(|path| {
            if let Some(text) = path.strip_prefix("?:") {
                let mut card = hexdesk_player::sets::reward_card(&catalogue, &inventory, path);
                card.name = text.to_string();
                return card;
            }
            if catalogue.item(path).is_none() {
                hexdesk_diag::info!(
                    relic_reward,
                    path = %ItemId::from_path(path),
                    "Reward path matches no catalogue item"
                );
            }
            let card = hexdesk_player::sets::reward_card(&catalogue, &inventory, path);
            hexdesk_diag::info!(relic_reward, "Reward card: {}", card.explain(&time_of_day));
            card
        })
        .collect()
}
