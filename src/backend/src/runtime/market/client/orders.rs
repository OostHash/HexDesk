//! Orders and Riven auctions on warframe.market.

use hexdesk_diag::{DiagError, Kind, Source};
use std::time::{Duration, Instant};

use hexdesk_market::book::{self, ItemMarket, StatPoint};
use hexdesk_market::orders::{self, MyOrder, OrderDetails};
use hexdesk_market::{api, parse, ItemOptions, MarketIndex};
use tracing::warn;

use super::http::{fail, send, unreadable, ReadBody};
use super::{Wfm, WfmRivenAttribute};

/// How long an item's price history is kept before it is fetched again.
const HISTORY_KEPT: Duration = Duration::from_secs(5 * 60);
/// How many items' histories are kept at most.
const HISTORY_ITEMS: usize = 64;

/// Logs how many entries of an answer were left out, with the first reason;
/// one broken answer should not fill the log.
fn log_left_out(slug: &str, what: &str, rejected: &[String]) {
    if let Some(first) = rejected.first() {
        warn!(slug, count = rejected.len(), first = %first, "warframe.market {what} entries left out");
    }
}

/// Why an auction could not be switched to another type.
pub struct SwitchFailed {
    pub error: DiagError,
    /// The old listing is closed.
    pub closed: bool,
    /// The answer for the old listing made again.
    pub restored: Option<serde_json::Value>,
}

impl From<DiagError> for SwitchFailed {
    fn from(error: DiagError) -> SwitchFailed {
        SwitchFailed {
            error,
            closed: false,
            restored: None,
        }
    }
}

impl Wfm {
    // ── Orders ────────────────────────────────────────────────────────────────

