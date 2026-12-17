//! Every warframe.market request and WebSocket message, as values the app
//! sends.
//!
//! Requests that act for the user take its Authorization header from
//! [`crate::Session`]: the v2 Bearer header for orders, the v1 `JWT` header
//! for auctions. Read requests take it as an option; they work without a
//! session but answer more with one.

use std::time::Duration;

use hexdesk_model::{Method, RateLimit, Request, SourcePolicy, MIB};
use serde_json::{json, Value};

use crate::orders::OrderDetails;
use crate::types::RivenAttribute;

/// The REST API.
pub const API_BASE: &str = "https://api.warframe.market";
/// The WebSocket that stays open while the user is logged in
/// ([`crate::socket`]).
pub const SOCKET_URL: &str = "wss://ws.warframe.market/socket";
/// The path prefix of the auction endpoints, which have their own rate limit.
pub const AUCTIONS_PATH: &str = "/v1/auctions";

/// The site's rate rules: at most 3 requests a second, and 10 a minute to the
/// auction endpoints.
pub fn rate_limits() -> Vec<RateLimit> {
    let host = API_BASE.trim_start_matches("https://").to_string();
    vec![
        RateLimit {
            host: host.clone(),
            path_prefix: None,
            count: 3,
            window: Duration::from_secs(1),
        },
        RateLimit {
            host,
            path_prefix: Some(AUCTIONS_PATH.to_string()),
            count: 10,
            window: Duration::from_secs(60),
        },
    ]
}

/// Where warframe.market requests may go and how much they may send. The
/// item list is the largest answer, a few megabytes; socket messages are
/// small ([`crate::socket::MAX_MESSAGE_BYTES`]). The HexDeskPricing bulk
/// prices come with them.
pub fn source_policies() -> Vec<SourcePolicy> {
    vec![
        SourcePolicy::new("warframe.market", "api.warframe.market", None, 16 * MIB),
        SourcePolicy::new(
            "warframe.market socket",
            "ws.warframe.market",
            Some("/socket"),
            crate::socket::MAX_MESSAGE_BYTES,
        ),
        crate::bulk::source_policy(),
    ]
}

fn url(path: &str) -> String {
    format!("{API_BASE}{path}")
}

/// The headers the API wants on a read: language and platform, and the
/// user's Authorization when there is a session.
fn read(path: &str, auth: Option<&str>) -> Request {
    let req = Request::get(url(path))
        .header("language", "en")
        .header("platform", "pc");
    match auth {
        Some(header) => req.header("Authorization", header),
        None => req,
    }
}

/// A request that acts for the user: its Authorization and the JSON headers
/// every such request carries, with `body` or an empty one.
fn act(method: Method, path: &str, auth: &str, body: Option<&Value>) -> Request {
    let request = match (method, body) {
        (Method::Get, _) => Request::get(url(path)),
        (Method::Delete, _) => Request {
            method: Method::Delete,
            ..Request::get(url(path))
        },
        (method, body) => Request {
            method,
            url: url(path),
            headers: Vec::new(),
            body: Some(body.map(|b| b.to_string().into_bytes()).unwrap_or_default()),
        },
    };
    request
        .header("Authorization", auth)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .header("language", "en")
        .header("platform", "pc")
}

// ── Account ──────────────────────────────────────────────────────────────────

/// `/v2/me` with an access token that may not be in a session yet.
pub fn me(access_token: &str) -> Request {
    read("/v2/me", Some(&format!("Bearer {access_token}")))
}

/// The v1 sign-in. The answer carries the token in a `JWT=` cookie.
pub fn sign_in(email: &str, password: &str) -> Request {
    Request::json(
        Method::Post,
        url("/v1/auth/signin"),
        json!({ "email": email, "password": password })
            .to_string()
            .into_bytes(),
    )
    .header("Authorization", "JWT")
}

/// A new access token for a stored refresh token.
pub fn refresh(refresh_token: &str, client_id: &str, device_id: &str) -> Request {
    Request::json(
        Method::Post,
        url("/auth/refresh"),
        json!({
            "grantType": "refresh_token",
            "clientId": client_id,
            "deviceId": device_id,
            "refreshToken": refresh_token,
        })
        .to_string()
        .into_bytes(),
    )
}

// ── Items and prices ────────────────────────────────────────────────────────

