//! Prime sets: each prime item with the parts it is built from that drop
//! from relics, found through its recipe rather than by name.

use std::collections::{HashMap, HashSet};

use crate::list::CatalogItem;
use crate::types::RecipeComponent;

/// Categories of items that are parts of something else, never a set.
const PART_CATEGORIES: [&str; 3] = ["Blueprints", "Parts", "Resources"];

/// One prime item and its relic parts.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PrimeSet {
    /// The prime item's name, such as "Braton Prime".
    pub name: String,
    /// The prime item itself.
    pub parent: CatalogItem,
    /// The parts in recipe order: the main blueprint and each component, or
    /// its blueprint where that is what the relics drop.
    pub parts: Vec<CatalogItem>,
}

/// Every prime item in `list` with a recipe and at least one part that drops
/// from relics, by name. A component with a recipe of its own, such as the
/// Bronco Prime in Akbronco Prime, is an item of its own and no part.
pub fn prime_sets(
    list: &[CatalogItem],
    recipes: &HashMap<String, Vec<RecipeComponent>>,
    relic_drops: &HashMap<String, Vec<String>>,
) -> Vec<PrimeSet> {
    let by_unique: HashMap<&str, &CatalogItem> =
        list.iter().map(|i| (i.unique_name.as_str(), i)).collect();
    let drops = |unique: &str| relic_drops.contains_key(unique);

    let mut sets: Vec<PrimeSet> = list
        .iter()
        .filter(|i| i.name.contains(" Prime") && !PART_CATEGORIES.contains(&i.category.as_str()))
        .filter_map(|parent| {
            let components = recipes.get(&parent.unique_name)?;
            let mut seen: HashSet<String> = HashSet::new();
            let parts: Vec<CatalogItem> = components
                .iter()
                .filter(|c| !recipes.contains_key(&c.unique_name))
                .filter_map(|c| relic_part(c, &drops))
                .filter(|u| seen.insert(u.clone()))
                .filter_map(|u| by_unique.get(u.as_str()).map(|i| (*i).clone()))
                .collect();
            (!parts.is_empty()).then(|| PrimeSet {
                name: parent.name.clone(),
                parent: parent.clone(),
                parts,
            })
        })
        .collect();
    sets.sort_by(|a, b| a.name.cmp(&b.name));
    sets.dedup_by(|a, b| a.name == b.name);
    sets
}

/// The unique name of what the relics drop for one recipe component: the
/// component itself, or the blueprint it is built from. `None` when neither
/// drops from a relic.
///
/// A component the recipe data has no blueprint for yet (a new prime before
/// the public export lists it) is matched by DE's naming of warframe parts:
/// `...ChassisComponent` is built from `...ChassisBlueprint`.
fn relic_part(c: &RecipeComponent, drops: &impl Fn(&str) -> bool) -> Option<String> {
    if drops(&c.unique_name) {
        return Some(c.unique_name.clone());
    }
    c.components
        .iter()
        .find(|sub| sub.components.is_empty() && sub.unique_name.ends_with("Blueprint"))
        .map(|bp| bp.unique_name.clone())
        .or_else(|| {
            let base = c.unique_name.strip_suffix("Component")?;
            Some(format!("{base}Blueprint"))
        })
        .filter(|bp| drops(bp))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(unique: &str, name: &str, category: &str) -> CatalogItem {
        CatalogItem {
            unique_name: unique.into(),
            name: name.into(),
            category: category.into(),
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

    fn node(unique: &str, components: Vec<RecipeComponent>) -> RecipeComponent {
        RecipeComponent {
            unique_name: unique.into(),
            name: unique.into(),
            count: 1,
            result_count: 1,
            components,
        }
    }

    #[test]
    fn a_set_holds_the_relic_parts_of_its_recipe() {
        let list = vec![
            item("/Ash", "Ash Prime", "Warframes"),
            item("/AshBlueprint", "Ash Prime Blueprint", "Blueprints"),
            item(
                "/AshChassisBlueprint",
                "Ash Prime Chassis Blueprint",
                "Blueprints",
            ),
            item("/Braton", "Braton Prime", "Primary"),
            item("/BratonBarrel", "Braton Prime Barrel", "Parts"),
            item("/BratonBlueprint", "Braton Prime Blueprint", "Blueprints"),
            item("/Akbraton", "Akbraton Prime", "Secondary"),
            item("/Citrine", "Citrine Prime", "Warframes"),
            item(
                "/CitrineChassisBlueprint",
                "Citrine Prime Chassis Blueprint",
                "Blueprints",
            ),
            item("/Kavasa", "Kavasa Prime Kubrow Collar", "Skins"),
            item("/KavasaBuckle", "Kavasa Prime Buckle", "Parts"),
            item("/Cell", "Orokin Cell", "Resources"),
            item("/Volt", "Volt", "Warframes"),
        ];
        let recipes = HashMap::from([
            (
                "/Ash".to_string(),
                vec![
                    node("/AshBlueprint", vec![]),
                    node(
                        "/AshChassis",
                        vec![node("/AshChassisBlueprint", vec![]), node("/Cell", vec![])],
                    ),
                ],
            ),
            (
                "/Braton".to_string(),
                vec![node("/BratonBarrel", vec![]), node("/Cell", vec![])],
            ),
            (
                "/Akbraton".to_string(),
                vec![node("/Braton", vec![node("/BratonBlueprint", vec![])])],
            ),
            (
                "/Citrine".to_string(),
                vec![node("/CitrineChassisComponent", vec![])],
            ),
            ("/Kavasa".to_string(), vec![node("/KavasaBuckle", vec![])]),
            ("/Volt".to_string(), vec![node("/VoltBlueprint", vec![])]),
        ]);
        let relic_drops: HashMap<String, Vec<String>> = [
            "/AshBlueprint",
            "/AshChassisBlueprint",
            "/BratonBarrel",
            "/BratonBlueprint",
            "/CitrineChassisBlueprint",
            "/KavasaBuckle",
            "/VoltBlueprint",
        ]
        .into_iter()
        .map(|u| (u.to_string(), vec!["/Relic".to_string()]))
        .collect();

        let sets = prime_sets(&list, &recipes, &relic_drops);
        let names: Vec<(&str, Vec<&str>)> = sets
            .iter()
            .map(|s| {
                (
                    s.name.as_str(),
                    s.parts.iter().map(|p| p.unique_name.as_str()).collect(),
                )
            })
            .collect();
        assert_eq!(
            names,
            vec![
                ("Ash Prime", vec!["/AshBlueprint", "/AshChassisBlueprint"]),
                ("Braton Prime", vec!["/BratonBarrel"]),
                ("Citrine Prime", vec!["/CitrineChassisBlueprint"]),
                ("Kavasa Prime Kubrow Collar", vec!["/KavasaBuckle"]),
            ],
            "resources are no parts, Volt is no prime, and Akbraton's Braton is an item of its own"
        );
    }
}