    /// An item's market for the item window: its order book (only `rank`
    /// when set), price history, 48-hour median and the prices the order
    /// form starts at, read under the trust policy in
    /// `src/backend/crates/market/src/book.rs`. The book must load; without
    /// a history the window has no chart and the form starts at the best
    /// order. What was left out is logged.
    pub fn item_market(&self, url_name: &str, rank: Option<u32>) -> Result<ItemMarket, DiagError> {
        let auth = self.auth_opt();
        let json: serde_json::Value = send(&api::item_orders(url_name, auth.as_deref()))
            .map_err(fail("Item orders could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;
        let book = book::read_book(&json, rank).map_err(|error| {
            DiagError::new(
                Source::Market,
                Kind::Parse,
                "Item orders could not be loaded: warframe.market sent an answer HexDesk does not accept",
            )
            .caused_by_text(error)
            .log()
        })?;
        log_left_out(url_name, "order", &book.rejected);
        Ok(ItemMarket::new(
            book,
            self.history(url_name, auth.as_deref()),
        ))
    }

    /// The price history of an item, kept for [`HISTORY_KEPT`] so changing
    /// the rank does not fetch it again; empty when it cannot be read.
    fn history(&self, url_name: &str, auth: Option<&str>) -> Vec<StatPoint> {
        if let Some((at, points)) = self.history_cache().get(url_name) {
            if at.elapsed() < HISTORY_KEPT {
                return points.clone();
            }
        }
        let read = send(&api::statistics(url_name, auth))
            .map_err(fail("Item statistics could not be loaded"))
            .and_then(|response| {
                response
                    .into_json::<serde_json::Value>()
                    .map_err(unreadable)
            })
            .and_then(|json| {
                book::read_history(&json).map_err(|error| {
                    warn!(slug = url_name, %error, "warframe.market statistics refused");
                    DiagError::new(Source::Market, Kind::Parse, "Item statistics were refused")
                })
            });
        let Ok(history) = read else {
            return Vec::new();
        };
        log_left_out(url_name, "history point", &history.rejected);
        let mut cache = self.history_cache();
        if cache.len() >= HISTORY_ITEMS {
            cache.retain(|_, (at, _)| at.elapsed() < HISTORY_KEPT);
            if cache.len() >= HISTORY_ITEMS {
                cache.clear();
            }
        }
        cache.insert(
            url_name.to_string(),
            (Instant::now(), history.points.clone()),
        );
        history.points
    }

    /// The id of an item and what an order for it has to name.
    pub fn item_options(&self, url_name: &str) -> Result<ItemOptions, DiagError> {
        let auth = self.auth_opt().unwrap_or_default();
        let json: serde_json::Value = self
            .call(api::item_info(url_name, &auth))
            .map_err(fail("Item info could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;
        ItemOptions::read(&json["data"]).ok_or_else(|| {
            DiagError::new(
                Source::Market,
                Kind::Parse,
                "Item info could not be loaded: warframe.market sent no item",
            )
            .with("slug", url_name)
            .log()
        })
    }

    /// The player's own buy and sell orders, named by `index`, under the
    /// trust policy in `src/backend/crates/market/src/orders.rs`. Entries
    /// left out and items the index does not know are logged; an answer
    /// that is refused as a whole fails the call.
    pub fn my_orders(&self, index: &MarketIndex) -> Result<Vec<MyOrder>, DiagError> {
        let auth = self.auth()?;
        let json: serde_json::Value = self
            .call(api::my_orders(&auth))
            .map_err(fail("Your orders could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;
        let read = orders::my_orders(&json, index).map_err(|error| {
            DiagError::new(
                Source::Market,
                Kind::Parse,
                "Your orders could not be loaded: warframe.market sent an answer HexDesk does not accept",
            )
            .caused_by_text(error)
            .log()
        })?;
        for rejected in &read.rejected {
            warn!(
                index = rejected.index,
                order_id = rejected.id.as_deref().unwrap_or("none"),
                reason = %rejected.reason,
                "warframe.market order left out"
            );
        }
        if !read.unknown_items.is_empty() {
            warn!(
                item_ids = ?read.unknown_items,
                "warframe.market orders name items the market item list does not know"
            );
        }
        Ok(read.orders)
    }

    /// Create a buy or sell order, with the details its item needs.
    pub fn create_order(
        &self,
        item_id: &str,
        order_type: &str,
        platinum: u32,
        quantity: u32,
        visible: bool,
        details: &OrderDetails,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth()?;
        self.call(api::create_order(
            &auth, item_id, order_type, platinum, quantity, visible, details,
        ))
        .map_err(fail("Order could not be created"))?
        .into_json::<serde_json::Value>()
        .map_err(unreadable)
        .map(|j| j["data"].clone())
    }

    /// Update an order's price, quantity, or visibility.
    pub fn update_order(
        &self,
        order_id: &str,
        platinum: u32,
        quantity: u32,
        visible: bool,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth()?;
        self.call(api::update_order(
            &auth, order_id, platinum, quantity, visible,
        ))
        .map_err(fail("Order could not be updated"))?
        .into_json::<serde_json::Value>()
        .map_err(unreadable)
        .map(|j| j["data"].clone())
    }

    /// Delete an order.
    pub fn delete_order(&self, order_id: &str) -> Result<(), DiagError> {
        let auth = self.auth()?;
        self.call(api::delete_order(&auth, order_id))
            .map_err(fail("Order could not be deleted"))?;
        Ok(())
    }

    /// Record a sale or purchase against an order. WFM decrements the quantity
    /// and removes a fully completed order while retaining transaction history.
    pub fn close_order(
        &self,
        order_id: &str,
        quantity: u32,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth()?;
        self.call(api::close_order(&auth, order_id, quantity))
            .map_err(fail("Order could not be closed"))?
            .into_json::<serde_json::Value>()
            .map_err(unreadable)
            .map(|json| json["data"].clone())
    }

    // ── Riven auctions (v1) ───────────────────────────────────────────────────

    /// Post a revealed riven as an auction. Returns the full response JSON; the
    /// caller extracts the new auction id for its own bookkeeping.
    #[allow(clippy::too_many_arguments)]
    pub fn create_riven_auction(
        &self,
        weapon_url_name: &str,
        riven_name: &str,
        mastery_level: u32,
        mod_rank: u8,
        re_rolls: u32,
        polarity: &str,
        attributes: &[WfmRivenAttribute],
        starting_price: u32,
        buyout_price: Option<u32>,
        minimal_reputation: u32,
        note: &str,
        visible: bool,
        is_direct_sell: bool,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.v1_auth()?;
        let listing = api::RivenListing {
            weapon_url_name,
            riven_name,
            mastery_level,
            mod_rank,
            re_rolls,
            polarity,
            attributes,
        };
        let terms = api::AuctionTerms {
            starting_price,
            buyout_price,
            minimal_reputation,
            note,
            visible,
            is_direct_sell,
        };
        self.call(api::create_riven_auction(&auth, &listing, &terms))
            .map_err(fail("Riven auction could not be created"))?
            .into_json()
            .map_err(unreadable)
    }

    /// Switch an auction between Auction and Direct Sale by close-and-recreate
    /// (WFM's update endpoint won't change is_direct_sell). Fetches the full
    /// entry first so attributes and polarity carry over. Returns the new
    /// auction JSON; the caller already holds the now-closed id it passed in.
    /// When the new listing cannot be made, the old one is made again.
    pub fn switch_riven_type(
        &self,
        auction_id: &str,
        new_is_direct_sell: bool,
        starting_price: u32,
        buyout_price: Option<u32>,
        visible: bool,
    ) -> Result<serde_json::Value, SwitchFailed> {
        let auth = self.v1_auth()?;
        let entry: serde_json::Value = self
            .call(api::auction_entry(&auth, auction_id))
            .map_err(fail("Riven auction could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;
        // Without the riven itself there is nothing to list again.
        if !entry["payload"]["auction"]["item"].is_object() {
            return Err(DiagError::new(
                Source::Market,
                Kind::Parse,
                "Riven auction could not be loaded: warframe.market sent no riven",
            )
            .log()
            .into());
        }
        self.call(api::close_auction(&auth, auction_id))
            .map_err(fail("Riven auction could not be deleted"))?;
        let created = self
            .call(api::recreate_riven_auction(
                &auth,
                &entry,
                starting_price,
                buyout_price,
                visible,
                new_is_direct_sell,
            ))
            .map_err(fail("Riven auction could not be created"));
        let error = match created {
            // The listing exists, whatever the answer says about it.
            Ok(response) => return Ok(response.into_json().unwrap_or_default()),
            Err(error) => error,
        };
        let restored = self
            .call(api::restore_riven_auction(&auth, &entry))
            .map_err(fail("The old riven auction could not be listed again"));
        let message = if restored.is_ok() {
            "The type could not be changed. The old listing is back: open it again to retry."
        } else {
            "The type could not be changed and the old listing is gone. Post the riven again from the Rivens screen."
        };
        Err(SwitchFailed {
            error: DiagError::new(Source::Market, Kind::Unavailable, message)
                .caused_by_text(error.message()),
            closed: true,
            restored: restored
                .ok()
                .map(|response| response.into_json().unwrap_or_default()),
        })
    }

    /// Close (delete) a riven auction.
    pub fn delete_auction(&self, auction_id: &str) -> Result<(), DiagError> {
        let auth = self.v1_auth()?;
        self.call(api::close_auction(&auth, auction_id))
            .map_err(fail("Riven auction could not be deleted"))?;
        Ok(())
    }

    /// Update an auction's starting price, buyout price, and visibility.
    /// `buyout_price = None` clears the buyout.
    pub fn update_auction(
        &self,
        auction_id: &str,
        starting_price: u32,
        buyout_price: Option<u32>,
        visible: bool,
    ) -> Result<(), DiagError> {
        let auth = self.v1_auth()?;
        self.call(api::update_auction(
            &auth,
            auction_id,
            starting_price,
            buyout_price,
            visible,
        ))
        .map_err(fail("Riven auction could not be updated"))?;
        Ok(())
    }

    /// Toggle an auction's visibility.
    pub fn set_auction_visible(&self, auction_id: &str, visible: bool) -> Result<(), DiagError> {
        let auth = self.v1_auth()?;
        self.call(api::set_auction_visible(&auth, auction_id, visible))
            .map_err(fail("Riven auction visibility could not be changed"))?;
        Ok(())
    }

    /// The current user's riven auctions: the visible ones from the profile,
    /// then each stored id the profile did not list (hidden auctions HexDesk
    /// created), skipping closed ones.
    pub fn my_riven_auctions(&self, stored_ids: &[String]) -> Result<serde_json::Value, DiagError> {
        let (v1_auth, username) =
            self.with_session(|s| (s.v1_auth_header(), s.username.clone()))?;
        let profile: serde_json::Value = self
            .call(api::profile_auctions(&v1_auth, &username))
            .map_err(fail("Your riven auctions could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;

        let mut auctions = parse::profile_auctions(&profile);
        let seen_ids: std::collections::HashSet<String> = auctions
            .iter()
            .filter_map(|a| a["id"].as_str().map(|s| s.to_string()))
            .collect();

        for id in stored_ids {
            if seen_ids.contains(id) {
                continue;
            }
            let entry: Option<serde_json::Value> = self
                .call(api::auction_entry(&v1_auth, id))
                .ok()
                .and_then(|r| r.into_json().ok());
            if let Some(auction) = entry.as_ref().and_then(parse::open_auction) {
                auctions.push(auction);
            }
        }
        Ok(serde_json::json!({ "payload": { "auctions": auctions } }))
    }
}