/// The full item list (v2; v1 `/items` answers 404).
pub fn items() -> Request {
    Request::get(url("/v2/items"))
}

/// The closed-trade statistics of an item: 48 hours and 90 days.
pub fn statistics(slug: &str, auth: Option<&str>) -> Request {
    read(&format!("/v1/items/{slug}/statistics"), auth)
}

/// The open orders of an item.
pub fn item_orders(slug: &str, auth: Option<&str>) -> Request {
    read(&format!("/v2/orders/item/{slug}"), auth)
}

/// The detail of an item, with the id an order needs.
pub fn item_info(slug: &str, auth: &str) -> Request {
    act(Method::Get, &format!("/v2/items/{slug}"), auth, None)
}

// ── Orders ──────────────────────────────────────────────────────────────────

/// The user's own buy and sell orders.
pub fn my_orders(auth: &str) -> Request {
    act(Method::Get, "/v2/orders/my", auth, None)
}

/// A new order. The API refuses one that leaves out a detail its item has.
pub fn create_order(
    auth: &str,
    item_id: &str,
    order_type: &str,
    platinum: u32,
    quantity: u32,
    visible: bool,
    details: &OrderDetails,
) -> Request {
    let mut body = json!({
        "itemId": item_id, "type": order_type, "platinum": platinum,
        "quantity": quantity, "visible": visible,
    });
    for (key, value) in [
        ("rank", json!(details.rank)),
        ("subtype", json!(details.subtype)),
        ("perTrade", json!(details.per_trade)),
        ("amberStars", json!(details.amber_stars)),
        ("cyanStars", json!(details.cyan_stars)),
    ] {
        // The API also refuses a detail the item does not have.
        if !value.is_null() {
            body[key] = value;
        }
    }
    act(Method::Post, "/v2/order", auth, Some(&body))
}

/// A new price, quantity or visibility for an order.
pub fn update_order(
    auth: &str,
    order_id: &str,
    platinum: u32,
    quantity: u32,
    visible: bool,
) -> Request {
    let body = json!({ "platinum": platinum, "quantity": quantity, "visible": visible });
    act(
        Method::Patch,
        &format!("/v2/order/{order_id}"),
        auth,
        Some(&body),
    )
}

pub fn delete_order(auth: &str, order_id: &str) -> Request {
    act(Method::Delete, &format!("/v2/order/{order_id}"), auth, None)
}

/// A sale or purchase against an order. The site lowers the quantity and
/// removes a completed order but keeps the transaction.
pub fn close_order(auth: &str, order_id: &str, quantity: u32) -> Request {
    act(
        Method::Post,
        &format!("/v2/order/{order_id}/close"),
        auth,
        Some(&json!({ "quantity": quantity })),
    )
}

// ── Riven auctions (v1) ─────────────────────────────────────────────────────

/// What a riven auction offers.
#[derive(Debug, Clone, PartialEq)]
pub struct RivenListing<'a> {
    pub weapon_url_name: &'a str,
    pub riven_name: &'a str,
    pub mastery_level: u32,
    pub mod_rank: u8,
    pub re_rolls: u32,
    pub polarity: &'a str,
    pub attributes: &'a [RivenAttribute],
}

/// How a riven auction is sold.
#[derive(Debug, Clone, PartialEq)]
pub struct AuctionTerms<'a> {
    pub starting_price: u32,
    /// `None`: no buyout.
    pub buyout_price: Option<u32>,
    pub minimal_reputation: u32,
    pub note: &'a str,
    pub visible: bool,
    pub is_direct_sell: bool,
}

/// The body of a new auction for `item` on `terms`. `buyout_price` is always
/// present: v1 wants it, null for none.
fn auction_body(item: Value, terms: &AuctionTerms<'_>) -> Value {
    json!({
        "item": item,
        "starting_price": terms.starting_price,
        "buyout_price": terms.buyout_price,
        "minimal_reputation": terms.minimal_reputation,
        "note": terms.note,
        "visible": terms.visible,
        "is_direct_sell": terms.is_direct_sell,
    })
}

