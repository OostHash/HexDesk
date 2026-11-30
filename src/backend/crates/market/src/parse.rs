//! Reading warframe.market answers.

use serde_json::{json, Value};

use crate::slug::sanitize_display_name;
use crate::types::WfmItem;

/// How many orders of each side [`orders_best_first`] keeps.
const ORDERS_SHOWN: usize = 15;

/// The items of a `/v2/items` answer; `None` when it has no data array.
pub fn items(json: &Value) -> Option<Vec<WfmItem>> {
    let items = json["data"]
        .as_array()?
        .iter()
        .filter_map(|v| {
            Some(WfmItem {
                id: v["id"].as_str().unwrap_or("").to_string(),
                item_name: sanitize_display_name(v["i18n"]["en"]["name"].as_str()?),
                url_name: v["slug"].as_str()?.to_string(),
            })
        })
        .collect();
    Some(items)
}

/// The prime sets in a `/v2/items` answer, as (name, slug).
pub fn prime_sets(json: &Value) -> Vec<(String, String)> {
    json["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let name = sanitize_display_name(item["i18n"]["en"]["name"].as_str()?);
            let slug = item["slug"].as_str()?;
            let lower = name.to_lowercase();
            (lower.contains("prime") && lower.ends_with(" set")).then(|| (name, slug.to_string()))
        })
        .collect()
}

/// The price in a statistics answer: the 48-hour median when there were at
/// least three trades, else the 90-day one.
pub fn price(json: &Value) -> Option<u32> {
    let h48 = json["payload"]["statistics_closed"]["48hours"].as_array();
    let d90 = json["payload"]["statistics_closed"]["90days"].as_array();
    let vol_48: f64 = h48
        .map(|arr| arr.iter().filter_map(|e| e["volume"].as_f64()).sum())
        .unwrap_or(0.0);
    let p = if vol_48 >= 3.0 {
        h48.and_then(|arr| trimmed_median(arr))
    } else {
        None
    };
    p.or_else(|| d90.and_then(|arr| trimmed_median(arr)))
}

/// The 90 daily buckets of a statistics answer, for the price chart.
pub fn ninety_days(json: &Value) -> Value {
    json["payload"]["statistics_closed"]["90days"].clone()
}

/// The last day's median price and the average daily volume of the last
/// seven days in a statistics answer; `None` when nothing traded.
pub fn week(json: &Value) -> Option<(u32, f64)> {
    let days = json["payload"]["statistics_closed"]["90days"].as_array()?;
    let price = days.last()?.get("median")?.as_f64()?.round() as u32;
    let volume: f64 = days
        .iter()
        .rev()
        .take(7)
        .filter_map(|e| e["volume"].as_f64())
        .sum();
    (volume > 0.0).then_some((price, volume / 7.0))
}

/// Trimmed median of per-bucket price medians. Drops the cheapest and dearest
/// 15 % of buckets before taking the median, so a single outlier day (a mod
/// listed at 45 834 p) cannot skew the price. Falls back to the full median
/// when there are too few points to trim.
fn trimmed_median(arr: &[Value]) -> Option<u32> {
    let mut prices: Vec<f64> = arr
        .iter()
        .filter_map(|e| e["median"].as_f64())
        .filter(|&p| p > 0.0)
        .collect();
    if prices.is_empty() {
        return None;
    }
    prices.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = prices.len();
    let cut = (n as f64 * 0.15).floor() as usize;
    let (lo, hi) = (cut, n.saturating_sub(cut));
    let slice = if lo < hi {
        &prices[lo..hi]
    } else {
        &prices[..]
    };
    let mid = slice.len() / 2;
    let median = if slice.len() % 2 == 0 {
        (slice[mid - 1] + slice[mid]) / 2.0
    } else {
        slice[mid]
    };
    Some(median.round() as u32)
}

