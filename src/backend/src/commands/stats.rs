//! Statistics commands: the inventory change log, the trade report, tracked
//! items and their snapshots.

use tauri::State;

use crate::app::state::AppState;
use hexdesk_persist::{QuantityChange, TrackedItem};

#[tauri::command]
pub(crate) fn get_change_log(
    state: State<AppState>,
    limit: i64,
) -> Result<Vec<QuantityChange>, String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    let ignored_paths: std::collections::HashSet<&str> = state
        .catalogue
        .corrections
        .iter()
        .filter(|(_, correction)| correction.category.as_deref() == Some("Ignored"))
        .map(|(path, _)| path.as_str())
        .collect();
    let catalogue = state.catalogue.current();
    let known: std::collections::HashSet<&str> = catalogue
        .items
        .iter()
        .map(|item| item.unique_name.as_str())
        .collect();
    let export_names = crate::runtime::export_names::items();
    database
        .quantity_changes(limit)
        .map(|changes| {
            changes
                .into_iter()
                .filter(|change| !ignored_paths.contains(change.unique_name.as_str()))
                .map(|mut change| {
                    // The logged name is what the scan knew then. An item the
                    // catalogue does not know yet takes the export's name,
                    // also in entries logged before the export had it.
                    let export_name = export_names
                        .as_deref()
                        .filter(|_| !known.contains(change.unique_name.as_str()))
                        .and_then(|names| names.get(&change.unique_name));
                    if let Some(item) = export_name {
                        change.item_name = item.name.clone();
                    }
                    change
                })
                .collect()
        })
        .map_err(|e| e.to_string())
}

// ─── Tracked items / snapshots ───────────────────────────────────────────────

#[tauri::command]
pub(crate) fn get_tracked_items(state: State<AppState>) -> Result<Vec<TrackedItem>, String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    database.tracked_items().map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn add_tracked_item(
    state: State<AppState>,
    unique_name: String,
    display_name: String,
) -> Result<(), String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    database
        .add_tracked_item(&unique_name, &display_name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn remove_tracked_item(
    state: State<AppState>,
    unique_name: String,
) -> Result<(), String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    database
        .remove_tracked_item(&unique_name)
        .map_err(|e| e.to_string())
}

/// Every item that changed within the window the `recentWindow` setting
/// chooses, with its net change and when it last changed. Items the
/// corrections ignore are left out.
#[tauri::command]
pub(crate) fn get_recent_changes(
    state: State<AppState>,
) -> Result<std::collections::HashMap<String, hexdesk_player::RecentChange>, String> {
    let settings = state.settings.snapshot();
    let window = hexdesk_player::RecentWindow::from_setting(
        settings
            .get("recentWindow")
            .and_then(serde_json::Value::as_str),
    );
    let now = crate::app::clock::now_unix() as i64;
    let since = window.since(now, crate::app::clock::app_started() as i64);
    let changes = {
        let database = state.database.lock().map_err(|e| e.to_string())?;
        database
            .quantity_changes_since(since)
            .map_err(|e| e.to_string())?
    };
    let ignored: std::collections::HashSet<&str> = state
        .catalogue
        .corrections
        .iter()
        .filter(|(_, correction)| correction.category.as_deref() == Some("Ignored"))
        .map(|(path, _)| path.as_str())
        .collect();
    let logged: Vec<hexdesk_player::LoggedChange> = changes
        .into_iter()
        .filter(|c| !ignored.contains(c.unique_name.as_str()))
        .map(|c| hexdesk_player::LoggedChange {
            unique_name: c.unique_name,
            delta: c.delta,
            timestamp: c.timestamp,
            rank: c.rank,
        })
        .collect();
    Ok(hexdesk_player::recent_changes(&logged, since))
}

/// The trade report of the last `days` days, or of every trade.
#[tauri::command]
pub(crate) fn get_trade_report(
    state: State<AppState>,
    days: Option<u32>,
) -> Result<hexdesk_data::TradeReport, String> {
    let trades = {
        let database = state.database.lock().map_err(|e| e.to_string())?;
        database.trades().map_err(|e| e.to_string())?
    };
    let records: Vec<hexdesk_data::TradeRecord> = trades
        .into_iter()
        .map(|t| hexdesk_data::TradeRecord {
            at: t
                .timestamp
                .parse::<jiff::Timestamp>()
                .map_or(0, |at| at.as_millisecond()),
            id: t.id,
            timestamp: t.timestamp,
            with_player: t.with_player,
            direction: t.direction,
            item_name: t.item_name,
            quantity: t.quantity,
            platinum: t.platinum,
            session_id: t.session_id,
            trade_type: t.trade_type,
        })
        .collect();
    let since = days.map(|days| crate::app::clock::now_millis() - i64::from(days) * 86_400_000);
    Ok(hexdesk_data::trade_report(&records, since))
}

/// A tracked item's daily quantities of the last `days` days, or all of
/// them, with their figures.
#[tauri::command]
pub(crate) fn get_snapshot_report(
    state: State<AppState>,
    unique_name: String,
    days: Option<u32>,
) -> Result<hexdesk_data::SnapshotReport, String> {
    let database = state.database.lock().map_err(|e| e.to_string())?;
    let points = database
        .snapshots(&unique_name, days)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|p| hexdesk_data::Snapshot {
            date: p.date,
            quantity: p.quantity,
            change: p.change,
        })
        .collect();
    Ok(hexdesk_data::snapshot_report(points))
}