/// A new riven auction.
pub fn create_riven_auction(
    auth: &str,
    listing: &RivenListing<'_>,
    terms: &AuctionTerms<'_>,
) -> Request {
    let attributes: Vec<Value> = listing
        .attributes
        .iter()
        .map(|a| json!({ "url_name": a.url_name, "positive": a.positive, "value": a.value }))
        .collect();
    let item = json!({
        "type": "riven",
        "weapon_url_name": listing.weapon_url_name,
        "name": listing.riven_name,
        "mastery_level": listing.mastery_level,
        "mod_rank": listing.mod_rank,
        "re_rolls": listing.re_rolls,
        "polarity": listing.polarity,
        "attributes": attributes,
    });
    act(
        Method::Post,
        "/v1/auctions/create",
        auth,
        Some(&auction_body(item, terms)),
    )
}

/// The same riven auction again on new terms, from the auction entry
/// [`auction_entry`] answered. The note and minimum reputation carry over.
pub fn recreate_riven_auction(
    auth: &str,
    entry: &Value,
    starting_price: u32,
    buyout_price: Option<u32>,
    visible: bool,
    is_direct_sell: bool,
) -> Request {
    let auction = &entry["payload"]["auction"];
    let item = &auction["item"];
    let item = json!({
        "type":            "riven",
        "weapon_url_name": item["weapon_url_name"],
        "name":            item["name"],
        "mastery_level":   item["mastery_level"],
        "mod_rank":        item["mod_rank"],
        "re_rolls":        item["re_rolls"],
        "polarity":        item["polarity"],
        "attributes":      item["attributes"],
    });
    let terms = AuctionTerms {
        starting_price,
        buyout_price,
        minimal_reputation: auction["minimal_reputation"].as_u64().unwrap_or(0) as u32,
        note: auction["note"].as_str().unwrap_or(""),
        visible,
        is_direct_sell,
    };
    act(
        Method::Post,
        "/v1/auctions/create",
        auth,
        Some(&auction_body(item, &terms)),
    )
}

/// The same riven auction again on the terms it had, from the auction entry
/// [`auction_entry`] answered.
pub fn restore_riven_auction(auth: &str, entry: &Value) -> Request {
    let auction = &entry["payload"]["auction"];
    let platinum = |key: &str| auction[key].as_u64().and_then(|p| u32::try_from(p).ok());
    recreate_riven_auction(
        auth,
        entry,
        platinum("starting_price").unwrap_or(1),
        platinum("buyout_price"),
        auction["visible"].as_bool().unwrap_or(false),
        auction["is_direct_sell"].as_bool().unwrap_or(false),
    )
}

/// One auction with every field.
pub fn auction_entry(auth: &str, auction_id: &str) -> Request {
    act(
        Method::Get,
        &format!("/v1/auctions/entry/{auction_id}"),
        auth,
        None,
    )
}

/// Closes (deletes) an auction.
pub fn close_auction(auth: &str, auction_id: &str) -> Request {
    act(
        Method::Put,
        &format!("/v1/auctions/entry/{auction_id}/close"),
        auth,
        None,
    )
}

/// New prices and visibility for an auction; `buyout_price: None` clears the
/// buyout.
pub fn update_auction(
    auth: &str,
    auction_id: &str,
    starting_price: u32,
    buyout_price: Option<u32>,
    visible: bool,
) -> Request {
    let body = json!({
        "starting_price": starting_price,
        "visible": visible,
        "buyout_price": buyout_price,
    });
    act(
        Method::Put,
        &format!("/v1/auctions/entry/{auction_id}"),
        auth,
        Some(&body),
    )
}

pub fn set_auction_visible(auth: &str, auction_id: &str, visible: bool) -> Request {
    act(
        Method::Put,
        &format!("/v1/auctions/entry/{auction_id}"),
        auth,
        Some(&json!({ "visible": visible })),
    )
}

