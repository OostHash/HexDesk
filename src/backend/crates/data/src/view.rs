//! One item as the item window shows it.

use std::cmp::Ordering;
use std::collections::HashMap;

use hexdesk_catalogue::{Catalogue, RecipeComponent};
use hexdesk_items::ItemDetails;
use serde::Serialize;

use crate::crafting::{recipe, Recipe};
use crate::foundry::converted_from;
use crate::relics::{relic_views, RelicOwned, RelicView};
use crate::{Copies, Holdings};

/// One item: its details, what the player owns of it, the relics that drop
/// it and the parts it is built from.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub unique_name: String,
    /// `None` for items of categories without details, such as glyphs.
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
    /// The recipe tree or acquisition method shown in the Foundry.
    pub foundry: Option<FoundryView>,
    /// What the item is used to craft, by name.
    pub used_in: Vec<UseView>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FoundryView {
    Recipe { recipe: Recipe },
    Conversion { from: &'static str },
    Acquired,
}

/// An item that takes another item to craft.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UseView {
    pub unique_name: String,
    pub name: String,
    pub category: String,
    /// How many of the item one build takes, its parts included.
    pub count: u32,
}

/// A relic that drops an item, with how many of it the player owns.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RelicSource {
    pub relic: RelicView,
    /// The item's rarity in this relic.
    pub rarity: String,
    pub owned: RelicOwned,
    /// `None` when the catalogue does not know the vault status.
    pub vaulted: Option<bool>,
}

/// One part or resource of a recipe.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentView {
    pub unique_name: String,
    /// The catalogue's name; `None` for a part the catalogue lacks.
    pub name: Option<String>,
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
                        category: item.map(|i| i.category.clone()),
                        count: c.count,
                        owned: holdings.quantity(&c.unique_name),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let foundry = foundry_view(
        catalogue,
        holdings,
        unique_name,
        details.as_ref().and_then(ItemDetails::crafting).is_some(),
    );
    ItemView {
        unique_name: unique_name.to_string(),
        details,
        owned: holdings.owned(unique_name),
        copies: holdings
            .mods
            .get(unique_name)
            .filter(|c| c.total > 0)
            .cloned(),
        relics: relic_sources(relic_views(catalogue, holdings), unique_name),
        components,
        foundry,
        used_in: used_in(catalogue, unique_name),
    }
}

fn foundry_view(
    catalogue: &Catalogue,
    holdings: &Holdings,
    unique_name: &str,
    has_crafting_details: bool,
) -> Option<FoundryView> {
    if let Some(parts) = catalogue.recipes.get(unique_name) {
        if let Some(from) = catalogue
            .list
            .iter()
            .find(|item| item.unique_name == unique_name)
            .and_then(|item| converted_from(&item.name))
        {
            return Some(FoundryView::Conversion { from });
        }
        return (!parts.is_empty()).then(|| FoundryView::Recipe {
            recipe: recipe(catalogue, holdings, unique_name),
        });
    }
    let item = catalogue.acquired_foundry_weapon(unique_name)?;
    match converted_from(&item.name) {
        Some(from) => Some(FoundryView::Conversion { from }),
        None => (!has_crafting_details).then_some(FoundryView::Acquired),
    }
}

/// How many of `unique_name` the recipe `lines` take. A part without a recipe
/// of its own in the catalogue counts for the item it is part of; a part with
/// one is an item of its own.
fn needed(catalogue: &Catalogue, lines: &[RecipeComponent], unique_name: &str) -> u32 {
    lines
        .iter()
        .map(|line| {
            if line.unique_name == unique_name {
                return line.count;
            }
            if catalogue.recipes.contains_key(&line.unique_name) {
                return 0;
            }
            let builds = line.count.div_ceil(line.result_count.max(1));
            needed(catalogue, &line.components, unique_name).saturating_mul(builds)
        })
        .fold(0, u32::saturating_add)
}

/// The items of the catalogue's list that take `unique_name` to craft.
fn used_in(catalogue: &Catalogue, unique_name: &str) -> Vec<UseView> {
    let counts: HashMap<&str, u32> = catalogue
        .recipes
        .iter()
        .map(|(built, lines)| (built.as_str(), needed(catalogue, lines, unique_name)))
        .filter(|(_, count)| *count > 0)
        .collect();
    if counts.is_empty() {
        return Vec::new();
    }
    let mut uses: Vec<UseView> = catalogue
        .list
        .iter()
        .filter_map(|item| {
            Some(UseView {
                count: *counts.get(item.unique_name.as_str())?,
                unique_name: item.unique_name.clone(),
                name: item.name.clone(),
                category: item.category.clone(),
            })
        })
        .collect();
    uses.sort_by(|a, b| compare_names(&a.name, &b.name));
    uses
}

/// The relics that drop each of `unique_names`, in the order of
/// [`ItemView::relics`].
pub fn relic_sources_of(
    catalogue: &Catalogue,
    holdings: &Holdings,
    unique_names: &[String],
) -> HashMap<String, Vec<RelicSource>> {
    let relics = relic_views(catalogue, holdings);
    unique_names
        .iter()
        .map(|id| (id.clone(), relic_sources(relics.clone(), id)))
        .collect()
}

