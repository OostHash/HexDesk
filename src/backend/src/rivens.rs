//! The Riven database the Rivens screen and the riven overlay rate rolls
//! with, and reading riven cards on screen. The database rules live in
//! `src/backend/crates/rivens`.

use hexdesk_diag::{debug, info, warn, DiagError, Kind, Source};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock};
use tauri::{Emitter, State};

use hexdesk_overlays::read::riven;
use hexdesk_rivens::{Database, RivenAnalysis};

use crate::app_state::AppState;
use crate::{cache, events, ocr};

// ─── Riven database ───────────────────────────────────────────────────────────

/// Where the CSV of every tab of the last complete fetch is kept, as one
/// JSON object by tab id, so a write never mixes two fetches.
const STORED_FILE: &str = "riven_db.json";

/// The published database. The riven overlay reads it outside any command,
/// so it is not part of the app state.
static DATABASE: RwLock<Option<Arc<Database>>> = RwLock::new(None);

/// The published database; empty until one was stored or fetched.
pub(crate) fn database() -> Arc<Database> {
    DATABASE
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

fn publish(database: Database) {
    *DATABASE.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(database));
}

/// The tabs of a stored file, by tab id.
fn read_stored(path: &Path) -> Option<HashMap<u64, String>> {
    let bytes = std::fs::read(path).ok()?;
    let by_id: HashMap<String, String> = serde_json::from_slice(&bytes).ok()?;
    by_id
        .into_iter()
        .map(|(id, csv)| id.parse().ok().map(|id| (id, csv)))
        .collect()
}

/// Publishes the database stored in `cache_dir`, so an offline start has
/// one. Nothing is published when none is stored or it is incomplete.
pub(crate) fn load_stored(cache_dir: &Path) {
    let Some(tabs) = read_stored(&cache_dir.join(STORED_FILE)) else {
        return;
    };
    match Database::from_tabs(&tabs) {
        Ok(stored) => publish(stored),
        Err(e) => warn!(riven, error = %e, "The stored riven database is not used"),
    }
}

/// Fetches every tab. Fails on the first tab that does not load.
fn fetch_tabs() -> Result<HashMap<u64, String>, String> {
    hexdesk_rivens::api::TABS
        .iter()
        .map(|&gid| {
            crate::net::get_text(&hexdesk_rivens::api::tab(gid).url)
                .map(|csv| (gid, csv))
                .map_err(|e| format!("riven database tab {gid}: {e}"))
        })
        .collect()
}

/// Fetches the whole database, and stores and publishes it only when every
/// tab loaded and lists weapons. Otherwise the published database stays.
fn refresh(app: &tauri::AppHandle) -> Result<usize, String> {
    let had_data = !database().is_empty();
    let fetched = fetch_tabs().and_then(|tabs| Database::from_tabs(&tabs).map(|db| (tabs, db)));
    let (tabs, fresh) = match fetched {
        Ok(fetched) => fetched,
        Err(e) => {
            let source = if had_data {
                cache::Source::Stale
            } else {
                cache::Source::Fallback
            };
            cache::set_status(
                "riven-db",
                cache::CacheStatus {
                    source,
                    last_updated: Some(cache::now_unix()),
                    warning: Some(format!("riven-db: the refresh failed: {e}")),
                },
            );
            return Err(e);
        }
    };
    let by_id: HashMap<String, &String> =
        tabs.iter().map(|(id, csv)| (id.to_string(), csv)).collect();
    let stored = serde_json::to_vec(&by_id)
        .map_err(|e| e.to_string())
        .and_then(|json| {
            hexdesk_persist::atomic_write(&crate::paths::cache_dir().join(STORED_FILE), &json)
                .map_err(|e| e.to_string())
        });
    if let Err(e) = stored {
        warn!(riven, error = %e, "The riven database could not be stored");
    }
    let count = fresh.len();
    info!(riven, weapons = count, "Riven database refreshed");
    publish(fresh);
    cache::set_status(
        "riven-db",
        cache::CacheStatus {
            source: cache::Source::Refreshed,
            last_updated: Some(cache::now_unix()),
            warning: None,
        },
    );
    let _ = app.emit(events::RIVEN_DB_UPDATED, count);
    Ok(count)
}

/// Daily: fetches the database. A failure is retried through the task's
/// backoff.
pub fn refresh_riven_db_task(app: &tauri::AppHandle, _force: bool) -> Result<(), String> {
    refresh(app).map(|_| ())
}

/// Returns a map of weapon unique_name → riven disposition (omegaAttenuation).
/// Data comes from All.json (fetched during item load) — no extra HTTP request.
#[tauri::command]
pub(crate) fn get_weapon_dispositions(state: State<AppState>) -> HashMap<String, f32> {
    state.catalogue().weapon_dispositions.clone()
}