/// The visible auctions of `username`.
pub fn profile_auctions(auth: &str, username: &str) -> Request {
    act(
        Method::Get,
        &format!("/v1/profile/{username}/auctions"),
        auth,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header<'a>(r: &'a Request, name: &str) -> Option<&'a str> {
        r.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn reads_carry_auth_only_with_a_session() {
        let anonymous = item_orders("ash_prime_set", None);
        assert_eq!(
            anonymous.url,
            "https://api.warframe.market/v2/orders/item/ash_prime_set"
        );
        assert_eq!(header(&anonymous, "Authorization"), None);
        assert_eq!(header(&anonymous, "platform"), Some("pc"));
        let signed = item_orders("ash_prime_set", Some("Bearer t"));
        assert_eq!(header(&signed, "Authorization"), Some("Bearer t"));
    }

    #[test]
    fn a_mod_order_carries_its_rank_and_an_auction_always_its_buyout() {
        let details = OrderDetails {
            rank: Some(3),
            ..OrderDetails::default()
        };
        let order = create_order("Bearer t", "id1", "sell", 20, 1, true, &details);
        let body: Value = serde_json::from_slice(order.body.as_deref().unwrap()).unwrap();
        assert_eq!(body["rank"], 3);
        for key in ["subtype", "perTrade", "amberStars", "cyanStars"] {
            assert!(body.get(key).is_none(), "{key}");
        }
        assert_eq!(order.method, Method::Post);

        let listing = RivenListing {
            weapon_url_name: "braton",
            riven_name: "Visi-acritis",
            mastery_level: 8,
            mod_rank: 0,
            re_rolls: 2,
            polarity: "madurai",
            attributes: &[],
        };
        let terms = AuctionTerms {
            starting_price: 50,
            buyout_price: None,
            minimal_reputation: 0,
            note: "",
            visible: true,
            is_direct_sell: true,
        };
        let auction = create_riven_auction("JWT j", &listing, &terms);
        let body: Value = serde_json::from_slice(auction.body.as_deref().unwrap()).unwrap();
        assert!(body.as_object().unwrap().contains_key("buyout_price"));
        assert_eq!(body["buyout_price"], Value::Null);
        assert!(auction.url.contains(AUCTIONS_PATH));
    }

    #[test]
    fn an_order_names_every_detail_it_has() {
        let details = OrderDetails {
            rank: None,
            subtype: Some("radiant".into()),
            per_trade: Some(6),
            amber_stars: Some(0),
            cyan_stars: Some(2),
        };
        let order = create_order("Bearer t", "id1", "sell", 20, 6, true, &details);
        let body: Value = serde_json::from_slice(order.body.as_deref().unwrap()).unwrap();
        assert_eq!(
            (&body["subtype"], &body["perTrade"]),
            (&json!("radiant"), &json!(6))
        );
        assert_eq!(
            (&body["amberStars"], &body["cyanStars"]),
            (&json!(0), &json!(2))
        );
        assert!(body.get("rank").is_none());
    }

    #[test]
    fn a_recreated_auction_keeps_the_item_note_and_reputation() {
        let entry = json!({ "payload": { "auction": {
            "note": "gl", "minimal_reputation": 5,
            "item": { "weapon_url_name": "braton", "name": "x", "polarity": "naramon" }
        }}});
        let request = recreate_riven_auction("JWT j", &entry, 40, Some(90), false, false);
        let body: Value = serde_json::from_slice(request.body.as_deref().unwrap()).unwrap();
        assert_eq!(body["note"], "gl");
        assert_eq!(body["minimal_reputation"], 5);
        assert_eq!(body["item"]["weapon_url_name"], "braton");
        assert_eq!(body["buyout_price"], 90);
    }

    #[test]
    fn a_restored_auction_has_the_terms_it_had() {
        let entry = json!({ "payload": { "auction": {
            "starting_price": 40, "buyout_price": 90, "visible": true, "is_direct_sell": false,
            "note": "gl", "minimal_reputation": 5,
            "item": { "weapon_url_name": "braton", "name": "x", "polarity": "naramon" }
        }}});
        let request = restore_riven_auction("JWT j", &entry);
        let body: Value = serde_json::from_slice(request.body.as_deref().unwrap()).unwrap();
        for key in [
            "starting_price",
            "buyout_price",
            "visible",
            "is_direct_sell",
            "note",
            "minimal_reputation",
        ] {
            assert_eq!(body[key], entry["payload"]["auction"][key], "{key}");
        }
        assert_eq!(body["item"]["weapon_url_name"], "braton");
    }

    #[test]
    fn every_market_url_has_a_source_policy() {
        let policies = source_policies();
        for url in [
            format!("{API_BASE}/v2/items"),
            format!("{API_BASE}{AUCTIONS_PATH}/create"),
            SOCKET_URL.to_string(),
            crate::bulk::items().url,
            crate::bulk::prices().url,
        ] {
            assert!(policies.iter().any(|p| p.covers(&url)), "{url}");
        }
    }
}
