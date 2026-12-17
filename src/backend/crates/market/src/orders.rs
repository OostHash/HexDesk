//! The player's own orders, read from a warframe.market `/v2/orders/my`
//! answer under a trust policy.
//!
//! The answer comes from the approved origin `api.warframe.market` with the
//! size limit and redirect rules of [`crate::api::source_policies`]. Here the
//! body itself is checked: it must be JSON with a `data` list of at most
//! [`MAX_ORDERS`] entries, or the whole answer is refused and the caller
//! keeps showing nothing new. Each entry needs an id, an item id, a type,
//! platinum, quantity and visibility of the right type and within bounds;
//! an entry that fails is left out and returned with its reason, so the
//! caller can log it. The bounds are generous on purpose: they catch a
//! broken or hostile answer, not a price the player chose.
//!
//! An order names its item only by warframe.market id. Its name, slug and
//! whether it is a riven order come from [`MarketIndex`], which knows each
//! market item's game path; an item the index does not know is shown as
//! [`UNKNOWN_ITEM`] and is not a riven order.

use std::fmt;

use hexdesk_catalogue::rules::is_riven;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::MarketIndex;

/// The most orders an answer may list. warframe.market allows far fewer
/// active orders per account.
pub const MAX_ORDERS: usize = 2_000;
/// The highest platinum an order may ask.
pub const MAX_PLATINUM: u64 = 1_000_000;
/// The largest quantity an order may have.
pub const MAX_QUANTITY: u64 = 100_000;
/// The highest rank an order may name. Mods and arcanes stop far below it.
pub const MAX_RANK: u64 = 60;
/// The longest id accepted. warframe.market ids are 24 hexadecimal digits.
const MAX_ID_CHARS: usize = 64;

/// The most stars of one colour a sculpture may have. The game stops at four.
pub const MAX_STARS: u64 = 20;
/// The most copies one trade may hold. The game stops at six.
const MAX_PER_TRADE: u64 = 100;
/// The longest subtype accepted.
const MAX_SUBTYPE_CHARS: usize = 32;
/// The refinements a relic order can have, as warframe.market writes them.
const REFINEMENTS: [&str; 4] = ["intact", "exceptional", "flawless", "radiant"];

/// The name shown for an item the market index does not know.
pub const UNKNOWN_ITEM: &str = "Unknown item";

/// Whether an order sells or buys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Sell,
    Buy,
}

/// What an order says about its item besides the price and the quantity.
/// Which of these it has depends on the item ([`crate::ItemOptions`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OrderDetails {
    /// The rank of a mod or arcane.
    pub rank: Option<u32>,
    /// Such as "radiant" for a relic or "unrevealed" for a riven.
    pub subtype: Option<String>,
    /// How many copies one trade holds, for an item traded in bulk.
    pub per_trade: Option<u32>,
    /// The stars in an Ayatan sculpture.
    pub amber_stars: Option<u32>,
    pub cyan_stars: Option<u32>,
}

impl OrderDetails {
    /// A relic's refinement, one of [`REFINEMENTS`].
    pub fn refinement(&self) -> Option<&str> {
        self.subtype
            .as_deref()
            .filter(|subtype| REFINEMENTS.contains(subtype))
    }
}

/// One of the player's own orders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyOrder {
    pub id: String,
    /// warframe.market's item id.
    pub item_id: String,
    #[serde(rename = "type")]
    pub side: Side,
    pub platinum: u32,
    pub quantity: u32,
    #[serde(flatten)]
    pub details: OrderDetails,
    pub visible: bool,
    /// The item's name as the player would know it, or [`UNKNOWN_ITEM`].
    pub name: String,
    /// The item's warframe.market slug; `None` for an unknown item.
    pub slug: Option<String>,
    /// Whether the item is a riven mod, veiled or not.
    pub riven: bool,
}

/// An entry left out of the answer, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedOrder {
    /// Where the entry is in the list.
    pub index: usize,
    /// The entry's id, when it had a valid one.
    pub id: Option<String>,
    pub reason: String,
}

