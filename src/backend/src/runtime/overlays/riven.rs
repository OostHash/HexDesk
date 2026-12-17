//! The riven check: reading the riven card on screen and rating the roll
//! for the riven overlay, and how the runtime shows, rechecks and closes it.

use hexdesk_diag::{debug, info, DiagError, Kind, Source};
use hexdesk_overlays::read::riven;
use hexdesk_overlays::tracker::CloseReason;
use hexdesk_overlays::{Overlay, Screen, Signal, VisitId};
use serde_json::{json, Value};
use tauri::Emitter;
use tracing::{Instrument, Span};

use super::{close_reason, now, send, status, Input, Runtime};
use crate::app::events;
use crate::windows::overlays as window;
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
            crate::runtime::captures::samples::save_json(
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
        positives = card.rolled_stats.iter().filter(|s| s.positive).count(),
        negatives = card.rolled_stats.iter().filter(|s| !s.positive).count(),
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
                    let analysis = analyse(&card, "rolled_stats");
                    let original = analyse(&card, "original_rolled_stats");
                    result(&card, analysis, original, roll)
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

/// The roll in `card[stats]` rated against the recommendations for the weapon;
/// None when the card has no such roll or the weapon is not in the riven
/// database.
fn analyse(card: &Value, stats: &str) -> Option<hexdesk_rivens::RivenAnalysis> {
    let stats = card[stats].as_array().filter(|stats| !stats.is_empty())?;
    let names = |positive: bool| -> Vec<String> {
        stats
            .iter()
            .filter(|stat| stat["positive"].as_bool().unwrap_or(true) == positive)
            .filter_map(|stat| stat["name"].as_str().map(str::to_string))
            .collect()
    };
    let weapon = card["weapon"].as_str().unwrap_or_default();
    crate::runtime::rivens::analyze(weapon, &names(true), &names(false))
}

/// Each stat of `stats` (a card's rolled or original stats) with its class
/// for the weapon, from the analysis of that roll.
fn judged(stats: &Value, analysis: Option<&hexdesk_rivens::RivenAnalysis>) -> Vec<Value> {
    let Some(stats) = stats.as_array() else {
        return Vec::new();
    };
    stats
        .iter()
        .map(|stat| {
            let name = stat["name"].as_str().unwrap_or_default();
            let positive = stat["positive"].as_bool().unwrap_or(true);
            let mut stat = stat.clone();
            stat["class"] = json!(hexdesk_rivens::stat_class(analysis, name, positive));
            stat
        })
        .collect()
}

/// The view of a card that was read: what `src/frontend/src/domain/rivenOverlay.ts`
/// calls a result. Each stat carries its class for the weapon, the
/// alternatives come best fit first, and a reroll is compared with the
/// original roll, which has an analysis of its own.
fn result(
    card: &Value,
    mut analysis: Option<hexdesk_rivens::RivenAnalysis>,
    original_analysis: Option<hexdesk_rivens::RivenAnalysis>,
    roll: u32,
) -> Value {
    if let Some(analysis) = analysis.as_mut() {
        hexdesk_rivens::rank_alternatives(&mut analysis.alternatives);
    }
    let analysis = analysis.as_ref();
    let original_analysis = original_analysis.as_ref();
    let rolled = judged(&card["rolled_stats"], analysis);
    let original = judged(&card["original_rolled_stats"], original_analysis);
    let is_comparison = card["is_comparison"].as_bool().unwrap_or(false);
    let comparison = analysis
        .zip(original_analysis)
        .filter(|_| is_comparison)
        .map(|(rolled, original)| hexdesk_rivens::compare_rolls(rolled, original));
    json!({
        "kind": "result",
        "preview": false,
        "rollCount": roll,
        "analysis": analysis,
        "weapon": card["weapon"].as_str().unwrap_or_default(),
        "rolledStats": rolled,
        "originalStats": original,
        "isComparison": is_comparison,
        "comparison": comparison,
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
        "comparison": null,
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

impl Runtime {
    /// Whether the riven overlay of `visit` is on screen.
    pub(super) fn riven_showing(&self, visit: VisitId) -> bool {
        self.tracker
            .current()
            .is_some_and(|v| v.id == visit && v.hidden_at.is_none())
            && self.tracker.overlay_on(Overlay::Riven)
    }

    /// Shows the riven window with "scanning" and starts the next check.
    pub(super) fn check_riven(&mut self, visit: VisitId) {
        let span = self.op(visit);
        let _guard = span.enter();
        if let Err(reason) = window::show_riven(&self.app) {
            let _ = hexdesk_diag::DiagError::new(
                hexdesk_diag::Source::Riven,
                hexdesk_diag::Kind::Internal,
                "Riven overlay could not be shown",
            )
            .with("visit", visit)
            .with("reason", reason)
            .log();
            return;
        }
        self.riven_rolls += 1;
        let roll = self.riven_rolls;
        self.send_riven_view(visit, scanning(roll));
        hexdesk_diag::info!(riven, visit, roll, "Riven check started");
        status(&self.app, "Reading riven…");
        check(visit, roll, span.clone());
    }

    pub(super) fn send_riven_view(&mut self, visit: VisitId, mut view: serde_json::Value) {
        view["view"] = serde_json::json!(self.track_view(Overlay::Riven, visit));
        let _ = self.app.emit(events::RIVEN_VIEW, view);
    }

    pub(super) fn riven_ready(&mut self, visit: VisitId, view: serde_json::Value) {
        let _guard = self.op(visit).entered();
        if !self.riven_showing(visit) {
            hexdesk_diag::info!(
                riven,
                visit,
                "Riven check dropped: the visit ended or its overlay was hidden"
            );
            return;
        }
        let read = describe(&view);
        self.send_riven_view(visit, view);
        hexdesk_diag::info!(riven, visit, read = %read, "Riven overlay shown");
        status(&self.app, "Riven overlay shown");
    }

    /// A check the player asked for: a new roll on the riven screen that is
    /// up, or the riven screen entered as if the overlay key read its title.
    pub(super) fn riven_check(&mut self) {
        match self.tracker.current().copied() {
            Some(visit) if visit.screen == Screen::Riven && self.riven_showing(visit.id) => {
                self.check_riven(visit.id);
            }
            _ if !self.tracker.overlay_on(Overlay::Riven) => {
                hexdesk_diag::info!(
                    riven,
                    "Riven check not run: the riven overlay is turned off"
                );
            }
            _ => self.handle(Input::Signals(vec![Signal::title(
                now(),
                Some(Screen::Riven),
            )])),
        }
    }

    pub(super) fn close_riven(&mut self, visit: VisitId, reason: CloseReason) {
        let _guard = self.op(visit).entered();
        let reason = close_reason(reason);
        self.shown.remove(&Overlay::Riven);
        let _ = self.app.emit(events::RIVEN_VIEW, serde_json::Value::Null);
        match window::release(&self.app, window::RIVEN) {
            Ok(()) => {
                hexdesk_diag::info!(riven, visit, reason, "Riven overlay hidden");
                status(&self.app, "Riven overlay hidden");
            }
            Err(why) => {
                let _ = hexdesk_diag::DiagError::new(
                    hexdesk_diag::Source::Riven,
                    hexdesk_diag::Kind::Internal,
                    "Riven overlay could not be hidden",
                )
                .with("visit", visit)
                .with("reason", why)
                .log();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_card_becomes_a_result_view() {
        let card = json!({
            "weapon": "Tenora Prime",
            "rolled_stats": [{ "name": "Critical Chance", "value": "+120%", "positive": true }],
            "is_comparison": false,
            "original_rolled_stats": [],
            "raw": "TENORA PRIME",
        });
        let view = result(&card, None, None, 3);
        assert_eq!(view["kind"], "result");
        assert_eq!(view["rollCount"], 3);
        assert_eq!(view["weapon"], "Tenora Prime");
        assert_eq!(view["rolledStats"][0]["value"], "+120%");
        assert_eq!(view["rolledStats"][0]["class"], "neutral", "no analysis");
        assert_eq!(view["analysis"], Value::Null);
        assert_eq!(view["comparison"], Value::Null);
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
    fn a_card_without_weapon_or_stats_is_not_analysed() {
        let stats = json!([{ "name": "Critical Chance", "positive": true }]);
        assert!(analyse(
            &json!({ "weapon": "", "rolled_stats": stats }),
            "rolled_stats"
        )
        .is_none());
        let no_stats = json!({ "weapon": "soma", "rolled_stats": [] });
        assert!(analyse(&no_stats, "rolled_stats").is_none());
    }

    /// Each roll has its own analysis, for the classes and the comparison.
    #[test]
    fn a_reroll_is_rated_like_the_original_roll() {
        let csv = std::fs::read_to_string(format!(
            "{}/tests/fixtures/baseline/rivens/tab-0.csv",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let weapons = hexdesk_rivens::parse_tab(&csv);
        let rate = |negative: &str| {
            let positives = ["Critical Damage".to_string(), "Multishot".to_string()];
            let negatives = [negative.to_string()];
            hexdesk_rivens::analyze(&weapons["acceltra"], &positives, &negatives)
        };
        let stats = |negative: &str| {
            json!([
                { "name": "Critical Damage", "value": "+90%", "positive": true },
                { "name": "Multishot", "value": "+80%", "positive": true },
                { "name": negative, "value": "-30%", "positive": false },
            ])
        };
        let card = json!({
            "weapon": "acceltra",
            "rolled_stats": stats("Zoom"),
            "is_comparison": true,
            "original_rolled_stats": stats("Fire Rate"),
            "raw": "",
        });
        let view = result(&card, Some(rate("Zoom")), Some(rate("Fire Rate")), 2);
        assert_eq!(view["rolledStats"][2]["class"], "safe");
        assert_eq!(view["originalStats"][2]["class"], "harmful");
        assert_eq!(view["comparison"]["verdict"], "better");
        assert_eq!(view["comparison"]["rolled"]["level"], "good");
        assert_eq!(view["comparison"]["original"]["level"], "mediocre");
    }
}
