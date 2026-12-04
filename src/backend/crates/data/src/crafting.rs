//! Recipes and prime sets with what the player owns of every part and the
//! relics that drop it.

use std::collections::{BTreeMap, HashMap};

use hexdesk_catalogue::{Catalogue, RecipeComponent};
use serde::Serialize;

use crate::needs::{self, Need, NodeStatus, PartStatus, TrackedStatus};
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
    /// How far the player is with it, through its own recipe.
    pub status: NodeStatus,
    /// Whether the part itself, or else its blueprint, is owned.
    pub part: PartStatus,
    pub components: Vec<RecipeNode>,
}

/// The recipe of an item, with what the player owns and still needs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recipe {
    /// The direct parts; a part listed twice is one part with the counts
    /// added.
    pub components: Vec<RecipeNode>,
    /// The item can be built and is not owned yet: every direct part is
    /// there.
    pub ready: bool,
    /// Everything short across the whole tree, leaves and intermediates.
    pub shopping: Vec<Need>,
    /// What the item still takes when tracked: parts owned none of broken
    /// down into their own recipe.
    pub tracked: Vec<Need>,
    pub tracked_status: TrackedStatus,
}

/// A prime part with what the player owns of it and the relics that drop it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetPart {
    #[serde(flatten)]
    pub summary: ItemSummary,
    /// Copies one set needs, through the whole recipe (Aksomati Prime: 2×
    /// Barrel). The most any prime's recipe needs, so a part shared between
    /// primes counts what the hungriest one takes.
    pub required: i64,
    /// Owned copies that go into one set: `owned`, at most `required`.
    pub in_set: i64,
    /// Owned copies above what one set needs.
    pub spare: i64,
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
    /// Parts with at least one copy owned.
    pub owned_parts: usize,
    /// Every part has at least one copy owned.
    pub complete: bool,
    /// Some part has more copies than one set needs.
    pub has_spares: bool,
    /// Ducats of every owned copy of the parts.
    pub ducats: i64,
    /// Ducats of the copies above what one set needs.
    pub spare_ducats: i64,
    /// The Prime Sets navigator entry: see [`set_group`].
    pub group: &'static str,
}

/// Built-item categories that have their own Prime Sets navigator entry.
const SET_GROUPS: [&str; 6] = [
    "Warframes",
    "Primary",
    "Secondary",
    "Melee",
    "Companions",
    "Archwing",
];

/// The Prime Sets navigator entry of a set: the category of the item it
/// builds, or "other" for a category without its own entry.
pub fn set_group(category: &str) -> &'static str {
    SET_GROUPS
        .iter()
        .find(|group| **group == category)
        .copied()
        .unwrap_or("other")
}

/// Sets per Prime Sets navigator entry, and the ducats in owned parts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SetCounts {
    /// Sets with at least one part owned, per group; `all` counts every set.
    /// A group without such sets is absent.
    pub with_parts: BTreeMap<String, u32>,
    /// Sets per group; `all` counts every set.
    pub total: BTreeMap<String, u32>,
    /// Ducats of every owned copy of every set's parts.
    pub ducats: i64,
    /// Ducats of the copies above what one set needs.
    pub spare_ducats: i64,
}

