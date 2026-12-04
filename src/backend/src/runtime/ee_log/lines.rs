//! What EE.log lines mean for the app: trades, the account and squad names,
//! session relics, rewards added to the inventory and warframe.market
//! whispers.

use std::sync::{Arc, Mutex};

use tauri::{Emitter, Manager};
use tracing::{info, warn};

use crate::app::events;
use crate::app::state::AppState;
use hexdesk_market::whisper;
use hexdesk_player::ee_log;

/// Detect an in-game trade offer dialog and its completion from EE.log text and
/// emit the trade event.
pub(crate) fn handle_trade(app: &tauri::AppHandle, buf: &str, trade_buffer: &mut String) {
    let (completed, trade) = ee_log::collect_trade_completion(buf, trade_buffer);
    if let Some(trade) = trade {
        info!(
            with_player = %trade.with_player,
            trade_type = %trade.trade_type,
            offered_items = trade.offered_items.len(),
            received_items = trade.received_items.len(),
            "trade completion detected"
        );
        let now = hexdesk_diag::time::now_utc();
        let session_id = now.strftime("%Y%m%dT%H%M%S%3f").to_string();
        let timestamp = hexdesk_diag::time::rfc3339(&now);
        log_trade(app, &trade, &session_id, &timestamp);
        if let Err(error) = app.emit(events::TRADE_COMPLETED, serde_json::json!({
            "sessionId":     session_id,
            "withPlayer":    trade.with_player,
            "tradeType":     trade.trade_type,
            "offeredItems":  trade.offered_items.iter().map(|(n, q)| serde_json::json!({"name": n, "qty": q})).collect::<Vec<_>>(),
            "offeredPlat":   trade.offered_plat,
            "receivedItems": trade.received_items.iter().map(|(n, q)| serde_json::json!({"name": n, "qty": q})).collect::<Vec<_>>(),
            "receivedPlat":  trade.received_plat,
            "timestamp":     timestamp,
        })) {
            warn!(%error, "failed to emit trade-completed event");
        }
        crate::runtime::market::sales::trade_finished(app, &trade);
    } else if completed {
        warn!("trade completion detected, but confirmation dialog could not be parsed");
    }
}

/// Writes a finished trade to the trade log, one row per item in the order
/// of the dialog, and tells every window. A row that fails is logged and the
/// rest are still written.
fn log_trade(
    app: &tauri::AppHandle,
    trade: &ee_log::TradeDialog,
    session_id: &str,
    timestamp: &str,
) {
    let state = app.state::<AppState>();
    let Ok(database) = state.database.lock() else {
        warn!("trade log: database lock poisoned, trade not logged");
        return;
    };
    let mut saved = 0;
    for row in ee_log::trade_rows(trade) {
        let entry = hexdesk_persist::Trade {
            id: 0,
            timestamp: timestamp.to_string(),
            with_player: trade.with_player.clone(),
            direction: row.direction.to_string(),
            item_name: row.item_name,
            item_url: String::new(),
            quantity: row.quantity,
            platinum: row.platinum,
            source: "in-game".to_string(),
            notes: String::new(),
            session_id: session_id.to_string(),
            trade_type: trade.trade_type.clone(),
        };
        match database.add_trade(&entry) {
            Ok(trade_id) => {
                saved += 1;
                info!(trade_id, session_id, direction = %entry.direction, item_name = %entry.item_name, "trade saved");
            }
            Err(error) => {
                warn!(%error, session_id, item_name = %entry.item_name, "trade log: row not saved")
            }
        }
    }
    drop(database);
    if saved > 0 {
        let _ = app.emit(events::TRADES_UPDATED, ());
    }
}

/// Extract the local player name from EE.log lines containing "Logged in NAME".
/// Adds the name to shared_squad_names (for OCR filtering) and
/// `AppState.inventory.account_name` (for UI display). Safe to call with a single line
/// or the full log contents.
fn parse_logged_in_name(text: &str, squad_names: &Arc<Mutex<Vec<String>>>, app: &tauri::AppHandle) {
    let Some(name) = ee_log::logged_in_name(text) else {
        return;
    };
    apply_logged_in_name(name, squad_names, app);
}

fn apply_logged_in_name(
    name: String,
    squad_names: &Arc<Mutex<Vec<String>>>,
    app: &tauri::AppHandle,
) {
    hexdesk_diag::redact::register_secret(&name);
    if let Ok(mut names) = squad_names.lock() {
        if !names.iter().any(|existing| existing == &name) {
            names.push(name.clone());
        }
    }
    if let Ok(mut local) = app.state::<AppState>().inventory.account_name.lock() {
        *local = Some(name.clone());
    }
    // Emit immediately so the header updates without waiting for the next scan tick.
    let _ = app.emit(events::PLAYER_NAME, &name);
}

