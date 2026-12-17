//! Thin adapters for the Riven database and the saved riven rolls.

use hexdesk_persist::SavedRiven;
use hexdesk_rivens::{Database, RivenAnalysis, VerdictLevel};
use tauri::State;

use crate::app::state::AppState;

/// The part of a saved stat its rating depends on.
#[derive(serde::Deserialize)]
struct SavedStat {
    name: String,
    positive: bool,
}

/// The stats of a saved roll rated against `database`; None when the weapon is
/// not in it. Fails on a roll without stats.
fn rate(
    database: &Database,
    weapon: &str,
    stats_json: &str,
) -> Result<Option<RivenAnalysis>, String> {
    let stats: Vec<SavedStat> = serde_json::from_str(stats_json).map_err(|e| e.to_string())?;
    if stats.is_empty() {
        return Err("A roll needs at least one stat.".into());
    }
    let (positives, negatives): (Vec<SavedStat>, Vec<SavedStat>) =
        stats.into_iter().partition(|stat| stat.positive);
    let names = |stats: Vec<SavedStat>| -> Vec<String> {
        stats.into_iter().map(|stat| stat.name).collect()
    };
    Ok(database
        .get(weapon)
        .map(|entry| hexdesk_rivens::analyze(entry, &names(positives), &names(negatives))))
}

/// The verdict and score to store with a roll: what it shows while the riven
/// database does not have its weapon. Empty without a rating.
fn stored_rating(weapon: &str, stats_json: &str) -> Result<(String, f64), String> {
    let rating = rate(&crate::runtime::rivens::database(), weapon, stats_json)?;
    Ok(rating.map_or_else(Default::default, |r| (r.verdict, f64::from(r.score))))
}

#[tauri::command]
pub(crate) fn save_riven_roll(
    state: State<'_, AppState>,
    weapon: String,
    label: String,
    stats_json: String,
) -> Result<String, String> {
    let (verdict, score) = stored_rating(&weapon, &stats_json)?;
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
    let riven = SavedRiven {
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

/// Changes the name and the stats of a saved roll and rates it again. The roll
/// keeps its id and date, and stays as it was when this fails.
#[tauri::command]
pub(crate) fn update_saved_riven_roll(
    state: State<'_, AppState>,
    id: String,
    weapon: String,
    label: String,
    stats_json: String,
) -> Result<(), String> {
    let (verdict, score) = stored_rating(&weapon, &stats_json)?;
    let database = state.database.lock().map_err(|e| e.to_string())?;
    let found = database
        .update_saved_riven(&id, &label, &stats_json, &verdict, score)
        .map_err(|e| e.to_string())?;
    if found {
        Ok(())
    } else {
        Err("This roll is no longer saved.".into())
    }
}

/// A saved roll with the level of its verdict.
#[derive(serde::Serialize)]
pub(crate) struct SavedRoll {
    #[serde(flatten)]
    riven: SavedRiven,
    level: VerdictLevel,
}

/// The roll with the rating `database` gives it now, or the stored one when
/// the weapon is not in it.
fn rated(database: &Database, mut riven: SavedRiven) -> SavedRoll {
    match rate(database, &riven.weapon, &riven.stats_json) {
        Ok(Some(rating)) => {
            riven.verdict = rating.verdict;
            riven.score = f64::from(rating.score);
            SavedRoll {
                riven,
                level: rating.level,
            }
        }
        _ => SavedRoll {
            level: VerdictLevel::from_text(&riven.verdict),
            riven,
        },
    }
}

#[tauri::command]
pub(crate) fn get_saved_riven_rolls(state: State<'_, AppState>) -> Result<Vec<SavedRoll>, String> {
    let rolls = {
        let database = state.database.lock().map_err(|e| e.to_string())?;
        database.saved_rivens().map_err(|e| e.to_string())?
    };
    let riven_database = crate::runtime::rivens::database();
    Ok(rolls
        .into_iter()
        .map(|riven| rated(&riven_database, riven))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn riven_database() -> Database {
        let tabs = hexdesk_rivens::api::TABS
            .iter()
            .map(|&gid| {
                let csv = std::fs::read_to_string(format!(
                    "{}/tests/fixtures/baseline/rivens/tab-{gid}.csv",
                    env!("CARGO_MANIFEST_DIR")
                ))
                .unwrap();
                (gid, csv)
            })
            .collect();
        Database::from_tabs(&tabs).unwrap()
    }

    fn saved(weapon: &str, stats_json: &str) -> SavedRiven {
        SavedRiven {
            id: "1".into(),
            weapon: weapon.into(),
            label: "Keeper".into(),
            stats_json: stats_json.into(),
            verdict: "GREAT ROLL — an older verdict".into(),
            score: 0.9,
            saved_at: "2026-11-02T18:00:00".into(),
        }
    }

    /// Verbatim what the overlay and the analyzer save: values are text, and
    /// the overlay adds the class of the stat.
    const FROM_OVERLAY: &str = r#"[
        {"name":"Critical Damage","value":"+112%","positive":true,"class":"wanted"},
        {"name":"Damage to Corpus","value":"x1.29","positive":true,"class":"neutral"},
        {"name":"Zoom","value":"-34%","positive":false,"class":"safe"}]"#;
    const FROM_ANALYZER: &str = r#"[
        {"name":"Critical Damage","value":"112","positive":true,"useMultiplier":false},
        {"name":"Damage to Corpus","value":"1.29","positive":true,"useMultiplier":true},
        {"name":"Zoom","value":"34","positive":false,"useMultiplier":false}]"#;

    #[test]
    fn a_saved_roll_gets_the_rating_of_the_analyzer() {
        let database = riven_database();
        let now = hexdesk_rivens::analyze(
            database.get("acceltra").unwrap(),
            &[
                "Critical Damage".to_string(),
                "Damage to Corpus".to_string(),
            ],
            &["Zoom".to_string()],
        );
        assert_ne!(now.level, VerdictLevel::Great);
        for weapon in ["acceltra", "Acceltra"] {
            for stats in [FROM_OVERLAY, FROM_ANALYZER] {
                let roll = rated(&database, saved(weapon, stats));
                assert_eq!(roll.riven.verdict, now.verdict);
                assert_eq!(roll.riven.score, f64::from(now.score));
                assert_eq!(roll.level, now.level);
            }
        }
    }

    #[test]
    fn a_saved_roll_keeps_its_rating_without_its_weapon() {
        for database in [Database::default(), riven_database()] {
            let roll = rated(&database, saved("not a weapon", FROM_OVERLAY));
            assert_eq!(roll.riven.verdict, "GREAT ROLL — an older verdict");
            assert_eq!(roll.riven.score, 0.9);
            assert_eq!(roll.level, VerdictLevel::Great);
        }
    }

    #[test]
    fn a_roll_without_stats_is_refused() {
        for stats in ["[]", "", "{}"] {
            assert!(
                rate(&Database::default(), "soma", stats).is_err(),
                "{stats}"
            );
        }
    }
}
