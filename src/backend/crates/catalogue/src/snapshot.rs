//! One catalogue snapshot: everything a catalogue build produces, built and
//! published as a whole so a reader never sees parts of two builds.

use std::collections::{HashMap, HashSet};

use hexdesk_items::Index;
use hexdesk_model::{BountyChallenge, ItemIndex, NameMatch, NightwaveChallenge};
use serde_json::Value;

use crate::build::{build, Bodies};
use crate::corrections::CorrectionEntry;
use crate::list::{acquired_foundry_weapon, build_list, craftable_list, weapon_list, CatalogItem};
use crate::rules::patch_items;
use crate::sources::rewards::{currency_reward, spelled};
use crate::types::{
    CurrencyBundle, FetchResult, RecipeComponent, RelicReward, SyndicateOffer, TableReward, Vendor,
    WfcdItem,
};

/// The WFCD category files the details index is built from: mods, arcanes,
/// gear, and the other items the item window shows.
pub const DETAIL_CATEGORIES: [&str; 17] = [
    "Mods",
    "Arcanes",
    "Primary",
    "Secondary",
    "Melee",
    "Arch-Gun",
    "Arch-Melee",
    "SentinelWeapons",
    "Warframes",
    "Archwing",
    "Pets",
    "Sentinels",
    "Resources",
    "Misc",
    "Gear",
    "Fish",
    "Railjack",
];

/// The catalogue as one value.
#[derive(Debug, Clone)]
pub struct Catalogue {
    /// The items with names and categories patched and known aliases merged.
    pub items: Vec<WfcdItem>,
    /// The list the screens show, without the player's path-inferred
    /// blueprints (see [`crate::owned_blueprints`]).
    pub list: Vec<CatalogItem>,
    /// parent unique_name → what it is crafted from.
    pub recipes: HashMap<String, Vec<RecipeComponent>>,
    /// component unique_name → the relics that drop it.
    pub relic_drops: HashMap<String, Vec<String>>,
    /// relic unique_name or display name → its rewards.
    pub relic_rewards: HashMap<String, Vec<RelicReward>>,
    /// blueprint unique_name → (display name, ducats).
    pub blueprint_names: HashMap<String, (String, Option<u32>)>,
    /// blueprint unique_name → what it crafts.
    pub blueprint_results: HashMap<String, String>,
    /// Lower-cased relic reward names from the wiki.
    pub wiki_reward_names: HashSet<String>,
    /// syndicate name → what its store sells.
    pub syndicate_catalog: HashMap<String, Vec<SyndicateOffer>>,
    /// The vendors HexDesk shows, and what they sell.
    pub vendors: Vec<Vendor>,
    /// weapon unique_name → riven disposition.
    pub weapon_dispositions: HashMap<String, f32>,
    /// challenge path → its name, task and standing.
    pub nightwave_challenges: HashMap<String, NightwaveChallenge>,
    /// reward table path → the rewards of each of its parts. The tables of
    /// The Descendia have the title of the official drop tables instead.
    pub reward_tables: HashMap<String, Vec<Vec<TableReward>>>,
    /// bundle path → the credits or Endo it gives.
    pub currency_bundles: HashMap<String, CurrencyBundle>,
    /// challenge path → its name and task, for the mission bounties.
    pub bounty_challenges: HashMap<String, BountyChallenge>,
    /// Details of the items of [`DETAIL_CATEGORIES`].
    pub details: Index,
    /// The corrections the lists were built with.
    pub corrections: HashMap<String, CorrectionEntry>,
}

impl Catalogue {
    /// Builds the snapshot from the source bodies, the wiki reward names and
    /// the corrections. Fails when the WFCD categories hold no usable item.
    pub fn build(
        bodies: Bodies<'_>,
        wiki_reward_names: HashSet<String>,
        corrections: HashMap<String, CorrectionEntry>,
    ) -> Result<Catalogue, String> {
        let mut result = build(bodies)?;
        result.wiki_reward_names = wiki_reward_names;
        let details = details_index(bodies.categories);
        Ok(Catalogue::from_parts(result, details, corrections))
    }

    /// The snapshot of a build result and a details index.
    pub fn from_parts(
        result: FetchResult,
        details: Index,
        corrections: HashMap<String, CorrectionEntry>,
    ) -> Catalogue {
        let items = patch_items(result.items);
        let list = build_list(&items, &result.blueprint_names, &corrections);
        Catalogue {
            items,
            list,
            recipes: result.recipes,
            relic_drops: result.relic_drops,
            relic_rewards: result.relic_rewards,
            blueprint_names: result.blueprint_names,
            blueprint_results: result.blueprint_results,
            wiki_reward_names: result.wiki_reward_names,
            syndicate_catalog: result.syndicate_catalog,
            vendors: result.vendors,
            weapon_dispositions: result.weapon_dispositions,
            nightwave_challenges: result.nightwave_challenges,
            reward_tables: result.reward_tables,
            currency_bundles: result.currency_bundles,
            bounty_challenges: result.bounty_challenges,
            details,
            corrections,
        }
    }

