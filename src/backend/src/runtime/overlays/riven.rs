//! The riven check: reading the riven card on screen and rating the roll
//! for the riven overlay.

use hexdesk_diag::{debug, info, DiagError, Kind, Source};
use hexdesk_overlays::read::riven;
use hexdesk_overlays::VisitId;
use serde_json::{json, Value};
use tracing::{Instrument, Span};

use super::{send, Input};
use hexdesk_capture as ocr;

/// Reads the riven card on screen: the weapon, the rolled stats and, on the
/// comparison screen, the stats of the card before the reroll.
async fn read_riven_card(visit: VisitId) -> Result<serde_json::Value, DiagError> {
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
            if crate::runtime::captures::areas() {
                crate::runtime::captures::save_areas(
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
            crate::runtime::testing::save_json(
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
        let db = crate::runtime::rivens::database();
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

/// Reads the riven card in the background and sends [`Input::RivenReady`]
/// with the view for roll number `roll` of the visit.
pub(super) fn check(visit: VisitId, roll: u32, op: Span) {
    tauri::async_runtime::spawn(
        async move {
            let view = match read_riven_card(visit).await {
                Ok(card) => {
                    let analysis = analyse(&card);
                    result(&card, analysis, roll)
                }
                Err(error) => failed(&error.to_string(), roll),
            };
            send(Input::RivenReady { visit, view });
        }
        .instrument(op),
    );
}

/// The view while the card is read.
pub(super) fn scanning(roll: u32) -> Value {
    json!({ "kind": "scanning", "rollCount": roll })
}

/// The roll rated against the weapon's wanted and harmful stats, when the
/// card named a weapon or a positive stat; None when it did not or the
/// weapon is not in the riven database.
fn analyse(card: &Value) -> Option<Value> {
    let strings = |key: &str| -> Vec<String> {
        card[key]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let weapon = card["weapon"].as_str().unwrap_or_default().to_string();
    let positives = strings("positives");
    if weapon.is_empty() && positives.is_empty() {
        return None;
    }
    let analysis = crate::runtime::rivens::analyze(&weapon, &positives, &strings("negatives"))?;
    serde_json::to_value(analysis).ok()
}

/// The view of a card that was read: what `src/frontend/src/domain/rivenOverlay.ts`
/// calls a result.
fn result(card: &Value, analysis: Option<Value>, roll: u32) -> Value {
    json!({
        "kind": "result",
        "preview": false,
        "rollCount": roll,
        "analysis": analysis,
        "weapon": card["weapon"].as_str().unwrap_or_default(),
        "rolledStats": card.get("rolled_stats").cloned().unwrap_or_else(|| json!([])),
        "originalStats": card.get("original_rolled_stats").cloned().unwrap_or_else(|| json!([])),
        "isComparison": card["is_comparison"].as_bool().unwrap_or(false),
        "ocrRaw": card["raw"].as_str().unwrap_or_default(),
    })
}

/// The view when the card could not be read.
fn failed(error: &str, roll: u32) -> Value {
    json!({
        "kind": "result",
        "preview": false,
        "rollCount": roll,
        "analysis": null,
        "weapon": "",
        "rolledStats": [],
        "originalStats": [],
        "isComparison": false,
        "ocrRaw": format!("OCR ERROR: {error}"),
    })
}

/// One line for the log: the weapon and how many stats were read.
pub(super) fn describe(view: &Value) -> String {
    let weapon = view["weapon"].as_str().filter(|w| !w.is_empty());
    let stats = view["rolledStats"].as_array().map_or(0, Vec::len);
    match (weapon, view["ocrRaw"].as_str()) {
        (_, Some(raw)) if raw.starts_with("OCR ERROR") => raw.to_string(),
        (Some(weapon), _) => format!("{weapon}, {stats} stats"),
        (None, _) => format!("no weapon, {stats} stats"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_card_becomes_a_result_view() {
        let card = json!({
            "weapon": "Tenora Prime",
            "positives": ["Critical Chance"],
            "negatives": [],
            "rolled_stats": [{ "name": "Critical Chance", "value": "+120%", "positive": true }],
            "is_comparison": false,
            "original_rolled_stats": [],
            "raw": "TENORA PRIME",
        });
        let view = result(&card, None, 3);
        assert_eq!(view["kind"], "result");
        assert_eq!(view["rollCount"], 3);
        assert_eq!(view["weapon"], "Tenora Prime");
        assert_eq!(view["rolledStats"][0]["value"], "+120%");
        assert_eq!(view["analysis"], Value::Null);
        assert_eq!(describe(&view), "Tenora Prime, 1 stats");
    }

    #[test]
    fn a_failed_read_says_why() {
        let view = failed("the Warframe window could not be captured", 1);
        assert_eq!(
            describe(&view),
            "OCR ERROR: the Warframe window could not be captured"
        );
    }

    #[test]
    fn a_card_without_weapon_or_positives_is_not_analysed() {
        assert_eq!(analyse(&json!({ "weapon": "", "positives": [] })), None);
    }
}
