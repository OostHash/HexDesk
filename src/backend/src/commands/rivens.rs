//! Thin adapters for the Riven database and the saved riven rolls.

use hexdesk_rivens::{RivenAnalysis, VerdictLevel};
use tauri::State;

use crate::app::state::AppState;

#[tauri::command]
pub(crate) fn save_riven_roll(
    state: State<'_, AppState>,
    weapon: String,
    label: String,
    stats_json: String,
    verdict: String,
    score: f64,
) -> Result<String, String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    let count = database.saved_riven_count().unwrap_or(0);
    if count >= 50 {
        return Err("Maximum of 50 saved rivens reached. Delete some to save more.".into());
    }
    let id = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let saved_at = jiff::ZonedDateTime::now()
        .strftime("%Y-%m-%dT%H:%M:%S")
        .to_string();
    let riven = hexdesk_persist::SavedRiven {
        id: id.clone(),
        weapon,
        label,
        stats_json,
        verdict,
        score,
        saved_at,
    };
    database.save_riven(&riven).map_err(|e| e.to_string())?;
    Ok(id)
}

/// A saved roll with the level of its verdict.
#[derive(serde::Serialize)]
pub(crate) struct SavedRoll {
    #[serde(flatten)]
    riven: hexdesk_persist::SavedRiven,
    level: VerdictLevel,
}

#[tauri::command]
pub(crate) fn get_saved_riven_rolls(state: State<'_, AppState>) -> Result<Vec<SavedRoll>, String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    let rolls = database.saved_rivens().map_err(|e| e.to_string())?;
    Ok(rolls
        .into_iter()
        .map(|riven| SavedRoll {
            level: VerdictLevel::from_text(&riven.verdict),
            riven,
        })
        .collect())
}

#[tauri::command]
pub(crate) fn delete_saved_riven_roll(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    database.delete_saved_riven(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn rename_saved_riven_roll(
    state: State<'_, AppState>,
    id: String,
    label: String,
) -> Result<(), String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    database
        .rename_saved_riven(&id, &label)
        .map_err(|e| e.to_string())
}

/// Every weapon in the Riven database, sorted.
#[tauri::command]
pub(crate) fn get_riven_weapons() -> Vec<String> {
    crate::runtime::rivens::database().weapons()
}

/// Fetches the Riven database now; returns its weapon count. A fetch that
/// misses a tab keeps the current database and fails.
#[tauri::command]
pub(crate) async fn reload_riven_database(app: tauri::AppHandle) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || crate::runtime::rivens::refresh_now(&app))
        .await
        .map_err(|e| e.to_string())?
}

/// Every stat the analyzer offers for a roll.
#[tauri::command]
pub(crate) fn get_riven_roll_stats() -> Vec<hexdesk_rivens::RollStat> {
    hexdesk_rivens::ROLL_STATS.to_vec()
}

/// The roll rated against the weapon's recommendations; None when the
/// weapon is not in the database. Stats are full names, such as
/// "Critical Damage".
#[tauri::command]
pub(crate) fn analyze_riven(
    weapon: String,
    positives: Vec<String>,
    negatives: Vec<String>,
) -> Option<RivenAnalysis> {
    crate::runtime::rivens::analyze(&weapon, &positives, &negatives)
}
