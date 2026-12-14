//! The tiers of The Circuit: what each gives and the progress it takes.

use std::collections::HashMap;

use hexdesk_catalogue::{TableReward, WfcdItem};
use serde::Serialize;

use crate::{BountyReward, BountyRewards};

/// Where the reward tables of The Circuit are.
const TABLES: &str = "/Lotus/Types/Game/MissionDecks/DuviriEndlessCircuitRewards/DuviriEndless";

/// What a tier gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gives {
    /// One reward of a table, named without [`TABLES`].
    Table(&'static str),
    /// The blueprint of a part of the chosen warframe.
    Part(&'static str),
    /// The main blueprint of the chosen warframe.
    Blueprint,
    /// A mod for the chosen warframe. The data does not say which.
    Augment,
    /// One of the chosen Incarnon Geneses.
    Incarnon,
}

/// A tier: the progress it takes in all, what it is called and gives.
type TierRule = (u32, &'static str, Gives);

/// The tiers of both tracks. Which table belongs to which tier is in the
/// official drop tables; the progress is on the wiki and in the player's own
/// track. The last tier repeats, each time for the progress it names.
const NORMAL: [TierRule; 11] = [
    (190, "Random reward", Gives::Table("NormalSilverRewards")),
    (400, "Neuroptics Blueprint", Gives::Part("Neuroptics")),
    (630, "Random reward", Gives::Table("NormalSilverRewards")),
    (890, "Rare mod", Gives::Table("NormalMODRewards")),
    (1190, "Chassis Blueprint", Gives::Part("Chassis")),
    (1540, "Random reward", Gives::Table("NormalGoldRewards")),
    (1950, "Augment mod", Gives::Augment),
    (2430, "Systems Blueprint", Gives::Part("Systems")),
    (2990, "Arcane", Gives::Table("NormalArcaneRewards")),
    (3640, "Warframe Blueprint", Gives::Blueprint),
    (
        900,
        "Credits or Endo",
        Gives::Table("NormalRepeatableRewards"),
    ),
];
const STEEL_PATH: [TierRule; 11] = [
    (285, "Random reward", Gives::Table("SteelPathSilverRewards")),
    (600, "Duviri arcane", Gives::Table("SteelPathArcaneRewards")),
    (945, "Random reward", Gives::Table("SteelPathSilverRewards")),
    (
        1335,
        "Random reward",
        Gives::Table("SteelPathSilverRewards"),
    ),
    (1785, "First Incarnon Genesis", Gives::Incarnon),
    (2310, "Random reward", Gives::Table("SteelPathGoldRewards")),
    (2925, "Random reward", Gives::Table("SteelPathGoldRewards")),
    (
        3645,
        "Duviri arcane",
        Gives::Table("SteelPathArcaneRewards"),
    ),
    (
        4485,
        "Steel Essence",
        Gives::Table("SteelPathSteelEssenceRewards"),
    ),
    (5460, "Second Incarnon Genesis", Gives::Incarnon),
    (
        1400,
        "Random reward",
        Gives::Table("SteelPathRepeatableRewards"),
    ),
];

/// One track of The Circuit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CircuitTrack {
    /// "normal" or "steel-path".
    pub id: &'static str,
    /// The warframes or Incarnon Geneses to choose from this week.
    pub choices: Vec<CircuitReward>,
    pub tiers: Vec<CircuitTier>,
}

/// One tier of a track.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CircuitTier {
    pub tier: u32,
    pub label: &'static str,
    /// The progress it takes in all, or on top of the tier before for the one
    /// that repeats.
    pub progress: u32,
    /// Whether the tier comes back for as long as the player goes on.
    pub repeats: bool,
    /// What it can give; empty when that is not known.
    pub rewards: Vec<CircuitReward>,
}

/// An item a tier can give.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CircuitReward {
    pub unique_name: String,
    pub name: String,
    pub category: Option<String>,
    pub count: u32,
    /// The chance, 0 to 1; `None` when it depends on the player's choice.
    pub chance: Option<f64>,
    /// See [`BountyReward::missing`].
    pub missing: bool,
}

impl CircuitReward {
    fn drawn(BountyReward { reward, missing }: BountyReward) -> CircuitReward {
        CircuitReward {
            unique_name: reward.unique_name,
            name: reward.name,
            category: reward.category,
            count: reward.count,
            chance: Some(reward.chance),
            missing,
        }
    }
}

/// Finds what the choices of a week stand for.
struct Choices<'a> {
    rewards: &'a BountyRewards<'a>,
    /// What a blueprint crafts → the blueprint.
    blueprints: HashMap<&'a str, &'a str>,
}