/// The orders an answer lists, and the entries left out of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MyOrders {
    pub orders: Vec<MyOrder>,
    pub rejected: Vec<RejectedOrder>,
    /// warframe.market item ids the market index does not know.
    pub unknown_items: Vec<String>,
}

/// Why a whole answer is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrdersError {
    /// It has no `data` list.
    NoList,
    /// It lists more than [`MAX_ORDERS`] entries.
    TooMany(usize),
}

impl fmt::Display for OrdersError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OrdersError::NoList => write!(f, "the answer has no list of orders"),
            OrdersError::TooMany(count) => {
                write!(f, "the answer lists {count} orders, more than {MAX_ORDERS}")
            }
        }
    }
}

/// The player's orders in a `/v2/orders/my` answer, named by `index`.
pub fn my_orders(answer: &Value, index: &MarketIndex) -> Result<MyOrders, OrdersError> {
    let list = answer["data"].as_array().ok_or(OrdersError::NoList)?;
    if list.len() > MAX_ORDERS {
        return Err(OrdersError::TooMany(list.len()));
    }
    let by_market_id = index.by_market_id();
    let mut result = MyOrders::default();
    for (position, entry) in list.iter().enumerate() {
        let read = match read_entry(entry) {
            Ok(read) => read,
            Err((id, reason)) => {
                result.rejected.push(RejectedOrder {
                    index: position,
                    id,
                    reason,
                });
                continue;
            }
        };
        let (name, slug, riven) = match by_market_id.get(read.item_id.as_str()) {
            Some((game_id, item)) => (
                item.name.clone(),
                Some(item.slug.clone()),
                is_riven(game_id.as_str()),
            ),
            None => {
                if !result.unknown_items.contains(&read.item_id) {
                    result.unknown_items.push(read.item_id.clone());
                }
                (UNKNOWN_ITEM.to_string(), None, false)
            }
        };
        result.orders.push(MyOrder {
            id: read.id,
            item_id: read.item_id,
            side: read.side,
            platinum: read.platinum,
            quantity: read.quantity,
            details: read.details,
            visible: read.visible,
            name,
            slug,
            riven,
        });
    }
    Ok(result)
}

/// An entry's fields once they passed the checks.
struct Entry {
    id: String,
    item_id: String,
    side: Side,
    platinum: u32,
    quantity: u32,
    details: OrderDetails,
    visible: bool,
}

/// The entry's fields, or its valid id (if any) and why it is left out.
fn read_entry(entry: &Value) -> Result<Entry, (Option<String>, String)> {
    let id = id_field(entry, "id").map_err(|reason| (None, reason))?;
    let fail = |reason: String| (Some(id.clone()), reason);
    let item_id = id_field(entry, "itemId").map_err(fail)?;
    let side = match entry["type"].as_str() {
        Some("sell") => Side::Sell,
        Some("buy") => Side::Buy,
        _ => return Err(fail("type is not sell or buy".to_string())),
    };
    let platinum = number(entry, "platinum", 1, MAX_PLATINUM).map_err(fail)?;
    let quantity = number(entry, "quantity", 1, MAX_QUANTITY).map_err(fail)?;
    let rank = match &entry["rank"] {
        Value::Null => None,
        _ => Some(number(entry, "rank", 0, MAX_RANK).map_err(fail)?),
    };
    let optional = |key: &str, max: u64| number(entry, key, 0, max).ok();
    let details = OrderDetails {
        rank,
        subtype: entry["subtype"]
            .as_str()
            .filter(|subtype| is_subtype(subtype))
            .map(str::to_string),
        per_trade: optional("perTrade", MAX_PER_TRADE),
        amber_stars: optional("amberStars", MAX_STARS),
        cyan_stars: optional("cyanStars", MAX_STARS),
    };
    let visible = entry["visible"]
        .as_bool()
        .ok_or_else(|| fail("visible is not true or false".to_string()))?;
    Ok(Entry {
        id,
        item_id,
        side,
        platinum,
        quantity,
        details,
        visible,
    })
}

