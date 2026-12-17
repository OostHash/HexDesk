//! What a listing of an item has to say, from warframe.market's detail of it.

use serde::Serialize;
use serde_json::Value;

use crate::orders::{is_market_id, is_subtype, MAX_RANK, MAX_STARS};

/// The most subtypes an item may have; the site uses four at most.
const MAX_SUBTYPES: usize = 16;

/// One item as warframe.market describes it, with what an order for it has to
/// name besides a price and a quantity. The site refuses an order that leaves
/// one out, and one that names something the item does not have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemOptions {
    pub id: String,
    /// The highest rank of a mod or arcane.
    pub max_rank: Option<u32>,
    /// Such as a relic's refinements or a fish's sizes; the usual one first.
    pub subtypes: Vec<String>,
    /// Whether one trade can hold several, so an order says how many.
    pub bulk_tradable: bool,
    /// The sockets of an Ayatan sculpture.
    pub max_amber_stars: Option<u32>,
    pub max_cyan_stars: Option<u32>,
}

impl ItemOptions {
    /// Reads the `data` of a `/v2/items/{slug}` answer. `None` without a valid
    /// item id; a field that is not what it should be counts as not there.
    pub fn read(data: &Value) -> Option<ItemOptions> {
        let id = data["id"].as_str().filter(|id| is_market_id(id))?;
        let number = |key: &str, max: u64| {
            data[key]
                .as_u64()
                .filter(|n| (1..=max).contains(n))
                .and_then(|n| u32::try_from(n).ok())
        };
        let subtypes = data["subtypes"]
            .as_array()
            .filter(|list| list.len() <= MAX_SUBTYPES)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|subtype| is_subtype(subtype))
            .map(str::to_string)
            .collect();
        Some(ItemOptions {
            id: id.to_string(),
            max_rank: number("maxRank", MAX_RANK),
            subtypes,
            bulk_tradable: data["bulkTradable"].as_bool().unwrap_or(false),
            max_amber_stars: number("maxAmberStars", MAX_STARS),
            max_cyan_stars: number("maxCyanStars", MAX_STARS),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(mut fields: Value) -> ItemOptions {
        fields["id"] = json!("566751295dcbc186f0536bd1");
        ItemOptions::read(&fields).expect("the item has an id")
    }

    #[test]
    fn each_kind_of_item_says_what_its_orders_need() {
        let arcane = read(json!({ "bulkTradable": true, "maxRank": 5 }));
        assert_eq!((arcane.max_rank, arcane.bulk_tradable), (Some(5), true));

        let relic = read(json!({
            "bulkTradable": true,
            "subtypes": ["intact", "exceptional", "flawless", "radiant"],
        }));
        assert_eq!(relic.subtypes[0], "intact");
        assert_eq!(relic.max_rank, None);

        let riven = read(json!({ "subtypes": ["unrevealed", "revealed"] }));
        assert_eq!(riven.subtypes, ["unrevealed", "revealed"]);
        assert!(!riven.bulk_tradable);

        let sculpture =
            read(json!({ "bulkTradable": true, "maxAmberStars": 2, "maxCyanStars": 4 }));
        assert_eq!(
            (sculpture.max_amber_stars, sculpture.max_cyan_stars),
            (Some(2), Some(4))
        );

        let set = read(json!({ "ducats": 170 }));
        assert_eq!((set.max_rank, set.bulk_tradable), (None, false));
        assert!(set.subtypes.is_empty());
    }

    #[test]
    fn fields_that_are_not_valid_are_left_out() {
        let item = read(json!({
            "maxRank": "5", "maxCyanStars": 1_000, "subtypes": ["intact", "<b>", 3],
        }));
        assert_eq!((item.max_rank, item.max_cyan_stars), (None, None));
        assert_eq!(item.subtypes, ["intact"]);
        assert_eq!(ItemOptions::read(&json!({ "id": "../me" })), None);
        assert_eq!(ItemOptions::read(&Value::Null), None);
    }
}
