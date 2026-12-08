//! Market identity: which warframe.market item an item of the game is.
//!
//! warframe.market names each item's game path (`gameRef`), so an item is
//! found by identity, never by its display name. A set carries the path of
//! the item it builds.

use std::collections::HashMap;

use hexdesk_model::{Bounds, Implausible, ItemId};
use serde_json::Value;

use crate::slug::sanitize_display_name;

/// One item on warframe.market.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketItem {
    /// warframe.market's own id, which an order needs.
    pub id: String,
    pub slug: String,
    pub name: String,
}

/// The market items by the game item they are, for the items warframe.market
/// lists.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MarketIndex {
    items: HashMap<ItemId, MarketItem>,
    sets: HashMap<ItemId, MarketItem>,
}

/// How many items warframe.market may list.
pub(crate) const LISTED: Bounds = Bounds::around(3870);

/// Why an item list is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListError {
    /// It is not JSON.
    Syntax(String),
    /// It lists no items.
    NoItems,
    Count(Implausible),
}

impl std::fmt::Display for ListError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ListError::Syntax(error) => write!(f, "not JSON: {error}"),
            ListError::NoItems => write!(f, "the answer lists no items"),
            ListError::Count(error) => error.fmt(f),
        }
    }
}

impl MarketIndex {
    /// The index of a `/v2/items` body with about as many items as
    /// warframe.market lists. An item listed twice counts once.
    pub fn from_answer(body: &str) -> Result<MarketIndex, ListError> {
        let json: Value =
            serde_json::from_str(body).map_err(|error| ListError::Syntax(error.to_string()))?;
        let index = MarketIndex::parse(&json).ok_or(ListError::NoItems)?;
        LISTED
            .check("market items", index.len())
            .map_err(ListError::Count)?;
        Ok(index)
    }

    /// The index of a warframe.market `/v2/items` answer or a HexDeskPricing
    /// `items.json` body (the same items, without the `data` wrapper).
    /// `None` when it lists no items.
    pub fn parse(json: &Value) -> Option<MarketIndex> {
        let list = json["data"].as_array().or_else(|| json.as_array())?;
        let mut index = MarketIndex::default();
        for entry in list {
            let (Some(slug), Some(game_ref)) = (entry["slug"].as_str(), entry["gameRef"].as_str())
            else {
                continue;
            };
            let item = MarketItem {
                id: entry["id"].as_str().unwrap_or("").to_string(),
                slug: slug.to_string(),
                name: sanitize_display_name(entry["i18n"]["en"]["name"].as_str().unwrap_or(slug)),
            };
            let is_set = entry["tags"]
                .as_array()
                .is_some_and(|tags| tags.iter().any(|t| t == "set"));
            let target = if is_set {
                &mut index.sets
            } else {
                &mut index.items
            };
            target.insert(ItemId::from_path(game_ref), item);
        }
        (!index.items.is_empty()).then_some(index)
    }

    /// The market item `id` is.
    pub fn item(&self, id: &ItemId) -> Option<&MarketItem> {
        self.items.get(id)
    }

    /// The set that builds `id`, such as Lex Prime Set for Lex Prime.
    pub fn set(&self, id: &ItemId) -> Option<&MarketItem> {
        self.sets.get(id)
    }

