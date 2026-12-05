//! An item's market as the item window shows it: the order book from
//! `/v2/orders/item/{slug}`, the price history from
//! `/v1/items/{slug}/statistics`, the 48-hour median and the price the
//! order form starts at. Both answers are read under a trust policy.
//!
//! Both come from the approved origin `api.warframe.market` with the size
//! limit and redirect rules of [`crate::api::source_policies`]. Here the
//! bodies are checked:
//!
//! - The order book must have a `data` list of at most [`MAX_BOOK_ORDERS`]
//!   entries, or it is refused. An entry needs a type, platinum and quantity
//!   in bounds and a player name that is safe in a whisper; one that fails is
//!   left out and its reason returned.
//! - The history must have a `90days` list of at most [`MAX_HISTORY_POINTS`]
//!   points, or it is refused. A point needs a short timestamp and a median
//!   and volume in bounds; one that fails is left out.
//!
//! The caller logs what was left out. A refused history leaves the book
//! usable: the window then has no chart and no median.

use std::fmt;

use serde::Serialize;
use serde_json::Value;

use crate::orders::{MAX_PLATINUM, MAX_QUANTITY, MAX_RANK};

/// How many orders of each side the window shows.
pub const ORDERS_SHOWN: usize = 15;
/// The most orders a book may list. The busiest items list a few thousand.
pub const MAX_BOOK_ORDERS: usize = 20_000;
/// The most history points an answer may hold: 90 days for each rank of a
/// mod.
pub const MAX_HISTORY_POINTS: usize = 2_000;
/// The largest daily volume a point may report.
const MAX_VOLUME: f64 = 10_000_000.0;
/// The lowest and highest reputation accepted.
const REPUTATION: std::ops::RangeInclusive<i64> = -1_000_000..=1_000_000;
/// The longest player name accepted.
const MAX_NAME_CHARS: usize = 40;
/// The longest timestamp accepted; RFC 3339 needs about 30.
const MAX_TIME_CHARS: usize = 40;

/// Another player's order on the item.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicOrder {
    pub platinum: u32,
    pub quantity: u32,
    pub rank: Option<u32>,
    pub user: Trader,
}

/// The player behind an order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trader {
    pub ingame_name: String,
    pub reputation: i64,
    /// "ingame", "online" or "offline".
    pub status: &'static str,
}

/// The orders of an item, best first, at most [`ORDERS_SHOWN`] a side.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Book {
    pub sell: Vec<PublicOrder>,
    pub buy: Vec<PublicOrder>,
    /// Why entries were left out.
    #[serde(skip)]
    pub rejected: Vec<String>,
}

/// One day of closed trades.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatPoint {
    pub datetime: String,
    pub median: f64,
    pub volume: f64,
}

/// The price history of an item, oldest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    pub points: Vec<StatPoint>,
    /// Why points were left out.
    pub rejected: Vec<String>,
}

/// The price the order form starts at, per side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Prefill {
    pub sell: u32,
    pub buy: u32,
}

/// Everything the item window shows of the market.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemMarket {
    pub sell: Vec<PublicOrder>,
    pub buy: Vec<PublicOrder>,
    /// Daily points of the last 90 days, for the chart; empty without
    /// history.
    pub history: Vec<StatPoint>,
    pub median_48h: Option<f64>,
    pub prefill: Prefill,
}

impl ItemMarket {
    /// The window's market from a book and, when it could be read, a
    /// history.
    pub fn new(book: Book, history: Vec<StatPoint>) -> ItemMarket {
        let median = median_48h(&history);
        let prefill = Prefill {
            sell: prefill(&book.sell, median),
            buy: prefill(&book.buy, median),
        };
        ItemMarket {
            sell: book.sell,
            buy: book.buy,
            history,
            median_48h: median,
            prefill,
        }
    }
}

/// Why a whole answer is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookError {
    /// It has no list where one belongs.
    NoList,
    /// It lists more entries than allowed.
    TooMany { count: usize, max: usize },
}

