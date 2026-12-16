//! The worldstate commands: the state as it stands now and the fissures the
//! player watches.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;
use tauri::State;

use crate::app::clock;
use crate::app::state::AppState;
use crate::runtime::worldstate::{cycle_names, parse_worldstate, parsed_worldstate};

/// The worldstate as it stands now, with the news, the Steel Path Incursions
/// of today and the arbitration of this hour. Fails until the first
/// worldstate was fetched.
#[tauri::command]
pub(crate) async fn fetch_worldstate(state: State<'_, AppState>) -> Result<Value, String> {
    let raw = state
        .worldstate
        .raw()
        .ok_or("The worldstate has not been loaded yet")?;
    let names = state.worldstate.names();
    let news = state.worldstate.news();
    let catalogue = state.catalogue.current();
    let cycle = state.worldstate.cycle();
    let incursions = state.worldstate.incursions();
    let arbitrations = state.worldstate.arbitrations();
    tokio::task::spawn_blocking(move || {
        let mut result = parse_worldstate(&raw, &names, &catalogue, cycle.as_deref());
        if let Some(obj) = result.as_object_mut() {
            let news = news.map_or_else(|| Value::Array(Vec::new()), |n| n.as_ref().clone());
            obj.insert("news".to_string(), news);
            let today = incursions.map_or(Value::Null, |incursions| {
                incursions.of_today(clock::now_millis(), &names)
            });
            obj.insert("incursions".to_string(), today);
            let arbitration = arbitrations.map_or(Value::Null, |arbitrations| {
                arbitrations.at(clock::now_millis(), &names)
            });
            obj.insert("arbitration".to_string(), arbitration);
        }
        result
    })
    .await
    .map_err(|e| format!("task error: {e}"))
}

/// The rewards per stage of every open-world bounty, by the bounty's id, with
/// the ones the player misses marked. A bounty without a known reward table is
/// left out.
#[tauri::command]
pub(crate) fn get_bounty_rewards(
    state: State<'_, AppState>,
) -> HashMap<String, Vec<hexdesk_data::BountyStage>> {
    let Some(raw) = state.worldstate.raw() else {
        return HashMap::new();
    };
    let names = state.worldstate.names();
    let catalogue = state.catalogue.current();
    let holdings = crate::commands::items::holdings(&state);
    let rewards = hexdesk_data::BountyRewards::new(&catalogue, &holdings);
    let cycle = state.worldstate.cycle();
    let cycle = cycle.as_deref().map(|cycle| cycle_names(cycle, &catalogue));
    hexdesk_worldstate::current_bounties(&raw, clock::now_millis(), &names, cycle)
        .into_iter()
        .filter_map(|bounty| {
            let stages = rewards.stages(&bounty.table, bounty.pay.len())?;
            Some((bounty.id, stages))
        })
        .collect()
}

/// Both tracks of The Circuit with the choices of this week and the player's
/// own progress. Empty until the first worldstate was fetched, or when it names
/// no current week.
#[tauri::command]
pub(crate) fn get_circuit(state: State<'_, AppState>) -> Vec<hexdesk_data::CircuitTrack> {
    let now = clock::now_millis();
    let week = state
        .worldstate
        .raw()
        .and_then(|raw| hexdesk_worldstate::circuit_week(&raw, now));
    let Some(week) = week else {
        return Vec::new();
    };
    let catalogue = state.catalogue.current();
    let holdings = crate::commands::items::holdings(&state);
    let rewards = hexdesk_data::BountyRewards::new(&catalogue, &holdings);
    let player = state.inventory.player();
    hexdesk_data::circuit_tracks(
        &rewards,
        &week.normal,
        &week.steel_path,
        &player.circuit,
        now,
    )
}

/// What the Sortie, the Archon Hunt, the Archimedeas and the 1999 calendar can
/// give, by their timer id, with what the player misses marked.
#[tauri::command]
pub(crate) fn get_activity_rewards(
    state: State<'_, AppState>,
) -> BTreeMap<&'static str, Vec<hexdesk_data::RewardGroup>> {
    let now = clock::now_millis();
    let raw = state.worldstate.raw();
    let archon = raw
        .as_deref()
        .and_then(|raw| hexdesk_worldstate::archon_of_week(raw, now));
    let calendar = raw.as_deref().map_or_else(Vec::new, |raw| {
        hexdesk_worldstate::calendar_rewards(raw, now, &state.worldstate.names())
    });
    let catalogue = state.catalogue.current();
    let holdings = crate::commands::items::holdings(&state);
    let rewards = hexdesk_data::BountyRewards::new(&catalogue, &holdings);
    hexdesk_data::activity_rewards(&rewards, archon.as_deref(), &calendar)
}

/// The player's rank and standing in the current Nightwave season. `None`
/// without a season in the worldstate or without a scan that read standing.
#[tauri::command]
pub(crate) fn get_nightwave_standing(
    state: State<'_, AppState>,
) -> Option<hexdesk_data::StoreStanding> {
    let raw = state.worldstate.raw()?;
    let season = hexdesk_worldstate::active_nightwave_tag(&raw, clock::now_millis())?;
    hexdesk_data::nightwave_standing(&state.inventory.player().standing, season)
}

/// How far the player is in each Nightwave challenge the scan has progress
/// for, by the challenge's path. Empty without a scan.
#[tauri::command]
pub(crate) fn get_nightwave_progress(
    state: State<'_, AppState>,
) -> BTreeMap<String, hexdesk_data::ChallengeProgress> {
    hexdesk_data::challenge_progress(
        &state.catalogue.current().nightwave_challenges,
        &state.inventory.player().nightwave_progress,
    )
}

/// What the alerts of Gift From The Lotus give, by alert id, with what the
/// player misses marked, and the item they are all for.
#[tauri::command]
pub(crate) fn get_gift_alerts(state: State<'_, AppState>) -> hexdesk_data::GiftAlerts {
    let alerts = state.worldstate.raw().map_or_else(Vec::new, |raw| {
        hexdesk_worldstate::gift_rewards(&raw, clock::now_millis())
    });
    let catalogue = state.catalogue.current();
    let holdings = crate::commands::items::holdings(&state);
    let rewards = hexdesk_data::BountyRewards::new(&catalogue, &holdings);
    hexdesk_data::gift_alerts(&rewards, &alerts)
}

/// What each side of every invasion node gives, by the id of the node, with
/// what the player misses marked.
#[tauri::command]
pub(crate) fn get_invasion_rewards(
    state: State<'_, AppState>,
) -> BTreeMap<String, hexdesk_data::InvasionRewards> {
    let nodes = state
        .worldstate
        .raw()
        .map_or_else(Vec::new, |raw| hexdesk_worldstate::invasion_rewards(&raw));
    let catalogue = state.catalogue.current();
    let holdings = crate::commands::items::holdings(&state);
    let rewards = hexdesk_data::BountyRewards::new(&catalogue, &holdings);
    hexdesk_data::invasion_rewards(&rewards, &nodes)
}

/// The active fissures the saved watches match, Lith first. Empty until the
/// first worldstate was fetched.
#[tauri::command]
pub(crate) fn get_watched_fissures(
    state: State<'_, AppState>,
) -> Vec<hexdesk_worldstate::ActiveFissure> {
    let Some(worldstate) = parsed_worldstate(&state) else {
        return Vec::new();
    };
    let settings = state.settings.snapshot();
    let watches = hexdesk_worldstate::watches_from(settings.get("fissureWatches"));
    hexdesk_worldstate::watched_fissures(
        &hexdesk_worldstate::active_fissures(&worldstate),
        &watches,
    )
}
