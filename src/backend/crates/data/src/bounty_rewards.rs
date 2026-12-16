//! What each stage of a bounty can give, and which of it the player misses.

use std::collections::HashMap;

use hexdesk_catalogue::{Catalogue, TableReward, WfcdItem};
use hexdesk_model::ItemId;
use serde::Serialize;

use crate::relics::DONE_RANK;
use crate::Holdings;

/// A bounty's reward table has four parts, shared by bounties with three, four
/// and five stages: the first stage, the second and any third before the last,
/// the fourth of five, and the last.
const PARTS: usize = 4;

/// Which stages of a bounty with `stages` stages give the rewards of a part,
/// or `None` when it has no such stage. With another number of stages the
/// parts are named by their place.
fn stage_name(part: usize, stages: usize) -> Option<String> {
    let name = match (part, stages) {
        (0, _) => "Stage 1".to_string(),
        (1, 3) => "Stage 2".to_string(),
        (1, 4 | 5) => "Stages 2 and 3".to_string(),
        (1, _) => "Middle stages".to_string(),
        (2, 3 | 4) => return None,
        (2, 5) => "Stage 4".to_string(),
        (2, _) => "Stage 4 of 5".to_string(),
        (_, 3..=5) => format!("Stage {stages} (final)"),
        _ => "Final stage".to_string(),
    };
    Some(name)
}

/// The rewards of one part of a bounty's reward table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BountyStage {
    pub name: String,
    pub rewards: Vec<BountyReward>,
}

/// One reward of a bounty.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BountyReward {
    #[serde(flatten)]
    pub reward: TableReward,
    /// The player does not have it yet and still needs it. Never set for
    /// resources and currencies, or without inventory data.
    pub missing: bool,
}

/// An item an activity gives or can give.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PossibleReward {
    pub unique_name: String,
    pub name: String,
    /// `None` when the catalogue does not list the item.
    pub category: Option<String>,
    pub count: u32,
    /// The chance, 0 to 1; `None` when it is not known, depends on the
    /// player's choice, or when it is what the player gets.
    pub chance: Option<f64>,
    /// See [`BountyReward::missing`].
    pub missing: bool,
}

impl PossibleReward {
    pub(crate) fn drawn(BountyReward { reward, missing }: BountyReward) -> PossibleReward {
        PossibleReward {
            unique_name: reward.unique_name,
            name: reward.name,
            category: reward.category,
            count: reward.count,
            chance: Some(reward.chance),
            missing,
        }
    }
}

/// The reward tables of the activities, joined with what the player owns.
pub struct BountyRewards<'a> {
    pub(crate) catalogue: &'a Catalogue,
    holdings: &'a Holdings,
    pub(crate) items: HashMap<&'a str, &'a WfcdItem>,
    /// A blueprint or part → the weapon, warframe or other item with mastery
    /// it is for.
    equipment: HashMap<&'a str, &'a str>,
}