/// Seed local-player and squad names from bounded reads of the existing EE.log.
pub(crate) fn seed_names(
    log_path: &std::path::Path,
    squad_names: &Arc<Mutex<Vec<String>>>,
    app: &tauri::AppHandle,
) {
    use std::io::{Read, Seek, SeekFrom};

    if let Ok(mut f) = std::fs::File::open(log_path) {
        let mut first = Vec::with_capacity(64 * 1024);
        let _ = (&mut f).take(64 * 1024).read_to_end(&mut first);
        if let Ok(text) = std::str::from_utf8(&first) {
            parse_logged_in_name(text, squad_names, app);
        }

        let file_len = f.seek(SeekFrom::End(0)).unwrap_or(0);
        let read_from = file_len.saturating_sub(1_048_576);
        let _ = f.seek(SeekFrom::Start(read_from));
        let mut buf = Vec::with_capacity(1_048_576);
        let _ = f.read_to_end(&mut buf);
        let start = if read_from > 0 {
            buf.iter().position(|&b| b == b'\n').map_or(0, |i| i + 1)
        } else {
            0
        };
        if let Ok(text) = std::str::from_utf8(&buf[start..]) {
            parse_logged_in_name(text, squad_names, app);
            apply_squad_names(text, squad_names);
        }
    }
}

/// Update the OCR name filter from newly appended EE.log lines.
pub(crate) fn collect_names(
    text: &str,
    squad_names: &Arc<Mutex<Vec<String>>>,
    app: &tauri::AppHandle,
) {
    apply_squad_names(text, squad_names);
    if let Some(name) = ee_log::logged_in_name(text) {
        apply_logged_in_name(name, squad_names, app);
    }
}

fn apply_squad_names(text: &str, squad_names: &Arc<Mutex<Vec<String>>>) {
    for name in ee_log::squad_names(text) {
        hexdesk_diag::redact::register_secret(&name);
        if let Ok(mut names) = squad_names.lock() {
            if !names.iter().any(|existing| existing == &name) {
                names.push(name);
            }
        }
    }
}

/// Catch up `session_relics` from EE.log history at thread startup, for when
/// HexDesk is launched mid-mission — the live tailer only reads forward from
/// the file's current end, so any relic loads that already happened this mission
/// (before HexDesk attached) would otherwise never enter the OCR prefilter.
///
/// Reads the last `BACKFILL_BYTES` of EE.log and only considers text after the
/// most recent dismiss marker in that window (mirroring the live clear-on-dismiss
/// behavior), so relics from an already-closed earlier cycle aren't seeded in.
pub(crate) fn seed_session_relics(log_path: &std::path::Path, session_relics: &mut Vec<String>) {
    use std::io::{Read, Seek, SeekFrom};
    const BACKFILL_BYTES: u64 = 4 * 1024 * 1024;

    let Ok(mut f) = std::fs::File::open(log_path) else {
        return;
    };
    let file_len = f.seek(SeekFrom::End(0)).unwrap_or(0);
    let read_from = file_len.saturating_sub(BACKFILL_BYTES);
    if f.seek(SeekFrom::Start(read_from)).is_err() {
        return;
    }
    let mut buf = Vec::with_capacity((file_len - read_from) as usize);
    if f.read_to_end(&mut buf).is_err() {
        return;
    }
    let Ok(text) = std::str::from_utf8(&buf) else {
        return;
    };

    // ASCII-only lowercasing keeps byte offsets aligned with `text` so the slice
    // below can't land mid-character (unlike `to_lowercase()`, which can change
    // byte length for some non-ASCII input such as accented player names).
    let lower = text.to_ascii_lowercase();
    let last_dismiss_pos = [
        "relic reward screen shut down",
        "closevoidprojectionrewardscreen",
        "matchingservice::endsession",
    ]
    .iter()
    .filter_map(|marker| lower.rfind(marker))
    .max();
    let scan_from = last_dismiss_pos.unwrap_or(0);
    hexdesk_overlays::ee_log::collect_session_relics(&text[scan_from..], session_relics);
}

/// Apply the local player's EE.log reward before the next memory scan completes.
pub(crate) fn apply_reward(app: &tauri::AppHandle, store_path: String) {
    let inv_path = hexdesk_model::ItemId::from_path(&store_path).to_string();
    let state: tauri::State<AppState> = app.state();
    let (old_qty, new_qty) = {
        let mut quantities = state
            .inventory
            .quantities
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let old = *quantities.get(&inv_path).unwrap_or(&0);
        let new = old + 1;
        quantities.insert(inv_path.clone(), new);
        (old, new)
    };
    state
        .inventory
        .reward_applied(&inv_path, 1, crate::runtime::overlays::now());
    let _ = app.emit(
        events::INVENTORY_REWARD,
        serde_json::json!({ "path": inv_path, "qty": new_qty }),
    );
    hexdesk_diag::info!(
        scanner,
        item = %inv_path,
        old_qty,
        new_qty,
        "Inventory updated from a relic reward in EE.log"
    );
}

/// Parse a warframe.market whisper from EE.log and emit it.
pub(crate) fn handle_whisper(app: &tauri::AppHandle, log_line: &str) {
    let parsed = whisper::whisper(log_line);
    app.state::<AppState>()
        .market
        .whispers
        .add(&parsed.from, parsed.item.clone());
    let _ = app.emit(
        events::WFM_WHISPER,
        serde_json::json!({
            "from": parsed.from,
            "message": log_line.trim(),
            "item": parsed.item,
            "price": parsed.price,
            "timestamp": jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string(),
        }),
    );
}
