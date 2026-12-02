//! The HexDeskPricing bulk prices: a daily mirror of the relics.run price
//! data with warframe.market's item list.

use std::collections::HashMap;

use hexdesk_model::{Request, SourcePolicy, MIB};

const PRICING_BASE: &str = "https://raw.githubusercontent.com/OostHash/HexDeskPricing/main";

/// Where the bulk price files may come from. Each is a few megabytes.
pub fn source_policy() -> SourcePolicy {
    SourcePolicy::new(
        "HexDeskPricing",
        "raw.githubusercontent.com",
        Some("/OostHash/HexDeskPricing/"),
        32 * MIB,
    )
}

/// The item list, in the format of warframe.market's `/v2/items`: it maps
/// each item's name to its slug.
pub fn items() -> Request {
    Request::get(format!("{PRICING_BASE}/items.json"))
}

/// The latest price of every item, by display name.
pub fn prices() -> Request {
    Request::get(format!("{PRICING_BASE}/price_history_latest.json"))
}

/// Why a pair of bulk price files cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkError {
    /// The item list is missing or names no item, so no price can be put
    /// under a slug.
    NoItemList,
    /// The price file holds no price.
    NoPrices,
}

impl std::fmt::Display for BulkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BulkError::NoItemList => write!(f, "the bulk item list names no items"),
            BulkError::NoPrices => write!(f, "the bulk price file holds no prices"),
        }
    }
}

/// The bulk prices by slug, from the `items.json` and
/// `price_history_latest.json` bodies. A price whose name the item list does
/// not know is left out rather than put under a guessed slug.
pub fn parse(
    items: &serde_json::Value,
    prices: &serde_json::Value,
) -> Result<HashMap<String, u32>, BulkError> {
    let list = items["data"]
        .as_array()
        .or_else(|| items.as_array())
        .ok_or(BulkError::NoItemList)?;
    let name_to_slug: HashMap<String, &str> = list
        .iter()
        .filter_map(|v| {
            let name = v["i18n"]["en"]["name"].as_str()?.to_lowercase();
            Some((name, v["slug"].as_str()?))
        })
        .collect();
    if name_to_slug.is_empty() {
        return Err(BulkError::NoItemList);
    }

    let by_slug: HashMap<String, u32> = prices
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, records)| {
            let price = records
                .as_array()?
                .iter()
                .find(|r| r["order_type"].as_str() == Some("closed"))?
                .get("median")?
                .as_f64()?;
            let slug = name_to_slug.get(&name.to_lowercase())?;
            Some((slug.to_string(), price.round() as u32))
        })
        .collect();
    if by_slug.is_empty() {
        return Err(BulkError::NoPrices);
    }
    Ok(by_slug)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(name: &str, slug: &str) -> serde_json::Value {
        json!({ "slug": slug, "i18n": { "en": { "name": name } } })
    }

    #[test]
    fn prices_go_under_the_slug_the_item_list_names() {
        let items = json!([item("Ash Prime Set", "ash_prime_set")]);
        let prices = json!({
            "Ash Prime Set": [{ "order_type": "buy", "median": 1.0 }, { "order_type": "closed", "median": 79.6 }],
            "Unknown Thing": [{ "order_type": "closed", "median": 5.0 }],
        });
        let by_slug = parse(&items, &prices).expect("both files are usable");
        assert_eq!(by_slug, HashMap::from([("ash_prime_set".to_string(), 80)]));
    }

    #[test]
    fn prices_without_an_item_list_are_refused() {
        let prices = json!({ "Ash Prime Set": [{ "order_type": "closed", "median": 80.0 }] });
        assert_eq!(parse(&json!(null), &prices), Err(BulkError::NoItemList));
        assert_eq!(parse(&json!([]), &prices), Err(BulkError::NoItemList));
        let items = json!([item("Ash Prime Set", "ash_prime_set")]);
        assert_eq!(parse(&items, &json!({})), Err(BulkError::NoPrices));
    }
}