    /// The build result the snapshot holds, to store it. A snapshot made
    /// from it again with [`Catalogue::from_parts`] equals this one: the
    /// patches and alias merging give the same items when run twice.
    pub fn stored(&self) -> FetchResult {
        FetchResult {
            items: self.items.clone(),
            recipes: self.recipes.clone(),
            relic_drops: self.relic_drops.clone(),
            relic_rewards: self.relic_rewards.clone(),
            blueprint_names: self.blueprint_names.clone(),
            blueprint_results: self.blueprint_results.clone(),
            wiki_reward_names: self.wiki_reward_names.clone(),
            syndicate_catalog: self.syndicate_catalog.clone(),
            vendors: self.vendors.clone(),
            weapon_dispositions: self.weapon_dispositions.clone(),
            nightwave_challenges: self.nightwave_challenges.clone(),
            reward_tables: self.reward_tables.clone(),
            currency_bundles: self.currency_bundles.clone(),
            bounty_challenges: self.bounty_challenges.clone(),
        }
    }

    /// `count` times the item or bundle `path` as a certain reward. A bundle
    /// becomes the credits or Endo it gives. Anything else is named after its
    /// path; [`Catalogue::items`] can have a better name.
    pub fn certain_reward(&self, path: &str, count: u32) -> TableReward {
        currency_reward(path, count, 1.0, &self.currency_bundles).unwrap_or_else(|| TableReward {
            unique_name: path.to_string(),
            name: spelled(path),
            category: None,
            count,
            chance: 1.0,
        })
    }

    /// See [`crate::relic_list`].
    pub fn relics(&self) -> Vec<crate::Relic> {
        crate::relic_list(&self.items, &self.relic_rewards, &self.recipes)
    }

    /// See [`crate::prime_sets`].
    pub fn prime_sets(&self) -> Vec<crate::PrimeSet> {
        crate::prime_sets(&self.list, &self.recipes, &self.relic_drops)
    }

    /// See [`crate::weapon_list`].
    pub fn weapons(&self) -> Vec<CatalogItem> {
        weapon_list(&self.items, &self.corrections)
    }

    /// See [`crate::craftable_list`].
    pub fn craftable(&self) -> Vec<CatalogItem> {
        let recipe_keys: HashSet<String> = self.recipes.keys().cloned().collect();
        craftable_list(&self.items, &recipe_keys, &self.corrections)
    }

    /// The Foundry entry for a weapon acquired without a recipe.
    pub fn acquired_foundry_weapon(&self, unique_name: &str) -> Option<CatalogItem> {
        if self.recipes.contains_key(unique_name) {
            return None;
        }
        let item = self
            .items
            .iter()
            .find(|item| item.unique_name == unique_name)?;
        acquired_foundry_weapon(item, self.corrections.get(unique_name))
    }

    /// Resolves a display name to catalogue identity, case-insensitively.
    pub fn resolve_name(&self, name: &str) -> NameMatch {
        ItemIndex::new(
            self.items
                .iter()
                .map(|item| (item.unique_name.as_str(), item.name.as_str())),
        )
        .resolve_name(name)
    }
}

/// The details index of the [`DETAIL_CATEGORIES`] files among `categories`. A missing file leaves its items out.
pub fn details_index(categories: &[(&str, &Value)]) -> Index {
    let file = |name: &str| categories.iter().find(|(c, _)| *c == name).map(|(_, v)| *v);
    let mut index = Index::from_values(file("Mods"), file("Arcanes"));
    for category in &DETAIL_CATEGORIES[2..] {
        if let Some(body) = file(category) {
            index.add_category(category, body);
        }
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_details_index_covers_the_detail_categories_only() {
        let mods = json!([{ "uniqueName": "/Mods/Serration", "name": "Serration" }]);
        let primary = json!([{ "uniqueName": "/Weapons/Braton", "name": "Braton" }]);
        let misc = json!([{ "uniqueName": "/Misc/Thing", "name": "Thing" }]);
        let glyphs = json!([{ "uniqueName": "/Glyphs/One", "name": "One" }]);
        let index = details_index(&[
            ("Mods", &mods),
            ("Primary", &primary),
            ("Misc", &misc),
            ("Glyphs", &glyphs),
        ]);
        assert!(index.get("/Mods/Serration").is_some());
        assert!(index.get("/Weapons/Braton").is_some());
        assert!(index.get("/Misc/Thing").is_some());
        assert!(index.get("/Glyphs/One").is_none());
        assert!(details_index(&[]).is_empty());
    }
}
