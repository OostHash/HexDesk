//! Inventory scan commands: starting and stopping the scan loop, the rivens
//! from the stored player state, and forgetting what scans recorded.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use hexdesk_catalogue::rules::is_veiled_riven;
use hexdesk_persist::load_player_state;
use tauri::State;

use crate::app::state::AppState;
use crate::runtime;

/// Starts the inventory scan loop.
#[tauri::command]
pub(crate) async fn start_monitor(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    runtime::scan::start(&app, state.inner())
}

/// Stops the inventory scan loop.
#[tauri::command]
pub(crate) fn stop_monitor(state: State<AppState>) {
    state.inventory.active.store(false, Ordering::SeqCst);
}

/// Asks the game-presence supervisor to look for the game now.
#[tauri::command]
pub(crate) fn poke_scan(state: State<AppState>) {
    state.game.look_now.store(true, Ordering::SeqCst);
}

/// Whether the inventory scan loop runs.
#[tauri::command]
pub(crate) fn get_monitor_status(state: State<AppState>) -> bool {
    state.inventory.active.load(Ordering::SeqCst)
}

/// The rivens in the stored player state, with their weapons, stats and
/// warframe.market listing (`src/backend/crates/rivens/src/owned.rs`).
#[tauri::command]
pub(crate) async fn get_rivens(
    state: tauri::State<'_, AppState>,
) -> Result<hexdesk_rivens::OwnedRivens, String> {
    let path = state.inventory.state_path.clone();
    let catalogue = state.catalogue.current();
    let holdings = crate::commands::items::holdings(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let names: HashMap<&str, &str> = catalogue
            .list
            .iter()
            .map(|i| (i.unique_name.as_str(), i.name.as_str()))
            .collect();
        let veiled_placeholders: Vec<&str> = catalogue
            .list
            .iter()
            .filter(|i| {
                matches!(i.category.as_str(), "Mods" | "Arcanes") && is_veiled_riven(&i.unique_name)
            })
            .map(|i| i.unique_name.as_str())
            .collect();
        let rivens = load_player_state(&path)
            .rivens
            .into_iter()
            .map(|r| owned_riven(r, &names, &catalogue.weapon_dispositions))
            .collect();
        let mut owned = hexdesk_rivens::owned_rivens(rivens);
        owned.with_placeholders(veiled_placeholders.into_iter().map(|name| {
            let quantity = u32::try_from(holdings.owned(name)).unwrap_or(0);
            (name, quantity)
        }));
        owned
    })
    .await
    .map_err(|error| error.to_string())
}

/// The Archon Shards and Forma of the last scan, for a window that opens or
/// reloads between inventory updates.
#[tauri::command]
pub(crate) fn get_item_upgrades(state: State<'_, AppState>) -> hexdesk_player::ItemUpgrades {
    hexdesk_player::ItemUpgrades::of(&state.inventory.player())
}

/// One stored riven with its weapon's name and disposition. A weapon the
/// catalogue does not know is named by the last part of its path.
fn owned_riven(
    r: hexdesk_blob::BlobRivenEntry,
    names: &HashMap<&str, &str>,
    dispositions: &HashMap<String, f32>,
) -> hexdesk_rivens::OwnedRiven {
    use hexdesk_blob::RivenState;
    use hexdesk_rivens::{RawStat, RivenStage};
    let stat = |s: hexdesk_blob::BlobRivenStat| RawStat {
        tag: s.tag,
        value: s.value,
    };
    let mod_name = if r.mod_name.is_empty() {
        hexdesk_blob::compute_riven_mod_name(&r.buffs)
    } else {
        r.mod_name
    };
    hexdesk_rivens::OwnedRiven {
        item_id: r.item_id,
        item_type: r.item_type,
        stage: match r.riven_state {
            RivenState::Unrevealed => RivenStage::Unrevealed,
            RivenState::Revealed => RivenStage::Revealed,
            RivenState::Unlocked => RivenStage::Unlocked,
        },
        weapon: r.compat.as_deref().map(|compat| {
            names
                .get(compat)
                .map(|name| (*name).to_string())
                .unwrap_or_else(|| compat.rsplit('/').next().unwrap_or(compat).to_string())
        }),
        disposition: r
            .compat
            .as_deref()
            .and_then(|compat| dispositions.get(compat))
            .map_or(1.0, |d| f64::from(*d)),
        challenge_type: r.challenge_type,
        challenge_complication: r.challenge_complication,
        lvl_req: r.lvl_req,
        polarity: r.polarity,
        buffs: r.buffs.into_iter().map(stat).collect(),
        curses: r.curses.into_iter().map(stat).collect(),
        rank: u32::from(r.mod_rank),
        count: r.count,
        rerolls: r.rerolls,
        mod_name,
    }
}

/// Forgets durable and in-memory scan state.
#[tauri::command]
pub(crate) fn clear_cache(state: State<AppState>) -> Result<(), String> {
    let database = state.database.lock().map_err(|error| error.to_string())?;
    database
        .clear_quantity_changes()
        .map_err(|error| error.to_string())?;
    drop(database);

    state
        .inventory
        .quantities
        .lock()
        .map_err(|error| error.to_string())?
        .clear();
    state
        .inventory
        .unique
        .lock()
        .map_err(|error| error.to_string())?
        .clear();
    state
        .inventory
        .mods
        .lock()
        .map_err(|error| error.to_string())?
        .clear();
    state
        .inventory
        .publish_player(hexdesk_player::PlayerState::default());

    let _ = std::fs::remove_file(&state.inventory.quantities_path);
    let _ = std::fs::remove_file(&state.inventory.state_path);
    let _ = std::fs::remove_file(crate::runtime::scan::scan_state_path(
        &state.inventory.state_path,
    ));

    Ok(())
}
