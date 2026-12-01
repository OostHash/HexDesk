//! Recipes and prime sets with what the player owns of every part and the
//! relics that drop it.

use std::collections::HashMap;

use hexdesk_catalogue::{Catalogue, RecipeComponent};
use serde::Serialize;

use crate::summary::summarize;
use crate::{Holdings, ItemSummary};

/// Relic refinements as the end of a relic's unique name, Intact first.
const REFINEMENTS: [&str; 4] = ["Bronze", "Silver", "Gold", "Platinum"];

/// One part or resource of a recipe, with its own recipe.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecipeNode {
    pub unique_name: String,
    pub name: String,
    /// Needed per craft of the item above it.
    pub count: u32,
    /// Made per craft of this part.
    pub result_count: u32,
    /// Owned, as a part to build with.
    pub owned: i64,
    /// Every relic that drops it.
    pub relics: Vec<String>,
    /// The relics that drop it that the player owns, in any refinement.
    pub owned_relics: Vec<String>,
    pub components: Vec<RecipeNode>,
}

/// A prime part with what the player owns of it and the relics that drop it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetPart {
    #[serde(flatten)]
    pub summary: ItemSummary,
    /// Every relic that drops it.
    pub relics: Vec<String>,
    /// The relics that drop it that the player owns, in any refinement.
    pub owned_relics: Vec<String>,
}

/// A prime item with its relic parts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetSummary {
    /// "Braton Prime".
    pub name: String,
    pub parent: ItemSummary,
    pub parts: Vec<SetPart>,
    /// The warframe.market slug of the whole set; `None` when the market
    /// does not list it.
    pub set_market_slug: Option<String>,
}

/// The relics that drop each part, named.
pub struct Relics<'a> {
    drops: &'a HashMap<String, Vec<String>>,
    names: HashMap<&'a str, &'a str>,
}

impl<'a> Relics<'a> {
    pub fn new(catalogue: &'a Catalogue) -> Relics<'a> {
        Relics {
            drops: &catalogue.relic_drops,
            names: catalogue
                .list
                .iter()
                .filter(|i| i.category == "Relics")
                .map(|i| (i.unique_name.as_str(), i.name.as_str()))
                .collect(),
        }
    }

    fn name(&self, relic: &str) -> String {
        match self.names.get(relic) {
            Some(name) => (*name).to_string(),
            None => relic.rsplit('/').next().unwrap_or(relic).to_string(),
        }
    }

    /// Every relic that drops `part`, without duplicates, in drop order.
    pub fn all(&self, part: &str) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for relic in self.drops.get(part).into_iter().flatten() {
            let name = self.name(relic);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The relics that drop `part` that the player owns in any refinement,
    /// each named by the first refinement owned.
    pub fn owned(&self, part: &str, holdings: &Holdings) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for relic in self.drops.get(part).into_iter().flatten() {
            let base = REFINEMENTS
                .iter()
                .find_map(|r| relic.strip_suffix(r))
                .unwrap_or(relic);
            let Some(owned) = REFINEMENTS
                .iter()
                .map(|r| format!("{base}{r}"))
                .find(|path| holdings.usable(path) > 0)
            else {
                continue;
            };
            let name = match self.names.get(owned.as_str()) {
                Some(name) => (*name).to_string(),
                None => self.name(relic),
            };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }
}

/// The recipe of `parent`, every part with what is owned of it.
pub fn recipe(catalogue: &Catalogue, holdings: &Holdings, parent: &str) -> Vec<RecipeNode> {
    let relics = Relics::new(catalogue);
    catalogue
        .recipes
        .get(parent)
        .map(|components| nodes(components, holdings, &relics))
        .unwrap_or_default()
}

fn nodes(components: &[RecipeComponent], holdings: &Holdings, relics: &Relics) -> Vec<RecipeNode> {
    components
        .iter()
        .map(|c| RecipeNode {
            unique_name: c.unique_name.clone(),
            name: c.name.clone(),
            count: c.count,
            result_count: c.result_count,
            owned: holdings.usable(&c.unique_name),
            relics: relics.all(&c.unique_name),
            owned_relics: relics.owned(&c.unique_name, holdings),
            components: nodes(&c.components, holdings, relics),
        })
        .collect()
}

/// Every prime set with what the player owns of the prime and its parts.
/// `slugs` holds the market slug of each item the market lists, and
/// `set_slugs` the slug of each prime's set, by the prime's unique name.
pub fn set_summaries(
    catalogue: &Catalogue,
    holdings: &Holdings,
    slugs: &HashMap<String, String>,
    set_slugs: &HashMap<String, String>,
) -> Vec<SetSummary> {
    let relics = Relics::new(catalogue);
    catalogue
        .prime_sets()
        .into_iter()
        .map(|set| SetSummary {
            name: set.name,
            set_market_slug: set_slugs.get(&set.parent.unique_name).cloned(),
            parent: summarize(set.parent, holdings, slugs),
            parts: set
                .parts
                .into_iter()
                .map(|part| {
                    let id = part.unique_name.clone();
                    SetPart {
                        summary: summarize(part, holdings, slugs),
                        relics: relics.all(&id),
                        owned_relics: relics.owned(&id, holdings),
                    }
                })
                .collect(),
        })
        .collect()
}
