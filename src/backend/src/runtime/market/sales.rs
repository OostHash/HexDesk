//! A finished in-game sale updates the player's warframe.market sell orders
//! (`src/backend/crates/market/src/sale.rs`), and an automatic change can be
//! undone.

use std::collections::VecDeque;
use std::sync::Mutex;

use hexdesk_diag::DiagError;
use hexdesk_market::sale::{self, OrderChange, RevertInfo};
use hexdesk_player::ee_log::TradeDialog;
use serde::Serialize;
use tauri::{Emitter, Manager};
use tracing::{info, warn};

use super::client::Wfm;
use crate::app::events;
use crate::app::state::AppState;

/// How many whispers are kept waiting for their trade.
const OPEN_WHISPERS: usize = 100;

/// A buy whisper that has not led to a trade yet.
#[derive(Debug, Clone)]
struct OpenWhisper {
    from: String,
    item: Option<String>,
}

/// Whispers waiting for their trade, oldest first.
#[derive(Debug, Default)]
pub(crate) struct OpenWhispers(Mutex<VecDeque<OpenWhisper>>);

impl OpenWhispers {
    /// Keeps a whisper until a trade with its sender finishes.
    pub(crate) fn add(&self, from: &str, item: Option<String>) {
        let mut list = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if list.len() == OPEN_WHISPERS {
            list.pop_front();
        }
        list.push_back(OpenWhisper {
            from: from.to_string(),
            item,
        });
    }

    /// The item of the oldest open whisper from `player`, which the trade
    /// with them answers; the whisper is no longer open after this.
    fn take(&self, player: &str) -> Option<Option<String>> {
        let mut list = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let index = list
            .iter()
            .position(|w| w.from.eq_ignore_ascii_case(player))?;
        list.remove(index).map(|w| w.item)
    }
}

/// One automatic change to a sell order, as the Trading tab lists it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ListingChange {
    id: String,
    timestamp: i64,
    /// "decreased" or "completed".
    action: &'static str,
    item_name: String,
    with_player: String,
    platinum: u32,
    old_qty: u32,
    new_qty: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    revert_info: Option<RevertInfo>,
}

/// The order changes of one sale.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ListingChanges {
    with_player: String,
    changes: Vec<ListingChange>,
}

/// Runs `call`, and once more after refreshing the session when
/// warframe.market answered 401.
fn with_refresh<T>(wfm: &Wfm, call: impl Fn() -> Result<T, DiagError>) -> Result<T, DiagError> {
    match call() {
        Err(error) if is_unauthorized(&error) => {
            wfm.refresh()?;
            call()
        }
        other => other,
    }
}

fn is_unauthorized(error: &DiagError) -> bool {
    error
        .fields()
        .iter()
        .any(|(key, value)| key == "status" && value == "401")
}

fn send(wfm: &Wfm, change: &OrderChange) -> Result<(), DiagError> {
    with_refresh(wfm, || match change {
        OrderChange::Close { order_id, quantity } => wfm.close_order(order_id, *quantity).map(drop),
        OrderChange::Update {
            order_id,
            platinum,
            quantity,
            visible,
        } => wfm
            .update_order(order_id, *platinum, *quantity, *visible)
            .map(drop),
        OrderChange::Delete { order_id } => wfm.delete_order(order_id),
        OrderChange::Create {
            item_id,
            platinum,
            quantity,
            visible,
            mod_rank,
        } => wfm
            .create_order(item_id, "sell", *platinum, *quantity, *visible, *mod_rank)
            .map(drop),
    })
}

/// A finished trade: the whisper it answers is no longer open, and a sale
/// updates the player's sell orders on warframe.market when they are logged
/// in. Runs on its own thread, as it waits on warframe.market.
pub(crate) fn trade_finished(app: &tauri::AppHandle, trade: &TradeDialog) {
    let state = app.state::<AppState>();
    let whispered = state.market.whispers.take(&trade.with_player).flatten();
    if trade.trade_type != "sale" {
        return;
    }
    if state.market.client.identity().is_none() {
        info!("sale finished while not logged in to warframe.market; orders left as they are");
        return;
    }
    let app = app.clone();
    let trade = trade.clone();
    std::thread::spawn(move || {
        if let Err(error) = update_orders(&app, &trade, whispered.as_deref()) {
            let _ = app.emit(events::WFM_LISTING_FAILED, error.message().to_string());
        }
    });
}