impl fmt::Display for BookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BookError::NoList => write!(f, "the answer has no list"),
            BookError::TooMany { count, max } => {
                write!(f, "the answer lists {count} entries, more than {max}")
            }
        }
    }
}

/// The 48-hour median: the second-to-last daily point, as warframe.market
/// shows it.
pub fn median_48h(history: &[StatPoint]) -> Option<f64> {
    history.len().checked_sub(2).map(|i| history[i].median)
}

/// The price the form starts at: the best order on that side, else the
/// 48-hour median, in whole platinum.
pub fn prefill(side: &[PublicOrder], median: Option<f64>) -> u32 {
    side.first()
        .map(|o| o.platinum)
        .or_else(|| median.map(|m| m.round() as u32))
        .unwrap_or(0)
}

/// The book of an item-orders answer: in-game sellers before online ones
/// before offline ones, then the cheapest sell and the richest buy. With
/// `rank` only orders for that rank are kept.
pub fn read_book(answer: &Value, rank: Option<u32>) -> Result<Book, BookError> {
    let list = answer["data"].as_array().ok_or(BookError::NoList)?;
    if list.len() > MAX_BOOK_ORDERS {
        return Err(BookError::TooMany {
            count: list.len(),
            max: MAX_BOOK_ORDERS,
        });
    }
    let mut book = Book::default();
    let mut sell = Vec::new();
    let mut buy = Vec::new();
    for (index, entry) in list.iter().enumerate() {
        match read_order(entry) {
            Ok((is_sell, order)) => {
                if rank.is_some_and(|r| order.rank != Some(r)) {
                    continue;
                }
                if is_sell {
                    sell.push(order);
                } else {
                    buy.push(order);
                }
            }
            Err(reason) => book.rejected.push(format!("order {index}: {reason}")),
        }
    }
    sell.sort_by(|a, b| {
        status_rank(a)
            .cmp(&status_rank(b))
            .then(a.platinum.cmp(&b.platinum))
    });
    buy.sort_by(|a, b| {
        status_rank(a)
            .cmp(&status_rank(b))
            .then(b.platinum.cmp(&a.platinum))
    });
    sell.truncate(ORDERS_SHOWN);
    buy.truncate(ORDERS_SHOWN);
    book.sell = sell;
    book.buy = buy;
    Ok(book)
}

/// The history of a statistics answer.
pub fn read_history(answer: &Value) -> Result<History, BookError> {
    let list = answer["payload"]["statistics_closed"]["90days"]
        .as_array()
        .ok_or(BookError::NoList)?;
    if list.len() > MAX_HISTORY_POINTS {
        return Err(BookError::TooMany {
            count: list.len(),
            max: MAX_HISTORY_POINTS,
        });
    }
    let mut history = History::default();
    for (index, point) in list.iter().enumerate() {
        match read_point(point) {
            Ok(point) => history.points.push(point),
            Err(reason) => history.rejected.push(format!("point {index}: {reason}")),
        }
    }
    Ok(history)
}

fn status_rank(order: &PublicOrder) -> u8 {
    match order.user.status {
        "ingame" => 0,
        "online" => 1,
        _ => 2,
    }
}

/// An order and whether it sells, or why it is left out.
fn read_order(entry: &Value) -> Result<(bool, PublicOrder), String> {
    let is_sell = match entry["type"].as_str() {
        Some("sell") => true,
        Some("buy") => false,
        _ => return Err("type is not sell or buy".to_string()),
    };
    let whole = |key: &str, min: u64, max: u64| {
        entry[key]
            .as_u64()
            .filter(|n| (min..=max).contains(n))
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| format!("{key} is not a whole number from {min} to {max}"))
    };
    let platinum = whole("platinum", 1, MAX_PLATINUM)?;
    let quantity = whole("quantity", 1, MAX_QUANTITY)?;
    let rank = match &entry["rank"] {
        Value::Null => None,
        _ => Some(whole("rank", 0, MAX_RANK)?),
    };
    let user = &entry["user"];
    let name = user["ingameName"]
        .as_str()
        .filter(|name| is_player_name(name))
        .ok_or("user.ingameName is not a player name")?;
    let reputation = match &user["reputation"] {
        Value::Null => 0,
        value => value
            .as_i64()
            .filter(|r| REPUTATION.contains(r))
            .ok_or("user.reputation is not a whole number in bounds")?,
    };
    let status = match user["status"].as_str() {
        Some("ingame") => "ingame",
        Some("online") => "online",
        _ => "offline",
    };
    Ok((
        is_sell,
        PublicOrder {
            platinum,
            quantity,
            rank,
            user: Trader {
                ingame_name: name.to_string(),
                reputation,
                status,
            },
        },
    ))
}