impl<'a> Choices<'a> {
    fn new(rewards: &'a BountyRewards<'a>) -> Choices<'a> {
        let mut pairs: Vec<_> = rewards.catalogue.blueprint_results.iter().collect();
        // Sorted, so an item with two blueprints always gets the same one.
        pairs.sort();
        let mut blueprints = HashMap::new();
        for (blueprint, built) in pairs {
            blueprints
                .entry(built.as_str())
                .or_insert(blueprint.as_str());
        }
        Choices {
            rewards,
            blueprints,
        }
    }

    /// The warframe the game calls `key`.
    fn warframe(&self, key: &str) -> Option<&'a WfcdItem> {
        self.rewards.catalogue.items.iter().find(|item| {
            item.category == "Warframes"
                && item
                    .name
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .eq(key.chars())
        })
    }

    /// The Incarnon Genesis for the weapon the game calls `key`.
    fn incarnon(&self, key: &str) -> Option<&'a WfcdItem> {
        let file = format!("{key}IncarnonUnlocker");
        self.rewards.catalogue.items.iter().find(|item| {
            item.unique_name.contains("/IncarnonAdapters/")
                && item.unique_name.rsplit('/').next() == Some(file.as_str())
        })
    }

    /// An item the player gets by choosing it.
    fn chosen(&self, path: &str, name: &str) -> CircuitReward {
        let reward = self.rewards.reward(&TableReward {
            unique_name: path.to_string(),
            name: name.to_string(),
            category: None,
            count: 1,
            chance: 1.0,
        });
        CircuitReward {
            chance: None,
            ..CircuitReward::drawn(reward)
        }
    }

    /// The blueprint of the part of a warframe whose name ends in `part`.
    fn part(&self, warframe: &WfcdItem, part: &str) -> Option<CircuitReward> {
        let component = self
            .rewards
            .catalogue
            .recipes
            .get(&warframe.unique_name)?
            .iter()
            .find(|c| c.name == format!("{} {part}", warframe.name))?;
        let blueprint = self.blueprints.get(component.unique_name.as_str())?;
        Some(self.chosen(blueprint, &format!("{} Blueprint", component.name)))
    }

    fn blueprint(&self, warframe: &WfcdItem) -> Option<CircuitReward> {
        let blueprint = self.blueprints.get(warframe.unique_name.as_str())?;
        Some(self.chosen(blueprint, &format!("{} Blueprint", warframe.name)))
    }
}

fn tiers(rules: &[TierRule], choices: &Choices<'_>, keys: &[String]) -> Vec<CircuitTier> {
    let warframes = || keys.iter().filter_map(|key| choices.warframe(key));
    let last = rules.len() - 1;
    rules
        .iter()
        .enumerate()
        .map(|(index, (progress, label, gives))| CircuitTier {
            tier: index as u32 + 1,
            label,
            progress: *progress,
            repeats: index == last,
            rewards: match gives {
                Gives::Table(table) => choices
                    .rewards
                    .catalogue
                    .reward_tables
                    .get(&format!("{TABLES}{table}"))
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|reward| CircuitReward::drawn(choices.rewards.reward(reward)))
                    .collect(),
                Gives::Part(part) => warframes()
                    .filter_map(|warframe| choices.part(warframe, part))
                    .collect(),
                Gives::Blueprint => warframes()
                    .filter_map(|warframe| choices.blueprint(warframe))
                    .collect(),
                Gives::Augment => Vec::new(),
                Gives::Incarnon => keys
                    .iter()
                    .filter_map(|key| choices.incarnon(key))
                    .map(|item| choices.chosen(&item.unique_name, &item.name))
                    .collect(),
            },
        })
        .collect()
}

/// Both tracks of The Circuit for the warframes `normal` and the weapons
/// `steel_path` the game offers this week, by its internal names. A choice the
/// catalogue does not know is left out.
pub fn circuit_tracks(
    rewards: &BountyRewards<'_>,
    normal: &[String],
    steel_path: &[String],
) -> Vec<CircuitTrack> {
    let choices = Choices::new(rewards);
    let item = |item: &WfcdItem| choices.chosen(&item.unique_name, &item.name);
    vec![
        CircuitTrack {
            id: "normal",
            choices: normal
                .iter()
                .filter_map(|key| {
                    choices.warframe(key).map(|warframe| {
                        // A warframe is missing as long as its blueprint is.
                        let missing = choices.blueprint(warframe).is_some_and(|b| b.missing);
                        CircuitReward {
                            missing,
                            ..item(warframe)
                        }
                    })
                })
                .collect(),
            tiers: tiers(&NORMAL, &choices, normal),
        },
        CircuitTrack {
            id: "steel-path",
            choices: steel_path
                .iter()
                .filter_map(|key| choices.incarnon(key).map(item))
                .collect(),
            tiers: tiers(&STEEL_PATH, &choices, steel_path),
        },
    ]
}

