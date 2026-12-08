//! The Foundry's rules about craftable items: which ones a Foundry job is
//! building, which ones are not built at all, and how far each category is
//! collected.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use hexdesk_catalogue::rules::is_forma_or_kuva;
use hexdesk_catalogue::RecipeComponent;
use serde::Serialize;

use crate::ItemSummary;

/// A craftable item with what the player owns of it, for the Foundry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CraftableItem {
    #[serde(flatten)]
    pub summary: ItemSummary,
    /// What the item is converted from instead of built ("Kuva Lich",
    /// "Tenet Sister"); `None` for an item built in the Foundry.
    pub converted_from: Option<&'static str>,
    /// Forma or Kuva, which the Foundry can count as owned
    /// ([`hexdesk_catalogue::rules::is_forma_or_kuva`]).
    pub forma_or_kuva: bool,
}

/// The craftable item of `summary`.
pub fn craftable_item(summary: ItemSummary) -> CraftableItem {
    CraftableItem {
        converted_from: converted_from(&summary.item.name),
        forma_or_kuva: is_forma_or_kuva(&summary.item.name),
        summary,
    }
}

/// Kuva and Tenet weapons come from converting a Kuva Lich or a Tenet
/// Sister, not from a blueprint.
pub(crate) fn converted_from(name: &str) -> Option<&'static str> {
    if name.starts_with("Kuva ") {
        Some("Kuva Lich")
    } else if name.starts_with("Tenet ") {
        Some("Tenet Sister")
    } else {
        None
    }
}

/// The items Foundry `jobs` are building, by unique name. The game reports a
/// job under the blueprint's path, and the blueprint can be any of the
/// recipe's direct components: the catalogue does not list it first. A
/// component part such as `NarinHelmetComponent` is not the item's blueprint.
/// A job can also name the item itself.
pub fn building_items<'a>(
    jobs: impl IntoIterator<Item = &'a str>,
    recipes: &HashMap<String, Vec<RecipeComponent>>,
) -> BTreeSet<String> {
    let jobs: BTreeSet<&str> = jobs.into_iter().collect();
    let mut building: BTreeSet<String> = jobs.iter().map(|job| (*job).to_string()).collect();
    for (item, components) in recipes {
        let built = components
            .iter()
            .any(|c| c.unique_name.ends_with("Blueprint") && jobs.contains(c.unique_name.as_str()));
        if built {
            building.insert(item.clone());
        }
    }
    building
}

/// Collected and total items of one category.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

/// Collected and total craftable items per category, and `All` for every
/// item.
pub fn foundry_progress(items: &[ItemSummary]) -> BTreeMap<String, Progress> {
    let mut progress: BTreeMap<String, Progress> =
        BTreeMap::from([("All".to_string(), Progress::default())]);
    for item in items {
        for key in ["All", item.item.category.as_str()] {
            let entry = progress.entry(key.to_string()).or_default();
            entry.total += 1;
            entry.done += u32::from(item.collected);
        }
    }
    progress
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{summary::summarize, Holdings};
    use hexdesk_catalogue::CatalogItem;

    fn component(unique_name: &str) -> RecipeComponent {
        RecipeComponent {
            unique_name: unique_name.into(),
            name: String::new(),
            count: 1,
            result_count: 1,
            components: Vec::new(),
        }
    }

    fn item(unique_name: &str, name: &str, category: &str) -> CatalogItem {
        CatalogItem {
            unique_name: unique_name.into(),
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

    #[test]
    fn a_job_builds_the_item_of_its_blueprint_or_itself() {
        let wyrm = "/Lotus/Types/Sentinels/SentinelPowersuits/WyrmPowerSuit";
        let narin = "/Lotus/Powersuits/Narin/Narin";
        let mios = "/Lotus/Weapons/ClanTech/Bio/BioWeapon";
        let recipes = HashMap::from([
            (
                wyrm.to_string(),
                vec![
                    component("/Lotus/Types/Items/MiscItems/Morphic"),
                    component("/Lotus/Types/Recipes/SentinelRecipes/WyrmSentinelBlueprint"),
                ],
            ),
            (
                narin.to_string(),
                vec![
                    component("/Lotus/Types/Recipes/WarframeRecipes/NarinBlueprint"),
                    component("/Lotus/Types/Recipes/WarframeRecipes/NarinHelmetComponent"),
                ],
            ),
            (
                mios.to_string(),
                vec![component("/Lotus/Weapons/ClanTech/Bio/MiosBlueprint")],
            ),
        ]);
        let building = |jobs: &[&str]| building_items(jobs.iter().copied(), &recipes);

        assert!(
            building(&["/Lotus/Types/Recipes/SentinelRecipes/WyrmSentinelBlueprint"])
                .contains(wyrm)
        );
        assert!(building(&[wyrm]).contains(wyrm), "the job names the item");
        assert!(
            !building(&["/Lotus/Types/Recipes/SentinelRecipes/ShadeSentinelBlueprint"])
                .contains(wyrm)
        );
        assert!(
            !building(&["/Lotus/Types/Recipes/WarframeRecipes/NarinHelmetComponent"])
                .contains(narin),
            "a component part is not the item's blueprint"
        );
        assert!(building(&["/Lotus/Types/Recipes/WarframeRecipes/NarinBlueprint"]).contains(narin));
        assert!(building(&["/Lotus/Weapons/ClanTech/Bio/MiosBlueprint"]).contains(mios));
    }

    #[test]
    fn lich_and_sister_weapons_are_converted_not_built() {
        assert_eq!(converted_from("Kuva Bramma"), Some("Kuva Lich"));
        assert_eq!(converted_from("Tenet Envoy"), Some("Tenet Sister"));
        assert_eq!(converted_from("Braton Prime"), None);
    }

    #[test]
    fn progress_counts_collected_items_per_category() {
        let holdings = Holdings {
            quantities: HashMap::from([("/a".to_string(), 1)]),
            ..Holdings::default()
        };
        let items: Vec<ItemSummary> = [
            item("/a", "A", "Warframes"),
            item("/b", "B", "Warframes"),
            item("/c", "C", "Primary"),
        ]
        .into_iter()
        .map(|i| summarize(i, &holdings, &HashMap::new()))
        .collect();

        let progress = foundry_progress(&items);
        assert_eq!(progress["All"], Progress { done: 1, total: 3 });
        assert_eq!(progress["Warframes"], Progress { done: 1, total: 2 });
        assert_eq!(progress["Primary"], Progress { done: 0, total: 1 });
        assert_eq!(foundry_progress(&[])["All"], Progress::default());
    }
}