/// A name that is safe in a `/w name` whisper and in the log: letters,
/// digits, `_`, `-` and `.`.
fn is_player_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn read_point(point: &Value) -> Result<StatPoint, String> {
    let datetime = point["datetime"]
        .as_str()
        .filter(|t| {
            !t.is_empty()
                && t.len() <= MAX_TIME_CHARS
                && t.chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '-' | ':' | '.' | '+' | 'T' | 'Z'))
        })
        .ok_or("datetime is not a timestamp")?;
    let number = |key: &str, max: f64| {
        point[key]
            .as_f64()
            .filter(|n| n.is_finite() && (0.0..=max).contains(n))
            .ok_or_else(|| format!("{key} is not a number from 0 to {max}"))
    };
    Ok(StatPoint {
        datetime: datetime.to_string(),
        median: number("median", MAX_PLATINUM as f64)?,
        volume: number("volume", MAX_VOLUME)?,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn order(kind: &str, platinum: u64, status: &str, rank: Option<u64>) -> Value {
        let mut order = json!({ "type": kind, "platinum": platinum, "quantity": 1,
                                "user": { "ingameName": "Tenno_1", "reputation": 4, "status": status } });
        if let Some(rank) = rank {
            order["rank"] = json!(rank);
        }
        order
    }

    fn point(day: u32, median: f64) -> Value {
        json!({ "datetime": format!("2026-10-{day:02}T00:00:00.000+00:00"), "median": median, "volume": 12 })
    }

    fn platinum(side: &[PublicOrder]) -> Vec<u32> {
        side.iter().map(|o| o.platinum).collect()
    }

    #[test]
    fn orders_come_in_game_first_cheapest_sell_and_richest_buy() {
        let answer = json!({ "data": [
            order("sell", 10, "offline", Some(0)),
            order("sell", 20, "ingame", Some(0)),
            order("sell", 15, "ingame", Some(0)),
            order("buy", 5, "online", Some(0)),
            order("buy", 8, "online", Some(0)),
            order("buy", 9, "online", Some(10)),
        ]});
        let book = read_book(&answer, None).expect("the book is accepted");
        assert_eq!(platinum(&book.sell), vec![15, 20, 10]);
        assert_eq!(platinum(&book.buy), vec![9, 8, 5]);
        let rank_ten = read_book(&answer, Some(10)).expect("the book is accepted");
        assert_eq!((rank_ten.sell.len(), platinum(&rank_ten.buy)), (0, vec![9]));
    }

    #[test]
    fn each_side_keeps_the_best_fifteen() {
        let answer = json!({ "data": (1..=40).map(|p| order("sell", p, "online", None)).collect::<Vec<_>>() });
        let book = read_book(&answer, None).expect("the book is accepted");
        assert_eq!(book.sell.len(), ORDERS_SHOWN);
        assert_eq!(book.sell[0].platinum, 1);
    }

    #[test]
    fn malformed_orders_are_left_out_with_their_reason() {
        let with_user = |name: Value, reputation: Value| {
            let mut entry = order("sell", 10, "online", None);
            entry["user"]["ingameName"] = name;
            entry["user"]["reputation"] = reputation;
            entry
        };
        let mut unknown_status = order("buy", 7, "busy", None);
        unknown_status["user"]
            .as_object_mut()
            .map(|u| u.remove("reputation"));
        let answer = json!({ "data": [
            order("trade", 10, "online", None),
            order("sell", 0, "online", None),
            order("sell", 10, "online", Some(99)),
            with_user(json!("Tenno /w Someone else"), json!(1)),
            with_user(json!(""), json!(1)),
            with_user(json!("Tenno"), json!("lots")),
            unknown_status,
        ]});
        let book = read_book(&answer, None).expect("the book is accepted");
        assert_eq!(
            book.rejected,
            vec![
                "order 0: type is not sell or buy",
                "order 1: platinum is not a whole number from 1 to 1000000",
                "order 2: rank is not a whole number from 0 to 60",
                "order 3: user.ingameName is not a player name",
                "order 4: user.ingameName is not a player name",
                "order 5: user.reputation is not a whole number in bounds",
            ]
        );
        assert_eq!(book.buy[0].user.status, "offline");
        assert_eq!(book.buy[0].user.reputation, 0);
    }

    #[test]
    fn a_book_or_history_without_a_list_or_too_long_is_refused() {
        assert_eq!(
            read_book(&json!({ "error": "x" }), None),
            Err(BookError::NoList)
        );
        let many = vec![order("sell", 1, "online", None); MAX_BOOK_ORDERS + 1];
        assert!(matches!(
            read_book(&json!({ "data": many }), None),
            Err(BookError::TooMany { .. })
        ));
        assert_eq!(
            read_history(&json!({ "payload": {} })),
            Err(BookError::NoList)
        );
        let points = vec![point(1, 10.0); MAX_HISTORY_POINTS + 1];
        let answer = json!({ "payload": { "statistics_closed": { "90days": points } } });
        assert!(matches!(
            read_history(&answer),
            Err(BookError::TooMany { .. })
        ));
    }

    #[test]
    fn malformed_history_points_are_left_out() {
        let answer = json!({ "payload": { "statistics_closed": { "90days": [
            point(1, 10.0),
            json!({ "datetime": "<script>", "median": 10, "volume": 1 }),
            json!({ "datetime": "2026-10-03T00:00:00Z", "median": -4, "volume": 1 }),
            json!({ "datetime": "2026-10-04T00:00:00Z", "median": 9, "volume": "many" }),
            point(5, 12.5),
        ]}}});
        let history = read_history(&answer).expect("the history is accepted");
        assert_eq!(history.points.len(), 2);
        assert_eq!(
            history.rejected,
            vec![
                "point 1: datetime is not a timestamp",
                "point 2: median is not a number from 0 to 1000000",
                "point 3: volume is not a number from 0 to 10000000",
            ]
        );
    }

    #[test]
    fn the_form_starts_at_the_best_order_else_the_48h_median() {
        let history: Vec<StatPoint> = [10.0, 12.6, 14.0]
            .iter()
            .enumerate()
            .map(|(day, &median)| StatPoint {
                datetime: format!("day {day}"),
                median,
                volume: 1.0,
            })
            .collect();
        assert_eq!(median_48h(&history), Some(12.6));
        assert_eq!(median_48h(&history[..1]), None);
        let answer = json!({ "data": [order("sell", 20, "ingame", None)] });
        let market = ItemMarket::new(read_book(&answer, None).expect("accepted"), history);
        assert_eq!(market.prefill, Prefill { sell: 20, buy: 13 });
        let bare = ItemMarket::new(Book::default(), Vec::new());
        assert_eq!(
            (bare.median_48h, bare.prefill),
            (None, Prefill { sell: 0, buy: 0 })
        );
    }

    #[test]
    fn the_window_gets_camel_case_fields() {
        let market = ItemMarket::new(Book::default(), Vec::new());
        let json = serde_json::to_value(&market).expect("it serializes");
        assert!(json.get("median48h").is_some());
        assert_eq!(json["prefill"], json!({ "sell": 0, "buy": 0 }));
    }
}
