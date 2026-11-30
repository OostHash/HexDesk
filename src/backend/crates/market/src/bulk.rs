//! The HexDeskPricing bulk prices: a daily mirror of the relics.run price
//! data with warframe.market's item list.

use std::collections::HashMap;

use hexdesk_model::Request;

use crate::slug::to_wfm_slug;

const PRICING_BASE: &str = "https://raw.githubusercontent.com/OostHash/HexDeskPricing/main";

/// The item list: name → slug for every tradeable item.
pub fn items() -> Request {
    Request::get(format!("{PRICING_BASE}/items.json"))
}

/// The latest price of every item, by display name.
pub fn prices() -> Request {
    Request::get(format!("{PRICING_BASE}/price_history_latest.json"))
}

/// The bulk prices of an `items.json` and a `price_history_latest.json`
/// body, as (by lower-cased name, by slug).
pub fn parse(
    items: Vec<serde_json::Value>,
    price_json: &serde_json::Value,
) -> (HashMap<String, u32>, HashMap<String, u32>) {
    // items.json gives the authoritative name → slug mapping for every
    // tradeable item.
    let name_to_slug: HashMap<String, String> = items
        .into_iter()
        .filter_map(|v| {
            let name = v["i18n"]["en"]["name"].as_str()?.to_lowercase();
            let slug = v["slug"].as_str()?.to_string();
            Some((name, slug))
        })
        .collect();

    let mut by_name: HashMap<String, u32> = HashMap::new();
    let mut by_slug: HashMap<String, u32> = HashMap::new();
    for (name, records) in price_json.as_object().into_iter().flatten() {
        let price = records.as_array().and_then(|arr| {
            arr.iter()
                .find(|r| r["order_type"].as_str() == Some("closed"))
                .and_then(|r| r["median"].as_f64())
        });
        if let Some(p) = price {
            let price = p.round() as u32;
            let name = name.to_lowercase();
            let slug = name_to_slug
                .get(&name)
                .cloned()
                .unwrap_or_else(|| to_wfm_slug(&name));
            by_name.insert(name, price);
            by_slug.insert(slug, price);
        }
    }
    (by_name, by_slug)
}