/// The navigator counts and ducat totals of `sets`.
pub fn set_counts(sets: &[SetSummary]) -> SetCounts {
    let mut counts = SetCounts::default();
    for set in sets {
        for group in ["all", set.group] {
            *counts.total.entry(group.to_string()).or_insert(0) += 1;
            if set.owned_parts > 0 {
                *counts.with_parts.entry(group.to_string()).or_insert(0) += 1;
            }
        }
        counts.ducats += set.ducats;
        counts.spare_ducats += set.spare_ducats;
    }
    counts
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

/// The recipe of `parent`, every part with what is owned of it, and what
/// the item still takes. Empty when the catalogue has no recipe for it.
pub fn recipe(catalogue: &Catalogue, holdings: &Holdings, parent: &str) -> Recipe {
    let relics = Relics::new(catalogue);
    let components = catalogue
        .recipes
        .get(parent)
        .map(|components| nodes(components, holdings, &relics))
        .unwrap_or_default();
    let tracked = needs::tracked(parent, &components);
    let owned = if holdings.subsumed.contains(parent) {
        0
    } else {
        holdings.owned(parent)
    };
    Recipe {
        ready: owned == 0 && needs::has_all_parts(&components),
        shopping: needs::shopping(&components),
        tracked_status: needs::tracked_status(owned, &components, &tracked),
        tracked,
        components,
    }
}

fn nodes(components: &[RecipeComponent], holdings: &Holdings, relics: &Relics) -> Vec<RecipeNode> {
    let merged = needs::merge(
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
                status: NodeStatus::Missing,
                part: PartStatus::None,
                components: nodes(&c.components, holdings, relics),
            })
            .collect(),
    );
    merged
        .into_iter()
        .map(|mut node| {
            node.status = needs::node_status(node.owned, node.count, &node.components);
            node.part = needs::part_status(node.owned, node.count, &node.components);
            node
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
    let sets = catalogue.prime_sets();
    let required = required_counts(
        sets.iter()
            .filter_map(|set| catalogue.recipes.get(&set.parent.unique_name))
            .map(Vec::as_slice),
    );
    sets.into_iter()
        .map(|set| {
            let parts: Vec<SetPart> = set
                .parts
                .into_iter()
                .map(|part| {
                    let id = part.unique_name.clone();
                    let summary = summarize(part, holdings, slugs);
                    let required = required.get(&id).copied().unwrap_or(1);
                    SetPart {
                        required,
                        in_set: summary.owned.min(required),
                        spare: (summary.owned - required).max(0),
                        summary,
                        relics: relics.all(&id),
                        owned_relics: relics.owned(&id, holdings),
                    }
                })
                .collect();
            let ducats_of = |p: &SetPart| i64::from(p.summary.item.ducats.unwrap_or(0));
            let owned_parts = parts.iter().filter(|p| p.summary.owned > 0).count();
            SetSummary {
                name: set.name,
                group: set_group(&set.parent.category),
                set_market_slug: set_slugs.get(&set.parent.unique_name).cloned(),
                parent: summarize(set.parent, holdings, slugs),
                owned_parts,
                complete: owned_parts == parts.len(),
                has_spares: parts.iter().any(|p| p.spare > 0),
                ducats: parts.iter().map(|p| ducats_of(p) * p.summary.owned).sum(),
                spare_ducats: parts.iter().map(|p| ducats_of(p) * p.spare).sum(),
                parts,
            }
        })
        .collect()
}

/// The most of each item that any of `recipes` needs for one craft, through
/// the whole tree, by unique name.
fn required_counts<'a>(
    recipes: impl IntoIterator<Item = &'a [RecipeComponent]>,
) -> HashMap<String, i64> {
    fn walk(components: &[RecipeComponent], crafts: i64, out: &mut HashMap<String, i64>) {
        for c in components {
            let total = i64::from(c.count) * crafts;
            let entry = out.entry(c.unique_name.clone()).or_insert(0);
            *entry = (*entry).max(total);
            walk(&c.components, total, out);
        }
    }
    let mut out = HashMap::new();
    for recipe in recipes {
        walk(recipe, 1, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn component(id: &str, count: u32, components: Vec<RecipeComponent>) -> RecipeComponent {
        RecipeComponent {
            unique_name: id.to_string(),
            name: id.to_string(),
            count,
            result_count: 1,
            components,
        }
    }

    #[test]
    fn required_counts_take_the_most_any_recipe_needs() {
        let a = vec![component(
            "/barrel",
            2,
            vec![component("/barrelBp", 1, vec![])],
        )];
        let b = vec![component("/barrel", 1, vec![])];
        let counts = required_counts([a.as_slice(), b.as_slice()]);
        assert_eq!(counts["/barrel"], 2);
        assert_eq!(counts["/barrelBp"], 2);
    }

    #[test]
    fn sets_group_by_the_built_items_category() {
        assert_eq!(set_group("Warframes"), "Warframes");
        assert_eq!(set_group("Secondary"), "Secondary");
        assert_eq!(set_group("Skins"), "other");
    }

    #[test]
    fn set_counts_count_groups_and_ducats() {
        let set =
            |group: &'static str, owned_parts: usize, ducats: i64, spare_ducats: i64| SetSummary {
                name: String::new(),
                parent: crate::summary::summarize(
                    hexdesk_catalogue::CatalogItem {
                        unique_name: "/parent".into(),
                        name: "Parent".into(),
                        category: group.into(),
                        image_name: None,
                        vaulted: None,
                        ducats: None,
                        mastery_req: None,
                        max_level_cap: None,
                        masterable: None,
                        tradeable_wfm: None,
                        source_type: None,
                    },
                    &Holdings::default(),
                    &HashMap::new(),
                ),
                parts: Vec::new(),
                set_market_slug: None,
                owned_parts,
                complete: false,
                has_spares: spare_ducats > 0,
                ducats,
                spare_ducats,
                group,
            };
        let counts = set_counts(&[
            set("Warframes", 2, 90, 45),
            set("Secondary", 0, 0, 0),
            set("other", 1, 15, 0),
        ]);
        assert_eq!(counts.total["all"], 3);
        assert_eq!(counts.total["Warframes"], 1);
        assert_eq!(counts.total["Secondary"], 1);
        assert_eq!(counts.with_parts["all"], 2);
        assert_eq!(counts.with_parts.get("Secondary"), None);
        assert_eq!(counts.with_parts["other"], 1);
        assert_eq!((counts.ducats, counts.spare_ducats), (105, 45));
    }
}