impl<'a> BountyRewards<'a> {
    pub fn new(catalogue: &'a Catalogue, holdings: &'a Holdings) -> BountyRewards<'a> {
        let items: HashMap<&str, &WfcdItem> = catalogue
            .items
            .iter()
            .map(|item| (item.unique_name.as_str(), item))
            .collect();
        let mut built: Vec<_> = catalogue
            .recipes
            .iter()
            .filter(|(item, _)| {
                items
                    .get(item.as_str())
                    .is_some_and(|item| item.masterable == Some(true))
            })
            .collect();
        // Sorted, so a part of two items always gets the same one.
        built.sort_by(|a, b| a.0.cmp(b.0));
        let mut equipment = HashMap::new();
        for (item, components) in built {
            for component in components {
                equipment
                    .entry(component.unique_name.as_str())
                    .or_insert(item.as_str());
            }
        }
        BountyRewards {
            catalogue,
            holdings,
            items,
            equipment,
        }
    }

    /// The rewards per stage of a bounty with the reward table `table` and
    /// `stages` stages, 0 when that is not known. `None` when the table is
    /// not known.
    pub fn stages(&self, table: &str, stages: usize) -> Option<Vec<BountyStage>> {
        let parts = self.catalogue.reward_tables.get(table)?;
        let rewards = parts
            .iter()
            .enumerate()
            .filter_map(|(part, rewards)| {
                let name = match parts.len() {
                    PARTS => stage_name(part, stages)?,
                    1 => "Rewards".to_string(),
                    _ => format!("Stage {}", part + 1),
                };
                Some(BountyStage {
                    name,
                    rewards: rewards.iter().map(|reward| self.reward(reward)).collect(),
                })
            })
            .collect();
        Some(rewards)
    }

    /// `reward` with its name and category from the catalogue, and whether the
    /// player misses it.
    pub(crate) fn reward(&self, reward: &TableReward) -> BountyReward {
        let mut reward = reward.clone();
        if let Some(item) = self.items.get(reward.unique_name.as_str()) {
            reward.name = item.name.clone();
            reward.category = Some(item.category.clone());
        }
        BountyReward {
            missing: self.is_missing(&reward),
            reward,
        }
    }

    /// `count` times the item or bundle `path`, without a chance.
    pub(crate) fn given(&self, path: &str, count: u32) -> PossibleReward {
        PossibleReward {
            chance: None,
            ..PossibleReward::drawn(self.reward(&self.catalogue.certain_reward(path, count)))
        }
    }

    /// Every item of `items`, given by its path and amount, without a chance.
    pub(crate) fn given_all(&self, items: &[(String, u32)]) -> Vec<PossibleReward> {
        items
            .iter()
            .map(|(path, count)| self.given(ItemId::from_path(path).as_str(), *count))
            .collect()
    }

    /// Whether the player misses a reward: a mod or arcane without a copy, or
    /// a blueprint or part that is not owned, for an item that is not owned
    /// or mastered either. Anything else is never missing, nor is a veiled
    /// riven, which stops being one once it is unveiled.
    fn is_missing(&self, reward: &TableReward) -> bool {
        // Without inventory data every item would seem to be missing.
        if self.holdings.quantities.is_empty() {
            return false;
        }
        let path = reward.unique_name.as_str();
        let owned = |path: &str| self.holdings.quantity(path) > 0;
        if owned(path) || path.contains("/Mods/Randomized/") {
            return false;
        }
        match reward.category.as_deref() {
            Some("Mods" | "Arcanes") => return true,
            // Many resources are a component of one item or another.
            Some("Blueprints" | "Parts") | None => {}
            Some(_) => return false,
        }
        let Some(goal) = self.goal(path) else {
            return false;
        };
        let built = self.catalogue.blueprint_results.get(path);
        let mastered = self.holdings.mastery.get(goal).copied().unwrap_or(0) >= DONE_RANK;
        !(mastered || owned(goal) || built.is_some_and(|built| owned(built)))
    }

    /// The weapon, warframe or other item with mastery a blueprint or part is
    /// for. `None` for anything else.
    pub(crate) fn goal(&self, path: &str) -> Option<&str> {
        let built = self.catalogue.blueprint_results.get(path);
        let is_equipment = |path: &str| {
            self.items
                .get(path)
                .is_some_and(|item| item.masterable == Some(true))
        };
        let is_part = |path: &str| {
            self.items
                .get(path)
                .is_none_or(|item| item.category == "Parts")
        };
        match built {
            Some(built) if is_equipment(built) => Some(built.as_str()),
            // A resource such as Forma is a component of weapons too.
            Some(built) if !is_part(built) => None,
            Some(built) => self.equipment.get(built.as_str()).copied(),
            None => self.equipment.get(path).copied(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use hexdesk_catalogue::{FetchResult, RecipeComponent};

    use super::*;

    const TABLE: &str = "/Table";

    fn reward(path: &str) -> TableReward {
        TableReward {
            unique_name: path.to_string(),
            name: path.to_string(),
            category: None,
            count: 1,
            chance: 1.0,
        }
    }

    pub(crate) fn item(path: &str, category: &str, masterable: Option<bool>) -> WfcdItem {
        WfcdItem {
            name: path.trim_start_matches('/').to_string(),
            unique_name: path.to_string(),
            category: category.to_string(),
            item_type: String::new(),
            product_category: String::new(),
            image_name: None,
            vaulted: None,
            ducats: None,
            mastery_req: None,
            omega_attenuation: None,
            fusion_limit: None,
            max_level_cap: None,
            tradable: None,
            masterable,
        }
    }

    pub(crate) fn component(path: &str) -> RecipeComponent {
        RecipeComponent {
            unique_name: path.to_string(),
            name: path.to_string(),
            count: 1,
            result_count: 1,
            components: Vec::new(),
        }
    }

    /// A build result with only these items.
    pub(crate) fn result(items: Vec<WfcdItem>) -> FetchResult {
        FetchResult {
            items,
            recipes: HashMap::new(),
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
        }
    }

    /// A catalogue with Gara, a weapon with a part, an ephemera, and one
    /// table with these parts.
    fn catalogue(parts: Vec<Vec<TableReward>>) -> Catalogue {
        let mut result = result(vec![
            item("/Gara", "Warframes", Some(true)),
            item("/GaraChassisBlueprint", "Blueprints", None),
            item("/Furax", "Melee", Some(true)),
            item("/FuraxBlueprint", "Blueprints", None),
            item("/FuraxGauntlet", "Parts", None),
            item("/Ephemera", "Skins", None),
            item("/LensBlueprint", "Blueprints", None),
            item("/Oxium", "Resources", None),
            item("/Forma", "Resources", None),
            item("/FormaBlueprint", "Blueprints", None),
            item("/Redirection", "Mods", None),
        ]);
        result.recipes = HashMap::from([
            (
                "/Gara".to_string(),
                vec![component("/GaraChassis"), component("/Oxium")],
            ),
            (
                "/Furax".to_string(),
                vec![component("/FuraxGauntlet"), component("/Forma")],
            ),
            (
                "/Ephemera".to_string(),
                vec![component("/GaraChassis"), component("/Lens")],
            ),
        ]);
        result.blueprint_results = [
            ("/GaraChassisBlueprint", "/GaraChassis"),
            ("/UnlistedChassisBlueprint", "/GaraChassis"),
            ("/FuraxBlueprint", "/Furax"),
            ("/LensBlueprint", "/Lens"),
            ("/FormaBlueprint", "/Forma"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .into();
        result.reward_tables = HashMap::from([(TABLE.to_string(), parts)]);
        Catalogue::from_parts(result, Default::default(), HashMap::new())
    }

    /// The stages of a bounty whose table has one reward per part.
    fn stages(parts: &[&str], count: usize) -> Vec<(String, String)> {
        let catalogue = catalogue(parts.iter().map(|path| vec![reward(path)]).collect());
        BountyRewards::new(&catalogue, &Holdings::default())
            .stages(TABLE, count)
            .expect("the table is known")
            .into_iter()
            .map(|stage| (stage.name, stage.rewards[0].reward.unique_name.clone()))
            .collect()
    }

    #[test]
    fn a_stage_is_named_after_the_stages_the_bounty_has() {
        let named = |count: usize| -> Vec<String> {
            stages(&["a", "b", "c", "d"], count)
                .into_iter()
                .map(|(name, reward)| format!("{name}: {reward}"))
                .collect()
        };
        assert_eq!(named(3), ["Stage 1: a", "Stage 2: b", "Stage 3 (final): d"]);
        assert_eq!(
            named(4),
            ["Stage 1: a", "Stages 2 and 3: b", "Stage 4 (final): d"]
        );
        assert_eq!(
            named(5),
            [
                "Stage 1: a",
                "Stages 2 and 3: b",
                "Stage 4: c",
                "Stage 5 (final): d"
            ]
        );
        // The number of stages is not known.
        assert_eq!(
            named(0),
            [
                "Stage 1: a",
                "Middle stages: b",
                "Stage 4 of 5: c",
                "Final stage: d"
            ]
        );
    }

    #[test]
    fn another_table_numbers_its_stages_and_an_unknown_one_has_none() {
        assert_eq!(
            stages(&["a", "b"], 2),
            [
                ("Stage 1".to_string(), "a".to_string()),
                ("Stage 2".to_string(), "b".to_string())
            ]
        );
        // A bounty in a mission has no stages.
        assert_eq!(
            stages(&["a"], 0),
            [("Rewards".to_string(), "a".to_string())]
        );
        let catalogue = catalogue(Vec::new());
        let holdings = Holdings::default();
        let rewards = BountyRewards::new(&catalogue, &holdings);
        assert_eq!(rewards.stages("/Other", 3), None);
    }

    /// The rewards a player misses who owns `owned` and mastered `mastered`.
    fn missing(owned: &[&str], mastered: &[(&str, u32)]) -> Vec<String> {
        let rewards = [
            "/Redirection",
            "/GaraChassisBlueprint",
            "/UnlistedChassisBlueprint",
            "/FuraxBlueprint",
            "/FuraxGauntlet",
            "/LensBlueprint",
            "/FormaBlueprint",
            "/Oxium",
            "/Unknown",
        ];
        let catalogue = catalogue(vec![rewards.iter().map(|path| reward(path)).collect()]);
        let holdings = Holdings {
            quantities: owned.iter().map(|path| (path.to_string(), 1)).collect(),
            mastery: mastered.iter().map(|(p, r)| (p.to_string(), *r)).collect(),
            ..Holdings::default()
        };
        let stages = BountyRewards::new(&catalogue, &holdings)
            .stages(TABLE, 1)
            .expect("the table is known");
        stages[0]
            .rewards
            .iter()
            .filter(|r| r.missing)
            .map(|r| r.reward.unique_name.clone())
            .collect()
    }

    #[test]
    fn mods_and_parts_of_items_the_player_lacks_are_missing() {
        assert_eq!(
            missing(&["/Credits"], &[]),
            [
                "/Redirection",
                "/GaraChassisBlueprint",
                "/UnlistedChassisBlueprint",
                "/FuraxBlueprint",
                "/FuraxGauntlet"
            ]
        );
    }

    #[test]
    fn nothing_is_missing_for_an_item_that_is_owned_or_mastered() {
        assert_eq!(
            missing(&["/Redirection", "/Gara"], &[("/Furax", 30)]),
            Vec::<String>::new()
        );
        // A rank below the maximum is not mastered yet.
        assert_eq!(
            missing(&["/Redirection", "/Gara"], &[("/Furax", 12)]),
            ["/FuraxBlueprint", "/FuraxGauntlet"]
        );
    }

    #[test]
    fn a_part_is_not_missing_once_it_or_its_blueprint_is_owned() {
        assert_eq!(
            missing(&["/Redirection", "/GaraChassis", "/FuraxGauntlet"], &[]),
            ["/FuraxBlueprint"]
        );
    }

    #[test]
    fn nothing_is_missing_without_inventory_data() {
        assert!(missing(&[], &[]).is_empty());
    }
}