    /// The market item `id` is, else the one of `related`, in order. The
    /// market lists some items only as their blueprint and some blueprints
    /// only as what they craft; `related` names those.
    pub fn item_or_related<'a>(
        &self,
        id: &ItemId,
        related: impl IntoIterator<Item = &'a ItemId>,
    ) -> Option<&MarketItem> {
        self.item(id)
            .or_else(|| related.into_iter().find_map(|r| self.item(r)))
    }

    /// Every market item and the game item it is, by warframe.market id,
    /// sets included.
    pub fn by_market_id(&self) -> HashMap<&str, (&ItemId, &MarketItem)> {
        self.items
            .iter()
            .chain(&self.sets)
            .map(|(id, item)| (item.id.as_str(), (id, item)))
            .collect()
    }

    /// The game item of `slug`, set or not.
    pub fn id_of_slug(&self, slug: &str) -> Option<&ItemId> {
        self.items
            .iter()
            .chain(&self.sets)
            .find(|(_, m)| m.slug == slug)
            .map(|(id, _)| id)
    }

    pub fn len(&self) -> usize {
        self.items.len() + self.sets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.sets.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(slug: &str, game_ref: &str, tags: &[&str]) -> Value {
        json!({ "id": format!("id-{slug}"), "slug": slug, "gameRef": game_ref, "tags": tags,
                "i18n": { "en": { "name": slug } } })
    }

    #[test]
    fn a_list_that_is_partial_malformed_duplicated_or_oversized_is_refused() {
        let body = |count: usize, same: bool| {
            let list: Vec<Value> = (0..count)
                .map(|i| {
                    entry(
                        &format!("s{i}"),
                        &format!("/Item{}", if same { 0 } else { i }),
                        &[],
                    )
                })
                .collect();
            json!({ "data": list }).to_string()
        };
        assert!(MarketIndex::from_answer(&body(3870, false)).is_ok());
        for refused in [body(10, false), body(3870, true), body(20_000, false)] {
            assert!(matches!(
                MarketIndex::from_answer(&refused),
                Err(ListError::Count(_))
            ));
        }
        assert!(matches!(
            MarketIndex::from_answer("{\"data\":["),
            Err(ListError::Syntax(_))
        ));
        assert_eq!(
            MarketIndex::from_answer("{\"error\":\"x\"}"),
            Err(ListError::NoItems)
        );
    }

    #[test]
    fn items_and_sets_are_found_by_game_path() {
        let answer = json!({ "data": [
            entry("lex_prime_barrel", "/Lotus/Types/Recipes/Weapons/WeaponParts/LexPrimeBarrel", &["prime"]),
            entry("lex_prime_set", "/Lotus/Weapons/Tenno/Pistols/PrimeLex/PrimeLex", &["prime", "set"]),
            entry("serration", "/Lotus/StoreItems/Upgrades/Mods/Rifle/WeaponDamageAmountMod", &["mod"]),
            { "slug": "no_game_ref" },
        ]});
        let index = MarketIndex::parse(&answer).expect("the answer lists items");
        let id = |p: &str| ItemId::from_path(p);
        assert_eq!(
            index
                .item(&id(
                    "/Lotus/Types/Recipes/Weapons/WeaponParts/LexPrimeBarrel"
                ))
                .map(|m| m.slug.as_str()),
            Some("lex_prime_barrel")
        );
        let lex = id("/Lotus/Weapons/Tenno/Pistols/PrimeLex/PrimeLex");
        assert_eq!(index.item(&lex), None, "the set is no item of its own");
        assert_eq!(
            index.set(&lex).map(|m| m.id.as_str()),
            Some("id-lex_prime_set")
        );
        // The store path and the inventory path are one item.
        assert!(index
            .item(&id("/Lotus/Upgrades/Mods/Rifle/WeaponDamageAmountMod"))
            .is_some());
        assert_eq!(index.id_of_slug("lex_prime_set"), Some(&lex));
        assert_eq!(index.len(), 3);
    }

    #[test]
    fn a_blueprint_falls_back_to_what_it_crafts() {
        let answer = json!([entry(
            "lua_madurai_lens",
            "/Lotus/Upgrades/Focus/AttackLensLua",
            &[]
        )]);
        let index = MarketIndex::parse(&answer).expect("a bare list parses too");
        let blueprint = ItemId::from_path("/Lotus/Types/Recipes/Lens/AttackLensLuaBlueprint");
        let lens = ItemId::from_path("/Lotus/Upgrades/Focus/AttackLensLua");
        assert_eq!(index.item(&blueprint), None);
        assert_eq!(
            index
                .item_or_related(&blueprint, [&lens])
                .map(|m| m.slug.as_str()),
            Some("lua_madurai_lens")
        );
        assert!(MarketIndex::parse(&json!({ "data": [] })).is_none());
    }
}