/// Reads the riven card on screen: the weapon, the rolled stats and, on the
/// comparison screen, the stats of the card before the reroll.
pub(crate) async fn read_riven_card(
    visit: hexdesk_overlays::VisitId,
) -> Result<serde_json::Value, DiagError> {
    let started = std::time::Instant::now();
    info!(riven, "Riven OCR started");

    // Capture y 0–0.75: includes the "INVENTORY / MODS" header at the top and the
    // "FITS IN" weapon panel on the right. We retry until both markers are visible —
    // this filters out false EE.log triggers and handles slow screen transitions.
    const MAX_ATTEMPTS: u32 = 6;
    const RETRY_MS: u64 = 350;

    let mut text = String::new();
    let mut full_text_for_fallback = String::new();
    let mut panel_for_weapon = String::new();
    let mut confirmed = false;

    for attempt in 0..MAX_ATTEMPTS {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(RETRY_MS)).await;
        }

        // One PrintWindow capture; two OCR passes from the same pixels:
        //   • Full width (0–100%) for validation markers ("INVENTORY/MODS" + "FITS IN")
        //   • Card column only (20–65%) for stat parsing — excludes the right panel whose
        //     "FITS IN" / weapon label text can interfere with reading the card's bottom stats.
        let attempt_result = tokio::task::spawn_blocking(move || {
            let px = ocr::capture_warframe_pixels().map_err(|e| {
                DiagError::new(
                    Source::Riven,
                    Kind::NotFound,
                    "Riven OCR failed: the Warframe window could not be captured",
                )
                .with("attempt", attempt + 1)
                .caused_by_text(e)
                .log()
            })?;
            let (pixels, w, h) = px;
            let frame = hexdesk_capture::Frame::new(pixels.clone(), w, h);
            if crate::captures::areas() {
                crate::captures::save_areas(
                    "riven",
                    &frame,
                    &[
                        hexdesk_capture::Rect::new(0.0, 1.0, 0.0, 0.82),
                        hexdesk_capture::Rect::new(0.20, 0.65, 0.28, 0.82),
                        hexdesk_capture::Rect::new(0.73, 1.0, 0.30, 0.95),
                    ],
                );
            }
            let full_text =
                ocr::ocr_pixels_rect(&pixels, w, h, 0.0, 1.0, 0.0, 0.82).unwrap_or_default();
            let card_text =
                ocr::ocr_pixels_rect(&pixels, w, h, 0.20, 0.65, 0.28, 0.82).unwrap_or_default();
            let panel_text =
                ocr::ocr_pixels_rect_raw(&pixels, w, h, 0.73, 1.0, 0.30, 0.95).unwrap_or_default();
            let testing_read = serde_json::json!({
                "full": &full_text,
                "card": &card_text,
                "weaponPanel": &panel_text,
            });
            crate::testing::save_json(
                visit,
                hexdesk_overlays::Overlay::Riven,
                &frame.to_bmp(),
                &serde_json::to_vec_pretty(&testing_read).unwrap_or_default(),
            );
            Ok::<_, DiagError>((full_text, panel_text, card_text))
        })
        .await
        .map_err(|e| {
            DiagError::new(
                Source::Riven,
                Kind::Internal,
                "Riven OCR failed: its worker task stopped",
            )
            .caused_by(&e)
            .log()
        })??;

        let (full_text, panel_text, card_text) = attempt_result;
        let lower = full_text.to_lowercase();
        let has_header = lower.contains("inventory") || lower.contains("mods");
        let has_fits_in =
            riven::says_fits_in(&lower) || riven::says_fits_in(&panel_text.to_lowercase());

        // Count stat lines in card_text — 5+ means comparison mode (two cards visible).
        // In comparison mode the "FITS IN" panel shifts and may not OCR correctly.
        // Accept header-only confirmation when we already see enough stat lines.
        let stat_count = card_text
            .lines()
            .filter(|l| {
                let t = l.trim();
                t.starts_with('+') || t.starts_with('-')
            })
            .count();
        let comparison_likely = stat_count >= 5;
        debug!(
            riven,
            attempt = attempt + 1,
            header = has_header,
            fits_in = has_fits_in,
            stat_lines = stat_count,
            "Riven OCR attempt"
        );

        if (has_header && has_fits_in) || (has_header && comparison_likely) {
            text = card_text;
            full_text_for_fallback = full_text;
            panel_for_weapon = panel_text;
            confirmed = true;
            break;
        }
        text = card_text;
        full_text_for_fallback = full_text;
        panel_for_weapon = panel_text;
    }

    if !confirmed {
        info!(
            riven,
            attempts = MAX_ATTEMPTS,
            "Riven screen markers not seen in any attempt, using the last read"
        );
    }

    let is_comparison = riven::is_comparison(&text);

    // On the comparison screen both cards are read from one more capture:
    // the card area split in half, left the roll before, right the new one.
    let (left_text, right_text) = if is_comparison {
        let cols = tokio::task::spawn_blocking(move || {
            match ocr::capture_warframe_pixels() {
                Ok((px, w, h)) => {
                    // Wider y range to catch element-icon stat lines near card bottom
                    let left =
                        ocr::ocr_pixels_rect(&px, w, h, 0.18, 0.44, 0.25, 0.84).unwrap_or_default();
                    let right =
                        ocr::ocr_pixels_rect(&px, w, h, 0.44, 0.68, 0.25, 0.84).unwrap_or_default();
                    (left, right)
                }
                Err(e) => {
                    let _ = DiagError::new(
                        Source::Riven,
                        Kind::NotFound,
                        "Riven comparison columns not read: the Warframe window could not be captured",
                    )
                    .caused_by_text(&e)
                    .log();
                    (String::new(), String::new())
                }
            }
        })
        .await
        .map_err(|e| {
            DiagError::new(Source::Riven, Kind::Internal, "Riven OCR failed: its worker task stopped")
                .caused_by(&e)
                .log()
        })?;
        cols
    } else {
        (String::new(), String::new())
    };

    let card = {
        let db = database();
        riven::read_riven_card(
            &riven::RivenTexts {
                card: &text,
                full: &full_text_for_fallback,
                panel: &panel_for_weapon,
                left: &left_text,
                right: &right_text,
            },
            &|name| db.entries().contains_key(name),
        )
    };
    info!(
        riven,
        weapon = %card.weapon,
        positives = card.positives.len(),
        negatives = card.negatives.len(),
        comparison = card.is_comparison,
        markers_seen = confirmed,
        elapsed_ms = started.elapsed().as_millis() as u64,
        "Riven read"
    );
    let stats = |stats: &[riven::RivenStat]| -> Vec<serde_json::Value> {
        stats
            .iter()
            .map(
                |s| serde_json::json!({ "name": s.name, "value": s.value, "positive": s.positive }),
            )
            .collect()
    };
    Ok(serde_json::json!({
        "weapon": card.weapon,
        "positives": card.positives,
        "negatives": card.negatives,
        "rolled_stats": stats(&card.rolled_stats),
        "is_comparison": card.is_comparison,
        "original_rolled_stats": stats(&card.original_stats),
        "raw": card.raw,
    }))
}

