//! One item as the item window shows it.

use std::cmp::Ordering;
use std::collections::HashMap;

use hexdesk_catalogue::{Catalogue, Relic};
use hexdesk_items::ItemDetails;
use serde::Serialize;

use crate::{Copies, Holdings};

/// One item: its details, what the player owns of it, the relics that drop
/// it and the parts it is built from.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub unique_name: String,
    /// `None` for anything but mods, arcanes, weapons, warframes and
    /// companions.
    pub details: Option<ItemDetails>,
    /// Copies owned.
    pub owned: i64,
    /// Copies by rank, for a mod, arcane or riven that is owned.
    pub copies: Option<Copies>,
    /// The relics that drop the item: relics the player owns first, then
    /// unvaulted before vaulted, then by name.
    pub relics: Vec<RelicSource>,
    /// The parts and resources crafting the item takes, with how many are
    /// owned.
    pub components: Vec<ComponentView>,
}

/// A relic that drops an item, with how many of it the player owns.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RelicSource {
    pub relic: Relic,
    /// The item's rarity in this relic.
    pub rarity: String,
    pub owned: RelicOwned,
    /// `None` when the catalogue does not know the vault status.
    pub vaulted: Option<bool>,
}

/// Relics owned per refinement.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RelicOwned {
    pub intact: i64,
    pub exceptional: i64,
    pub flawless: i64,
    pub radiant: i64,
    pub total: i64,
}

/// One part or resource of a recipe.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentView {
    pub unique_name: String,
    /// The catalogue's name; `None` for a part the catalogue lacks.
    pub name: Option<String>,
    pub image_name: Option<String>,
    pub category: Option<String>,
    pub count: u32,
    pub owned: i64,
}

/// The view of `unique_name` from `catalogue` and `holdings`.
pub fn item_view(catalogue: &Catalogue, holdings: &Holdings, unique_name: &str) -> ItemView {
    let details = catalogue.details.get(unique_name).cloned();
    let components = details
        .as_ref()
        .and_then(ItemDetails::crafting)
        .map(|crafting| {
            crafting
                .components
                .iter()
                .map(|c| {
                    let item = catalogue
                        .list
                        .iter()
                        .find(|i| i.unique_name == c.unique_name);
                    ComponentView {
                        unique_name: c.unique_name.clone(),
                        name: item.map(|i| i.name.clone()),
                        image_name: item.and_then(|i| i.image_name.clone()),
                        category: item.map(|i| i.category.clone()),
                        count: c.count,
                        owned: holdings.quantity(&c.unique_name),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    ItemView {
        unique_name: unique_name.to_string(),
        details,
        owned: holdings.owned(unique_name),
        copies: holdings
            .mods
            .get(unique_name)
            .filter(|c| c.total > 0)
            .cloned(),
        relics: relic_sources(catalogue.relics(), holdings, unique_name),
        components,
    }
}

/// The relics that drop each of `unique_names`, in the order of
/// [`ItemView::relics`].
pub fn relic_sources_of(
    catalogue: &Catalogue,
    holdings: &Holdings,
    unique_names: &[String],
) -> HashMap<String, Vec<RelicSource>> {
    let relics = catalogue.relics();
    unique_names
        .iter()
        .map(|id| (id.clone(), relic_sources(relics.clone(), holdings, id)))
        .collect()
}

fn relic_sources(relics: Vec<Relic>, holdings: &Holdings, unique_name: &str) -> Vec<RelicSource> {
    let mut sources: Vec<RelicSource> = relics
        .into_iter()
        .filter_map(|relic| {
            let rarity = relic
                .rewards
                .iter()
                .find(|r| r.unique_name == unique_name)?
                .rarity
                .to_string();
            let count = |i: usize| {
                relic.refinements[i]
                    .as_deref()
                    .map_or(0, |path| holdings.quantity(path))
            };
            let (intact, exceptional, flawless, radiant) = (count(0), count(1), count(2), count(3));
            let owned = RelicOwned {
                intact,
                exceptional,
                flawless,
                radiant,
                total: intact + exceptional + flawless + radiant,
            };
            let vaulted = relic.vaulted;
            Some(RelicSource {
                relic,
                rarity,
                owned,
                vaulted,
            })
        })
        .collect();
    sources.sort_by(|a, b| {
        let owned = |s: &RelicSource| s.owned.total > 0;
        let vaulted = |s: &RelicSource| s.vaulted == Some(true);
        owned(b)
            .cmp(&owned(a))
            .then(vaulted(a).cmp(&vaulted(b)))
            .then_with(|| compare_names(&a.relic.full_name, &b.relic.full_name))
    });
    sources
}

fn compare_names(a: &str, b: &str) -> Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}
