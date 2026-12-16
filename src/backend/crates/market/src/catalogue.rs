//! The market entry of a catalogue item: which warframe.market item it is,
//! and the set it builds.
//!
//! The market lists some items only as their blueprint, or a blueprint only as
//! what it crafts; the catalogue's blueprint results name those.

use std::collections::HashMap;

use hexdesk_catalogue::Catalogue;
use hexdesk_model::ItemId;

use crate::identity::{MarketIndex, MarketItem};

/// What warframe.market lists a catalogue item as.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketEntry {
    /// The item itself; `None` when the market lists only its set.
    pub item: Option<MarketItem>,
    /// The set the item builds, for a prime item.
    pub set: Option<MarketItem>,
}

/// The market entry of every catalogue item warframe.market lists. See
/// [`entry_of`].
pub fn entries(catalogue: &Catalogue, index: &MarketIndex) -> HashMap<String, MarketEntry> {
    let crafted_by = crafted_by(catalogue);
    catalogue
        .list
        .iter()
        .filter(|i| i.tradeable_wfm != Some(false))
        .filter_map(|i| {
            let entry = lookup(catalogue, &crafted_by, index, &i.unique_name)?;
            Some((i.unique_name.clone(), entry))
        })
        .collect()
}

/// What warframe.market lists `unique_name` as. An item the market lists only
/// as its blueprint, or a blueprint it lists only as what it crafts, takes
/// that entry. `None` when the market lists neither.
pub fn entry_of(
    catalogue: &Catalogue,
    index: &MarketIndex,
    unique_name: &str,
) -> Option<MarketEntry> {
    lookup(catalogue, &crafted_by(catalogue), index, unique_name)
}

/// The path of a caught fish without its size: the market lists each fish
/// once, as the fish of no size (`...FishItemLarge` and `...FishBLargeItem`
/// are `...FishItem` and `...FishBItem` there).
fn unsized_fish(unique_name: &str) -> Option<String> {
    if !unique_name.contains("/Fish/") {
        return None;
    }
    ["Large", "Medium", "Small"].into_iter().find_map(|size| {
        if let Some(base) = unique_name.strip_suffix(size) {
            return Some(base.to_string());
        }
        let base = unique_name.strip_suffix("Item")?.strip_suffix(size)?;
        Some(format!("{base}Item"))
    })
}

/// result → the blueprint that crafts it.
fn crafted_by(catalogue: &Catalogue) -> HashMap<&str, &str> {
    catalogue
        .blueprint_results
        .iter()
        .map(|(bp, result)| (result.as_str(), bp.as_str()))
        .collect()
}

fn lookup(
    catalogue: &Catalogue,
    crafted_by: &HashMap<&str, &str>,
    index: &MarketIndex,
    unique_name: &str,
) -> Option<MarketEntry> {
    let id = ItemId::from_path(unique_name);
    let mut related: Vec<ItemId> = [
        catalogue
            .blueprint_results
            .get(unique_name)
            .map(String::as_str),
        crafted_by.get(unique_name).copied(),
    ]
    .into_iter()
    .flatten()
    .map(ItemId::from_path)
    .collect();
    related.extend(unsized_fish(unique_name).map(|p| ItemId::from_path(&p)));
    let entry = MarketEntry {
        item: index.item_or_related(&id, &related).cloned(),
        set: index.set(&id).cloned(),
    };
    (entry.item.is_some() || entry.set.is_some()).then_some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexdesk_catalogue::CatalogItem;
    use serde_json::json;

    fn catalogue_with(items: &[(&str, &str)], blueprints: &[(&str, &str)]) -> Catalogue {
        Catalogue {
            items: Vec::new(),
            list: items
                .iter()
                .map(|(u, n)| CatalogItem {
                    unique_name: u.to_string(),
                    name: n.to_string(),
                    category: "Misc".into(),
                    image_name: None,
                    vaulted: None,
                    ducats: None,
                    mastery_req: None,
                    max_level_cap: None,
                    masterable: None,
                    tradeable_wfm: None,
                    source_type: None,
                })
                .collect(),
            recipes: HashMap::new(),
            relic_drops: HashMap::new(),
            relic_rewards: HashMap::new(),
            blueprint_names: HashMap::new(),
            blueprint_results: blueprints
                .iter()
                .map(|(b, r)| (b.to_string(), r.to_string()))
                .collect(),
            wiki_reward_names: Default::default(),
            syndicate_catalog: HashMap::new(),
            vendors: Vec::new(),
            weapon_dispositions: HashMap::new(),
            nightwave_challenges: HashMap::new(),
            reward_tables: HashMap::new(),
            currency_bundles: HashMap::new(),
            bounty_challenges: HashMap::new(),
            details: Default::default(),
            corrections: HashMap::new(),
        }
    }

    #[test]
    fn items_take_their_own_entry_else_their_blueprint_or_result() {
        let index = MarketIndex::parse(&json!([
            { "slug": "lua_madurai_lens", "gameRef": "/Lens" },
            { "slug": "lex_prime_set", "gameRef": "/Lex", "tags": ["set"] },
            { "slug": "voidrig_casing_blueprint", "gameRef": "/CasingBlueprint" },
        ]))
        .expect("the list parses");
        let catalogue = catalogue_with(
            &[
                ("/LensBlueprint", "Lua Madurai Lens Blueprint"),
                ("/Lex", "Lex Prime"),
                ("/Casing", "Voidrig Casing"),
                ("/Twitch", "Twitch"),
            ],
            &[("/LensBlueprint", "/Lens"), ("/CasingBlueprint", "/Casing")],
        );
        let entries = entries(&catalogue, &index);
        let slug = |u: &str| entries[u].item.as_ref().map(|m| m.slug.as_str());
        assert_eq!(slug("/LensBlueprint"), Some("lua_madurai_lens"));
        assert_eq!(slug("/Casing"), Some("voidrig_casing_blueprint"));
        assert_eq!(slug("/Lex"), None);
        assert_eq!(
            entries["/Lex"].set.as_ref().map(|m| m.slug.as_str()),
            Some("lex_prime_set")
        );
        assert!(!entries.contains_key("/Twitch"), "no name matching");
    }

    #[test]
    fn a_fish_of_any_size_is_the_fish() {
        assert_eq!(
            unsized_fish("/Lotus/Types/Items/Fish/Deimos/InfestedCommonDFishItemLarge").as_deref(),
            Some("/Lotus/Types/Items/Fish/Deimos/InfestedCommonDFishItem")
        );
        assert_eq!(
            unsized_fish("/Lotus/Types/Items/Fish/Solaris/CorpusWarmCommonFishBMediumItem")
                .as_deref(),
            Some("/Lotus/Types/Items/Fish/Solaris/CorpusWarmCommonFishBItem")
        );
        assert_eq!(
            unsized_fish("/Lotus/Types/Items/Fish/Solaris/CorpusWarmCommonFishBItem"),
            None
        );
        assert_eq!(unsized_fish("/Lotus/Weapons/LargeSword"), None);
    }
}
