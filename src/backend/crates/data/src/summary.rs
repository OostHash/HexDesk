//! Every listed item with what the player owns of it, for the lists.

use std::collections::HashMap;

use hexdesk_catalogue::CatalogItem;
use serde::Serialize;

use crate::{Copies, Holdings};

/// One item of a list: the catalogue's facts and what the player owns.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemSummary {
    #[serde(flatten)]
    pub item: CatalogItem,
    /// Copies owned; 0 for a subsumed warframe.
    pub owned: i64,
    /// Item rank reached for mastery.
    pub mastery: u32,
    pub subsumed: bool,
    /// Copies by rank, for a mod, arcane or riven that is owned.
    pub copies: Option<Copies>,
    /// The warframe.market slug; `None` when the market does not list it.
    pub market_slug: Option<String>,
    /// A prime item or part: its name says so, or it has a vault status.
    pub prime: bool,
    /// Players can trade it: as the corrections say, else when the market
    /// lists it, it has a ducat value, or it is a mod or arcane.
    pub tradeable: bool,
}

/// The summary of every item in `list`. `slugs` holds the market slug of
/// each item the market lists, by unique name.
pub fn item_summaries(
    list: Vec<CatalogItem>,
    holdings: &Holdings,
    slugs: &HashMap<String, String>,
) -> Vec<ItemSummary> {
    list.into_iter()
        .map(|item| summarize(item, holdings, slugs))
        .collect()
}

/// The summary of one item.
pub fn summarize(
    item: CatalogItem,
    holdings: &Holdings,
    slugs: &HashMap<String, String>,
) -> ItemSummary {
    let id = item.unique_name.as_str();
    let subsumed = holdings.subsumed.contains(id);
    let market_slug = slugs.get(id).cloned();
    let prime = item.name.contains("Prime") || item.vaulted.is_some();
    let tradeable = item.tradeable_wfm.unwrap_or(
        market_slug.is_some()
            || item.ducats.unwrap_or(0) > 0
            || matches!(item.category.as_str(), "Mods" | "Arcanes"),
    );
    ItemSummary {
        owned: if subsumed { 0 } else { holdings.owned(id) },
        mastery: holdings.mastery.get(id).copied().unwrap_or(0),
        subsumed,
        copies: holdings.mods.get(id).filter(|c| c.total > 0).cloned(),
        market_slug,
        prime,
        tradeable,
        item,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, category: &str) -> CatalogItem {
        CatalogItem {
            unique_name: format!("/{name}"),
            name: name.to_string(),
            category: category.to_string(),
            image_name: None,
            vaulted: None,
            ducats: None,
            mastery_req: None,
            max_level_cap: None,
            masterable: None,
            tradeable_wfm: None,
            source_type: None,
        }
    }

    fn summary_of(item: CatalogItem, slug: bool) -> ItemSummary {
        let slugs = if slug {
            HashMap::from([(item.unique_name.clone(), "slug".to_string())])
        } else {
            HashMap::new()
        };
        summarize(item, &Holdings::default(), &slugs)
    }

    #[test]
    fn prime_items_are_named_or_vaulted() {
        assert!(summary_of(item("Lex Prime", "Secondary"), false).prime);
        let mut vaulted = item("Odd Part", "Misc");
        vaulted.vaulted = Some(false);
        assert!(summary_of(vaulted, false).prime);
        assert!(!summary_of(item("Lex", "Secondary"), false).prime);
    }

    #[test]
    fn tradeable_follows_the_corrections_then_the_market() {
        assert!(summary_of(item("Lex Prime Set", "Sets"), true).tradeable);
        assert!(summary_of(item("Serration", "Mods"), false).tradeable);
        let mut part = item("Lex Prime Barrel", "Misc");
        part.ducats = Some(45);
        assert!(summary_of(part, false).tradeable);
        assert!(!summary_of(item("Ferrite", "Resources"), false).tradeable);
        let mut corrected = item("Serration", "Mods");
        corrected.tradeable_wfm = Some(false);
        assert!(!summary_of(corrected, true).tradeable);
    }
}