// ── Saved rivens commands ─────────────────────────────────────────────────────

#[tauri::command]
pub(crate) fn save_riven_roll(
    state: tauri::State<'_, AppState>,
    weapon: String,
    label: String,
    stats_json: String,
    verdict: String,
    score: f64,
) -> Result<String, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    let count = crate::db::count_saved_rivens(&conn).unwrap_or(0);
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
    let riven = crate::db::SavedRiven {
        id: id.clone(),
        weapon,
        label,
        stats_json,
        verdict,
        score,
        saved_at,
    };
    crate::db::save_riven(&conn, &riven).map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub(crate) fn get_saved_riven_rolls(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<crate::db::SavedRiven>, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    crate::db::get_saved_rivens(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn delete_saved_riven_roll(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    crate::db::delete_saved_riven(&conn, &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn rename_saved_riven_roll(
    state: tauri::State<'_, AppState>,
    id: String,
    label: String,
) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    crate::db::rename_saved_riven(&conn, &id, &label).map_err(|e| e.to_string())
}

/// Every weapon in the Riven database, sorted.
#[tauri::command]
pub(crate) fn get_riven_weapons() -> Vec<String> {
    database().weapons()
}

/// Fetches the Riven database now; returns its weapon count. A fetch that
/// misses a tab keeps the current database and fails.
#[tauri::command]
pub(crate) async fn reload_riven_database(app: tauri::AppHandle) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || refresh(&app))
        .await
        .map_err(|e| e.to_string())?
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
    let database = database();
    let entry = database.get(&weapon)?;
    Some(hexdesk_rivens::analyze(entry, &positives, &negatives))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(dir: &Path, gids: &[u64]) {
        std::fs::create_dir_all(dir).unwrap();
        let by_id: HashMap<String, String> = gids
            .iter()
            .map(|gid| {
                let csv = std::fs::read_to_string(format!(
                    "{}/tests/fixtures/baseline/rivens/tab-{gid}.csv",
                    env!("CARGO_MANIFEST_DIR")
                ))
                .unwrap();
                (gid.to_string(), csv)
            })
            .collect();
        std::fs::write(dir.join(STORED_FILE), serde_json::to_vec(&by_id).unwrap()).unwrap();
    }

    /// One test, because both cases publish to the one database.
    #[test]
    fn a_start_publishes_only_a_complete_stored_database() {
        let incomplete = std::env::temp_dir().join("hexdesk-riven-db-incomplete");
        stored(&incomplete, &hexdesk_rivens::api::TABS[..4]);
        load_stored(&incomplete);
        assert!(database().is_empty());

        let complete = std::env::temp_dir().join("hexdesk-riven-db-complete");
        stored(&complete, hexdesk_rivens::api::TABS);
        load_stored(&complete);
        assert!(!database().is_empty());

        load_stored(&incomplete);
        assert!(
            !database().is_empty(),
            "an incomplete file keeps the database"
        );

        let _ = std::fs::remove_dir_all(&incomplete);
        let _ = std::fs::remove_dir_all(&complete);
    }
}