fn update_orders(
    app: &tauri::AppHandle,
    trade: &TradeDialog,
    whispered: Option<&str>,
) -> Result<(), DiagError> {
    let state = app.state::<AppState>();
    let wfm = &state.market.client;
    let record_sales = state
        .settings
        .snapshot()
        .get("wfmRecordSales")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let names = state.market.index().names_by_market_id();
    let orders = sale::my_orders(&with_refresh(wfm, || wfm.my_orders())?, &names);
    let sells: Vec<_> = orders.into_iter().filter(|o| o.sell).collect();
    let now = crate::app::clock::now_millis();
    let mut changes = Vec::new();
    let mut failed = None;
    for sale in sale::match_sale(&sells, whispered, &trade.offered_items) {
        let (change, left, revert_info) = sale::sale_change(&sale, record_sales);
        if let Err(error) = send(wfm, &change) {
            warn!(order_id = %sale.order.id, "sell order not updated after a sale");
            failed = Some(error);
            continue;
        }
        info!(order_id = %sale.order.id, old_qty = sale.order.quantity, new_qty = left, "sell order updated after a sale");
        changes.push(ListingChange {
            id: format!("{now}-{}", sale.order.id),
            timestamp: now,
            action: if left > 0 { "decreased" } else { "completed" },
            item_name: sale.item_name,
            with_player: trade.with_player.clone(),
            platinum: sale.order.platinum,
            old_qty: sale.order.quantity,
            new_qty: left,
            revert_info,
        });
    }
    if !changes.is_empty() {
        let payload = ListingChanges {
            with_player: trade.with_player.clone(),
            changes,
        };
        let _ = app.emit(events::WFM_LISTING_CHANGES, payload);
    }
    failed.map_or(Ok(()), Err)
}

/// Undoes an automatic order change: puts the quantity back, or makes the
/// deleted order again.
pub(crate) fn revert(wfm: &Wfm, revert_info: &RevertInfo) -> Result<(), DiagError> {
    send(wfm, &sale::revert_change(revert_info))
}

#[cfg(test)]
mod tests {
    use hexdesk_diag::{Kind, Source};

    use super::*;

    #[test]
    fn a_trade_answers_the_oldest_open_whisper_of_its_player() {
        let whispers = OpenWhispers::default();
        whispers.add("Buyer", Some("Lex Prime Set".into()));
        whispers.add("Other", None);
        whispers.add("buyer", Some("Serration".into()));
        assert_eq!(whispers.take("BUYER"), Some(Some("Lex Prime Set".into())));
        assert_eq!(whispers.take("Buyer"), Some(Some("Serration".into())));
        assert_eq!(whispers.take("Buyer"), None);
        assert_eq!(whispers.take("Other"), Some(None));
    }

    #[test]
    fn only_the_oldest_whispers_are_dropped_when_full() {
        let whispers = OpenWhispers::default();
        for i in 0..=OPEN_WHISPERS {
            whispers.add(&format!("P{i}"), None);
        }
        assert_eq!(whispers.take("P0"), None);
        assert_eq!(whispers.take(&format!("P{OPEN_WHISPERS}")), Some(None));
    }

    #[test]
    fn a_401_answer_asks_for_a_new_session() {
        let denied = DiagError::new(Source::Market, Kind::Denied, "Order could not be updated")
            .with("status", 401);
        let missing = DiagError::new(Source::Market, Kind::NotFound, "Order could not be updated")
            .with("status", 404);
        assert!(is_unauthorized(&denied));
        assert!(!is_unauthorized(&missing));
    }
}
