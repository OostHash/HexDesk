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
    ItemSummary {
        owned: if subsumed { 0 } else { holdings.owned(id) },
        mastery: holdings.mastery.get(id).copied().unwrap_or(0),
        subsumed,
        copies: holdings.mods.get(id).filter(|c| c.total > 0).cloned(),
        market_slug: slugs.get(id).cloned(),
        item,
    }
}