/// The orders of an item-orders answer as `{ "sell": [...], "buy": [...] }`,
/// at most 15 a side. In-game sellers come before online ones before
/// offline ones, then the cheapest sell and the richest buy. With `mod_rank`
/// only orders for that rank are kept.
pub fn orders_best_first(json: &Value, mod_rank: Option<u32>) -> Value {
    fn status_rank(o: &Value) -> u8 {
        match o["user"]["status"].as_str().unwrap_or("offline") {
            "ingame" => 0,
            "online" => 1,
            _ => 2,
        }
    }
    let orders: Vec<&Value> = json["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| mod_rank.is_none_or(|rank| o["rank"].as_u64() == Some(u64::from(rank))))
        .collect();
    let mut sell: Vec<&Value> = orders
        .iter()
        .filter(|o| o["type"] == "sell")
        .copied()
        .collect();
    sell.sort_by(|a, b| {
        status_rank(a).cmp(&status_rank(b)).then_with(|| {
            let p = |o: &Value| o["platinum"].as_i64().unwrap_or(999_999);
            p(a).cmp(&p(b))
        })
    });
    let mut buy: Vec<&Value> = orders
        .iter()
        .filter(|o| o["type"] == "buy")
        .copied()
        .collect();
    buy.sort_by(|a, b| {
        status_rank(a).cmp(&status_rank(b)).then_with(|| {
            let p = |o: &Value| o["platinum"].as_i64().unwrap_or(0);
            p(b).cmp(&p(a))
        })
    });
    json!({
        "sell": sell.into_iter().take(ORDERS_SHOWN).collect::<Vec<_>>(),
        "buy": buy.into_iter().take(ORDERS_SHOWN).collect::<Vec<_>>(),
    })
}

/// The in-game name and status in a `/v2/me` answer.
pub fn me(json: &Value) -> (String, String) {
    (
        json["data"]["ingameName"]
            .as_str()
            .unwrap_or("Tenno")
            .to_string(),
        json["data"]["status"]
            .as_str()
            .unwrap_or("offline")
            .to_string(),
    )
}

/// The token in the `set-cookie` header of a sign-in answer (`JWT=...`).
pub fn sign_in_token(set_cookie: &str) -> Option<String> {
    set_cookie
        .split(';')
        .next()?
        .strip_prefix("JWT=")
        .map(str::to_string)
}

/// The in-game name and status in a sign-in answer body.
pub fn sign_in_user(json: &Value) -> (String, String) {
    let user = &json["payload"]["user"];
    (
        user["ingame_name"].as_str().unwrap_or("Tenno").to_string(),
        user["status"].as_str().unwrap_or("offline").to_string(),
    )
}

/// The new access and refresh token in a refresh answer; the refresh token
/// stays `old_refresh` when the answer has none. `None` without an access
/// token.
pub fn refreshed(json: &Value, old_refresh: &str) -> Option<(String, String)> {
    let access = json["data"]["accessToken"].as_str()?.to_string();
    let refresh = json["data"]["refreshToken"]
        .as_str()
        .unwrap_or(old_refresh)
        .to_string();
    Some((access, refresh))
}

/// What a WebSocket message says about a command sent on route `ok_route`'s
/// command: `Some(Ok)` for `ok_route`, `Some(Err(message))` for `err_route`,
/// `None` for anything else.
pub fn socket_answer(text: &str, ok_route: &str, err_route: &str) -> Option<Result<(), Value>> {
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    match v["route"].as_str().unwrap_or("") {
        r if r == ok_route => Some(Ok(())),
        r if r == err_route => Some(Err(v)),
        _ => None,
    }
}

/// The auctions of a profile-auctions answer.
pub fn profile_auctions(json: &Value) -> Vec<Value> {
    json["payload"]["auctions"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The auction of an auction-entry answer, unless it is closed.
pub fn open_auction(json: &Value) -> Option<Value> {
    let auction = json["payload"]["auction"].as_object()?;
    let closed = auction
        .get("closed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    (!closed).then(|| Value::Object(auction.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trimmed_median_ignores_price_outliers() {
        let bucket = |m: f64| json!({ "median": m });
        // Nine ~10p days plus one 900p outlier: the outlier is trimmed away.
        let mut arr: Vec<Value> = (0..9).map(|_| bucket(10.0)).collect();
        arr.push(bucket(900.0));
        assert_eq!(trimmed_median(&arr), Some(10));
        // Too few points to trim: plain median.
        assert_eq!(trimmed_median(&[bucket(5.0), bucket(7.0)]), Some(6));
        assert_eq!(trimmed_median(&[]), None);
    }

    #[test]
    fn the_price_falls_back_to_ninety_days_when_few_traded_lately() {
        let stats = |h48: Value| {
            json!({ "payload": { "statistics_closed": {
                "48hours": h48,
                "90days": [{ "median": 30.0, "volume": 5.0 }],
            }}})
        };
        let busy = stats(json!([{ "median": 12.0, "volume": 3.0 }]));
        let quiet = stats(json!([{ "median": 12.0, "volume": 2.0 }]));
        assert_eq!(price(&busy), Some(12));
        assert_eq!(price(&quiet), Some(30));
        assert_eq!(week(&busy), Some((30, 5.0 / 7.0)));
    }

    #[test]
    fn orders_come_in_game_first_cheapest_sell_and_richest_buy() {
        let order = |kind: &str, plat: i64, status: &str, rank: u64| json!({ "type": kind, "platinum": plat, "rank": rank, "user": { "status": status } });
        let answer = json!({ "data": [
            order("sell", 10, "offline", 0),
            order("sell", 20, "ingame", 0),
            order("sell", 15, "ingame", 0),
            order("buy", 5, "online", 0),
            order("buy", 8, "online", 0),
            order("buy", 9, "online", 10),
        ]});
        let sorted = orders_best_first(&answer, None);
        let plat = |side: &str| -> Vec<i64> {
            sorted[side]
                .as_array()
                .unwrap()
                .iter()
                .map(|o| o["platinum"].as_i64().unwrap())
                .collect()
        };
        assert_eq!(plat("sell"), vec![15, 20, 10]);
        assert_eq!(plat("buy"), vec![9, 8, 5]);
        let rank_ten = orders_best_first(&answer, Some(10));
        assert_eq!(rank_ten["buy"].as_array().unwrap().len(), 1);
        assert!(rank_ten["sell"].as_array().unwrap().is_empty());
    }

    #[test]
    fn sign_in_reads_the_cookie_and_refresh_keeps_the_old_token() {
        assert_eq!(
            sign_in_token("JWT=eyJ.abc; Path=/; HttpOnly").as_deref(),
            Some("eyJ.abc")
        );
        assert_eq!(sign_in_token("session=1"), None);
        let answer = json!({ "data": { "accessToken": "new" } });
        assert_eq!(
            refreshed(&answer, "old"),
            Some(("new".to_string(), "old".to_string()))
        );
        assert_eq!(refreshed(&json!({}), "old"), None);
    }

    #[test]
    fn socket_answers_are_told_apart_by_route() {
        let ok = r#"{"route":"@wfm|cmd/status/set:ok"}"#;
        let err = r#"{"route":"@wfm|cmd/status/set:error","payload":{}}"#;
        let other = r#"{"route":"@wfm|event/reports/online"}"#;
        let answer = |t| socket_answer(t, "@wfm|cmd/status/set:ok", "@wfm|cmd/status/set:error");
        assert_eq!(answer(ok), Some(Ok(())));
        assert!(matches!(answer(err), Some(Err(_))));
        assert_eq!(answer(other), None);
    }

    #[test]
    fn closed_auctions_are_left_out() {
        let entry =
            |closed: bool| json!({ "payload": { "auction": { "id": "a", "closed": closed }}});
        assert!(open_auction(&entry(false)).is_some());
        assert!(open_auction(&entry(true)).is_none());
    }
}