/// Whether `text` is a warframe.market id: letters, digits, `-` and `_`, at
/// most [`MAX_ID_CHARS`] long. Nothing else may reach the log or a request.
pub(crate) fn is_market_id(text: &str) -> bool {
    is_word(text, MAX_ID_CHARS)
}

/// Whether `text` can be a subtype, such as "radiant".
pub(crate) fn is_subtype(text: &str) -> bool {
    is_word(text, MAX_SUBTYPE_CHARS)
}

fn is_word(text: &str, max: usize) -> bool {
    !text.is_empty()
        && text.len() <= max
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn id_field(entry: &Value, key: &str) -> Result<String, String> {
    let text = entry[key]
        .as_str()
        .ok_or_else(|| format!("{key} is missing or not text"))?;
    if is_market_id(text) {
        Ok(text.to_string())
    } else {
        Err(format!("{key} is not a warframe.market id"))
    }
}

/// A whole number from `min` to `max`.
fn number(entry: &Value, key: &str, min: u64, max: u64) -> Result<u32, String> {
    entry[key]
        .as_u64()
        .filter(|n| (min..=max).contains(n))
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| format!("{key} is not a whole number from {min} to {max}"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const RIFLE_RIVEN: &str = "/Lotus/Upgrades/Mods/Randomized/RawRifleRandomMod";

    fn index() -> MarketIndex {
        let item = |id: &str, slug: &str, name: &str, game_ref: &str, tags: &[&str]| {
            json!({ "id": id, "slug": slug, "gameRef": game_ref, "tags": tags,
                    "i18n": { "en": { "name": name } } })
        };
        MarketIndex::parse(&json!({ "data": [
            item("i-set", "nova_prime_set", "Nova Prime Set", "/Lotus/Powersuits/Nova/NovaPrime", &["set"]),
            item("i-serration", "serration", "Serration", "/Lotus/Upgrades/Mods/Rifle/WeaponDamageAmountMod", &["mod"]),
            item("i-riven", "rifle_riven_mod_(veiled)", "Rifle Riven Mod (Veiled)", RIFLE_RIVEN, &["mod"]),
        ]}))
        .expect("the index lists items")
    }

    fn order(id: &str, item_id: &str) -> Value {
        json!({ "id": id, "itemId": item_id, "type": "sell", "platinum": 20, "quantity": 2, "visible": true })
    }

    #[test]
    fn orders_are_named_and_marked_by_the_market_index() {
        let mut buy = order("b", "i-serration");
        buy["type"] = json!("buy");
        buy["rank"] = json!(10);
        buy["visible"] = json!(false);
        let answer = json!({ "data": [order("a", "i-set"), buy, order("c", "i-riven")] });
        let read = my_orders(&answer, &index()).expect("the answer is accepted");
        assert!(read.rejected.is_empty());
        let a = &read.orders[0];
        assert_eq!(
            (a.name.as_str(), a.slug.as_deref(), a.riven),
            ("Nova Prime Set", Some("nova_prime_set"), false)
        );
        assert_eq!(
            (a.side, a.platinum, a.quantity, a.details.rank, a.visible),
            (Side::Sell, 20, 2, None, true)
        );
        let b = &read.orders[1];
        assert_eq!(
            (b.side, b.details.rank, b.visible),
            (Side::Buy, Some(10), false)
        );
        let c = &read.orders[2];
        assert_eq!(
            (c.name.as_str(), c.riven),
            ("Rifle Riven Mod (Veiled)", true)
        );
    }

    #[test]
    fn only_a_relic_subtype_is_a_refinement() {
        let with_subtype = |id: &str, subtype: &str| {
            let mut entry = order(id, "i-set");
            entry["subtype"] = json!(subtype);
            entry
        };
        let answer = json!({ "data": [
            with_subtype("a", "radiant"), with_subtype("b", "revealed"), order("c", "i-set"),
        ]});
        let read = my_orders(&answer, &index()).expect("the answer is accepted");
        let refinements: Vec<_> = read.orders.iter().map(|o| o.details.refinement()).collect();
        assert_eq!(refinements, [Some("radiant"), None, None]);
    }

    #[test]
    fn an_order_keeps_what_sets_it_apart() {
        let mut sculpture = order("a", "i-set");
        sculpture["perTrade"] = json!(6);
        sculpture["amberStars"] = json!(0);
        sculpture["cyanStars"] = json!(2);
        sculpture["subtype"] = json!("<script>");
        let answer = json!({ "data": [sculpture] });
        let read = my_orders(&answer, &index()).expect("the answer is accepted");
        assert_eq!(
            read.orders[0].details,
            OrderDetails {
                per_trade: Some(6),
                amber_stars: Some(0),
                cyan_stars: Some(2),
                ..OrderDetails::default()
            }
        );
    }

    #[test]
    fn an_unknown_item_gets_a_fixed_name_and_is_reported_once() {
        let answer = json!({ "data": [order("a", "i-gone"), order("b", "i-gone")] });
        let read = my_orders(&answer, &index()).expect("the answer is accepted");
        assert_eq!(read.orders.len(), 2);
        assert!(read
            .orders
            .iter()
            .all(|o| o.name == UNKNOWN_ITEM && o.slug.is_none() && !o.riven));
        assert_eq!(read.unknown_items, vec!["i-gone".to_string()]);
    }

    #[test]
    fn malformed_entries_are_left_out_with_their_reason() {
        let with = |key: &str, value: Value| {
            let mut entry = order("x", "i-set");
            entry[key] = value;
            entry
        };
        let mut no_visible = order("v", "i-set");
        no_visible.as_object_mut().map(|o| o.remove("visible"));
        let answer = json!({ "data": [
            order("ok", "i-set"),
            json!({ "itemId": "i-set" }),
            with("id", json!("../../orders")),
            with("itemId", json!(7)),
            with("type", json!("trade")),
            with("platinum", json!(0)),
            with("platinum", json!("20")),
            with("quantity", json!(1_000_000)),
            with("rank", json!(-1)),
            with("platinum", json!(12.5)),
            no_visible,
            json!("not an order"),
        ]});
        let read = my_orders(&answer, &index()).expect("the answer is accepted");
        assert_eq!(read.orders.len(), 1);
        let reasons: Vec<_> = read
            .rejected
            .iter()
            .map(|r| (r.index, r.id.as_deref(), r.reason.as_str()))
            .collect();
        assert_eq!(
            reasons,
            vec![
                (1, None, "id is missing or not text"),
                (2, None, "id is not a warframe.market id"),
                (3, Some("x"), "itemId is missing or not text"),
                (4, Some("x"), "type is not sell or buy"),
                (
                    5,
                    Some("x"),
                    "platinum is not a whole number from 1 to 1000000"
                ),
                (
                    6,
                    Some("x"),
                    "platinum is not a whole number from 1 to 1000000"
                ),
                (
                    7,
                    Some("x"),
                    "quantity is not a whole number from 1 to 100000"
                ),
                (8, Some("x"), "rank is not a whole number from 0 to 60"),
                (
                    9,
                    Some("x"),
                    "platinum is not a whole number from 1 to 1000000"
                ),
                (10, Some("v"), "visible is not true or false"),
                (11, None, "id is missing or not text"),
            ]
        );
    }

    #[test]
    fn an_answer_without_a_list_or_with_too_many_entries_is_refused() {
        assert_eq!(
            my_orders(&json!({ "error": "x" }), &index()),
            Err(OrdersError::NoList)
        );
        assert_eq!(my_orders(&json!([]), &index()), Err(OrdersError::NoList));
        let many = vec![order("a", "i-set"); MAX_ORDERS + 1];
        assert_eq!(
            my_orders(&json!({ "data": many }), &index()),
            Err(OrdersError::TooMany(MAX_ORDERS + 1))
        );
        let empty = my_orders(&json!({ "data": [] }), &index()).expect("an empty list is fine");
        assert!(empty.orders.is_empty());
    }
}