fn relic_sources(relics: Vec<RelicView>, unique_name: &str) -> Vec<RelicSource> {
    let mut sources: Vec<RelicSource> = relics
        .into_iter()
        .filter_map(|relic| {
            let rarity = relic
                .rewards
                .iter()
                .find(|r| r.reward.unique_name == unique_name)?
                .reward
                .rarity
                .to_string();
            let owned: RelicOwned = relic.owned.clone();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relics::RewardView;
    use hexdesk_catalogue::{FetchResult, Reward, WfcdItem};

    fn primary(id: &str, name: &str) -> WfcdItem {
        WfcdItem {
            unique_name: id.into(),
            name: name.into(),
            category: "Primary".into(),
            item_type: "Rifle".into(),
            product_category: "LongGuns".into(),
            image_name: None,
            vaulted: None,
            ducats: None,
            mastery_req: None,
            omega_attenuation: None,
            fusion_limit: None,
            max_level_cap: None,
            tradable: None,
            masterable: None,
        }
    }

    #[test]
    fn item_views_expose_the_foundry_recipe_or_acquisition() {
        let catalogue = Catalogue::from_parts(
            FetchResult {
                items: vec![
                    primary("/soma", "Soma"),
                    primary("/lich", "Kuva Bramma"),
                    primary("/prisma", "Prisma Gorgon"),
                ],
                recipes: HashMap::from([(
                    "/soma".into(),
                    vec![RecipeComponent {
                        unique_name: "/ferrite".into(),
                        name: "Ferrite".into(),
                        count: 500,
                        result_count: 1,
                        components: Vec::new(),
                    }],
                )]),
                relic_drops: HashMap::new(),
                relic_rewards: HashMap::new(),
                blueprint_names: HashMap::new(),
                blueprint_results: HashMap::new(),
                wiki_reward_names: Default::default(),
                syndicate_catalog: HashMap::new(),
                vendors: Vec::new(),
                weapon_dispositions: HashMap::new(),
                nightwave_challenges: HashMap::new(),
                reward_tables: HashMap::new(),
                currency_bundles: HashMap::new(),
                bounty_challenges: HashMap::new(),
            },
            Default::default(),
            HashMap::new(),
        );
        let holdings = Holdings {
            quantities: HashMap::from([("/ferrite".into(), 300)]),
            ..Holdings::default()
        };
        let expected = FoundryView::Recipe {
            recipe: recipe(&catalogue, &holdings, "/soma"),
        };
        assert_eq!(
            item_view(&catalogue, &holdings, "/soma").foundry,
            Some(expected)
        );
        assert_eq!(
            item_view(&catalogue, &holdings, "/lich").foundry,
            Some(FoundryView::Conversion { from: "Kuva Lich" })
        );
        assert_eq!(
            item_view(&catalogue, &holdings, "/prisma").foundry,
            Some(FoundryView::Acquired)
        );
        assert_eq!(item_view(&catalogue, &holdings, "/ferrite").foundry, None);
    }

    fn relic(full_name: &str, vaulted: bool, owned: i64, reward: Option<&str>) -> RelicView {
        RelicView {
            unique_name: format!("/{full_name}"),
            tier: String::new(),
            relic_name: String::new(),
            full_name: full_name.into(),
            vaulted: Some(vaulted),
            refinements: [None, None, None, None],
            rewards: reward
                .into_iter()
                .map(|unique_name| RewardView {
                    reward: Reward {
                        unique_name: unique_name.into(),
                        item_name: String::new(),
                        rarity: "Rare",
                        ducats: None,
                        builds: None,
                        parent: None,
                    },
                    owned: false,
                    parent_complete: false,
                    complete_ignoring_forma_kuva: false,
                })
                .collect(),
            owned: RelicOwned {
                radiant: owned,
                total: owned,
                ..RelicOwned::default()
            },
            complete: false,
            complete_ignoring_forma_kuva: false,
        }
    }

    fn names(sources: &[RelicSource]) -> Vec<&str> {
        sources.iter().map(|s| s.relic.full_name.as_str()).collect()
    }

    #[test]
    fn relic_sources_list_owned_then_unvaulted_then_by_name() {
        let relics = vec![
            relic("Lith A1", true, 0, Some("/bp")),
            relic("Meso B2", false, 0, Some("/other")),
            relic("Neo C3", false, 0, Some("/bp")),
            relic("Axi D4", true, 2, Some("/bp")),
            relic("Lith A0", true, 0, Some("/bp")),
        ];

        let sources = relic_sources(relics.clone(), "/bp");
        assert_eq!(names(&sources), ["Axi D4", "Neo C3", "Lith A0", "Lith A1"]);
        assert_eq!(sources[0].rarity, "Rare");
        assert_eq!(sources[0].owned.total, 2);
        assert_eq!(sources[1].vaulted, Some(false));
        assert!(relic_sources(relics, "/nothing").is_empty());
    }
}