#[cfg(test)]
mod tests {
    use hexdesk_catalogue::Catalogue;

    use super::*;
    use crate::bounty_rewards::tests::{component, item, result};
    use crate::Holdings;

    fn catalogue() -> Catalogue {
        let part = |path: &str, name: &str| {
            let mut part = component(path);
            part.name = name.to_string();
            part
        };
        let mut result = result(vec![
            item("/Frost", "Warframes", Some(true)),
            item("/Nyx", "Warframes", Some(true)),
            item(
                "/Lotus/IncarnonAdapters/Secondary/DualToxocystIncarnonUnlocker",
                "Resources",
                None,
            ),
            item("/Forma", "Resources", None),
        ]);
        result.recipes = HashMap::from([(
            "/Frost".to_string(),
            vec![
                part("/FrostHelmet", "Frost Neuroptics"),
                part("/FrostChassis", "Frost Chassis"),
            ],
        )]);
        result.blueprint_results = [
            ("/FrostBlueprint", "/Frost"),
            ("/FrostHelmetBlueprint", "/FrostHelmet"),
            ("/NyxBlueprint", "/Nyx"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .into();
        result.reward_tables = HashMap::from([(
            format!("{TABLES}NormalSilverRewards"),
            vec![vec![TableReward {
                unique_name: "/Forma".to_string(),
                name: "Forma".to_string(),
                category: None,
                count: 2,
                chance: 0.25,
            }]],
        )]);
        Catalogue::from_parts(result, Default::default(), HashMap::new())
    }

    fn tracks(owned: &[&str]) -> Vec<CircuitTrack> {
        let catalogue = catalogue();
        let holdings = Holdings {
            quantities: owned.iter().map(|path| (path.to_string(), 1)).collect(),
            ..Holdings::default()
        };
        let keys = |keys: &[&str]| keys.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        circuit_tracks(
            &BountyRewards::new(&catalogue, &holdings),
            &keys(&["Frost", "Nyx", "NewWarframe"]),
            &keys(&["DualToxocyst", "NewWeapon"]),
        )
    }

    fn names(rewards: &[CircuitReward]) -> Vec<(&str, bool)> {
        rewards
            .iter()
            .map(|r| (r.name.as_str(), r.missing))
            .collect()
    }

    #[test]
    fn both_tracks_have_eleven_tiers_and_only_the_last_repeats() {
        for track in tracks(&[]) {
            assert_eq!(track.tiers.len(), 11, "{}", track.id);
            let repeats: Vec<_> = track.tiers.iter().filter(|t| t.repeats).collect();
            assert_eq!(repeats.len(), 1);
            assert_eq!(repeats[0].tier, 11);
            let progress: Vec<_> = track.tiers[..10].iter().map(|t| t.progress).collect();
            assert!(progress.is_sorted(), "{progress:?}");
        }
    }

    #[test]
    fn a_tier_with_a_table_lists_its_rewards_with_their_chance() {
        let normal = &tracks(&[])[0];
        let reward = &normal.tiers[0].rewards[0];
        assert_eq!(
            (reward.name.as_str(), reward.count, reward.chance),
            ("Forma", 2, Some(0.25))
        );
        assert_eq!(normal.tiers[2].rewards.len(), 1, "the same table");
        // A table the catalogue lacks leaves the tier without rewards.
        assert!(normal.tiers[3].rewards.is_empty());
    }

    #[test]
    fn a_tier_with_a_choice_lists_the_choices_of_the_week() {
        let tracks = tracks(&["/Credits"]);
        let normal = &tracks[0];
        assert_eq!(
            names(&normal.tiers[1].rewards),
            [("Frost Neuroptics Blueprint", true)]
        );
        assert_eq!(
            names(&normal.tiers[9].rewards),
            [("Frost Blueprint", true), ("Nyx Blueprint", true)]
        );
        assert_eq!(normal.tiers[1].rewards[0].chance, None);
        assert_eq!(names(&normal.choices), [("Frost", true), ("Nyx", true)]);
        let steel_path = &tracks[1];
        assert_eq!(steel_path.choices.len(), 1);
        assert_eq!(steel_path.tiers[4].rewards, steel_path.choices);
        // Whether an adapter is installed is not known, so it is not marked.
        assert!(!steel_path.choices[0].missing);
    }

    #[test]
    fn an_owned_warframe_is_not_missing_and_neither_are_its_parts() {
        let tracks = tracks(&["/Frost"]);
        assert_eq!(names(&tracks[0].choices), [("Frost", false), ("Nyx", true)]);
        assert!(!tracks[0].tiers[1].rewards[0].missing);
    }
}
