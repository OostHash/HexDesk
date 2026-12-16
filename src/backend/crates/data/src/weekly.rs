//! What the activities with a daily or weekly reset can give.

use std::collections::BTreeMap;

use hexdesk_catalogue::sources::drops::DESCENDIA;
use hexdesk_model::ItemId;
use serde::Serialize;

use crate::{BountyRewards, PossibleReward};

/// Where the reward tables of the missions are.
const TABLES: &str = "/Lotus/Types/Game/MissionDecks/";

/// The path of an Archon Shard, up to the name of the archon that gives it.
const SHARD: &str = "/Lotus/Types/Gameplay/NarmerSorties/ArchonCrystal";

/// Rewards an activity gives together, or draws from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RewardGroup {
    pub name: String,
    pub rewards: Vec<PossibleReward>,
}

/// The activities with one or more reward tables, by their timer id, and what
/// each table is called. The names of the tables are in the official drop
/// tables.
const ACTIVITIES: [(&str, &[(&str, &str)]); 3] = [
    ("sortie", &[("Possible rewards", "SortieRewards")]),
    (
        "deep-archimedea",
        &[
            (
                "Silver rewards",
                "EntratiLabConquestRewards/EntratiLabConquestSilverRewards",
            ),
            (
                "Gold rewards",
                "EntratiLabConquestRewards/EntratiLabConquestGoldRewards",
            ),
            (
                "Legendary rewards",
                "EntratiLabConquestRewards/EntratiLabConquestArcaneRewards",
            ),
        ],
    ),
    (
        "temporal-archimedea",
        &[
            (
                "Silver rewards",
                "1999ConquestRewards/1999ConquestSilverRewards",
            ),
            (
                "Gold rewards",
                "1999ConquestRewards/1999ConquestGoldRewards",
            ),
            (
                "Legendary rewards",
                "1999ConquestRewards/1999ConquestArcaneRewards",
            ),
        ],
    ),
];

fn table(rewards: &BountyRewards<'_>, name: &str, table: &str) -> Option<RewardGroup> {
    group(rewards, name, &format!("{TABLES}{table}"))
}

/// The rewards of the table `key`; `None` without it.
fn group(rewards: &BountyRewards<'_>, name: &str, key: &str) -> Option<RewardGroup> {
    let rewards: Vec<_> = rewards
        .catalogue
        .reward_tables
        .get(key)?
        .iter()
        .flatten()
        .map(|reward| PossibleReward::drawn(rewards.reward(reward)))
        .collect();
    (!rewards.is_empty()).then_some(RewardGroup {
        name: name.to_string(),
        rewards,
    })
}

/// The rewards of each activity by its timer id. `archon` is the archon of the
/// week, "Boreal", which decides the Archon Shard of the Archon Hunt.
/// `calendar` holds the rewards to choose from per day of the 1999 calendar:
/// the day, the item path and the name the language data gives it. An activity
/// without a known table is left out.
pub fn activity_rewards(
    rewards: &BountyRewards<'_>,
    archon: Option<&str>,
    calendar: &[(u64, String, Option<String>)],
) -> BTreeMap<&'static str, Vec<RewardGroup>> {
    let mut activities: BTreeMap<_, _> = ACTIVITIES
        .iter()
        .map(|(id, tables)| {
            let groups: Vec<_> = tables
                .iter()
                .filter_map(|(name, path)| table(rewards, name, path))
                .collect();
            (*id, groups)
        })
        .collect();
    let descendia = DESCENDIA
        .iter()
        .filter_map(|(title, name)| group(rewards, name, title))
        .collect();
    activities.insert("descendia", descendia);
    let shard = archon.and_then(|archon| {
        let shards: Vec<_> = ["", "Mythic"]
            .iter()
            .map(|kind| format!("{SHARD}{archon}{kind}"))
            .filter(|path| rewards.items.contains_key(path.as_str()))
            .map(|path| rewards.given(&path, 1))
            .collect();
        (!shards.is_empty()).then_some(RewardGroup {
            name: "One Archon Shard".to_string(),
            rewards: shards,
        })
    });
    activities.insert(
        "archon-hunt",
        shard
            .into_iter()
            .chain(table(rewards, "Possible rewards", "ArchonSortieRewards"))
            .collect(),
    );
    let mut days: Vec<RewardGroup> = Vec::new();
    for (day, path, name) in calendar {
        let mut reward = rewards.given(ItemId::from_path(path).as_str(), 1);
        // The language data names packs and bundles the catalogue does not.
        if let (Some(name), None) = (name, &reward.category) {
            reward.name.clone_from(name);
        }
        let group = format!("Day {day}");
        match days.iter_mut().find(|g| g.name == group) {
            Some(existing) => existing.rewards.push(reward),
            None => days.push(RewardGroup {
                name: group,
                rewards: vec![reward],
            }),
        }
    }
    activities.insert("calendar-1999", days);
    activities.retain(|_, groups| !groups.is_empty());
    activities
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use hexdesk_catalogue::{Catalogue, TableReward};

    use super::*;
    use crate::bounty_rewards::tests::{item, result};
    use crate::Holdings;

    fn catalogue() -> Catalogue {
        let mut result = result(vec![
            item(&format!("{SHARD}Boreal"), "Resources", None),
            item(&format!("{SHARD}BorealMythic"), "Resources", None),
            item(
                "/Lotus/Upgrades/Mods/Randomized/RawRifleRandomMod",
                "Mods",
                None,
            ),
        ]);
        let riven = TableReward {
            unique_name: "/Lotus/Upgrades/Mods/Randomized/RawRifleRandomMod".to_string(),
            name: "Rifle Riven Mod".to_string(),
            category: None,
            count: 1,
            chance: 0.07,
        };
        result.reward_tables = HashMap::from([
            (format!("{TABLES}SortieRewards"), vec![vec![riven.clone()]]),
            (format!("{TABLES}ArchonSortieRewards"), vec![vec![riven]]),
        ]);
        Catalogue::from_parts(result, Default::default(), HashMap::new())
    }

    fn rewards(archon: Option<&str>) -> BTreeMap<&'static str, Vec<RewardGroup>> {
        let catalogue = catalogue();
        let holdings = Holdings {
            quantities: HashMap::from([("/Credits".to_string(), 1)]),
            ..Holdings::default()
        };
        activity_rewards(&BountyRewards::new(&catalogue, &holdings), archon, &[])
    }

    #[test]
    fn the_sortie_draws_from_one_table() {
        let sortie = &rewards(None)["sortie"];
        assert_eq!(sortie.len(), 1);
        assert_eq!(sortie[0].rewards[0].chance, Some(0.07));
        // A veiled riven is used up, so having none is not a gap.
        assert!(!sortie[0].rewards[0].missing);
    }

    #[test]
    fn an_archimedea_has_its_three_tables_in_order() {
        let mut catalogue = catalogue();
        let reward = catalogue.reward_tables[&format!("{TABLES}SortieRewards")].clone();
        for kind in ["Silver", "Arcane", "Gold"] {
            catalogue.reward_tables.insert(
                format!("{TABLES}EntratiLabConquestRewards/EntratiLabConquest{kind}Rewards"),
                reward.clone(),
            );
        }
        let rewards = activity_rewards(
            &BountyRewards::new(&catalogue, &Holdings::default()),
            None,
            &[],
        );
        let names: Vec<&str> = rewards["deep-archimedea"]
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["Silver rewards", "Gold rewards", "Legendary rewards"]
        );
        assert!(!rewards.contains_key("temporal-archimedea"));
    }

    #[test]
    fn the_descendia_has_the_tables_that_are_known_in_order() {
        let mut catalogue = catalogue();
        let reward = catalogue.reward_tables[&format!("{TABLES}SortieRewards")].clone();
        for (title, _) in [DESCENDIA[2], DESCENDIA[0]] {
            catalogue
                .reward_tables
                .insert(title.to_string(), reward.clone());
        }
        let rewards = activity_rewards(
            &BountyRewards::new(&catalogue, &Holdings::default()),
            None,
            &[],
        );
        let names: Vec<&str> = rewards["descendia"]
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(names, ["Roathe", "Infernum 6 and 13 (Steel Path)"]);
    }

    #[test]
    fn the_archon_hunt_gives_the_shard_of_its_archon() {
        let groups = |archon| -> Vec<(String, usize)> {
            rewards(archon)["archon-hunt"]
                .iter()
                .map(|group| (group.name.clone(), group.rewards.len()))
                .collect()
        };
        let groups = |archon| {
            let groups = groups(archon);
            groups
                .into_iter()
                .map(|(name, count)| format!("{name} {count}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            groups(Some("Boreal")),
            ["One Archon Shard 2", "Possible rewards 1"]
        );
        // An archon the catalogue has no shard for.
        assert_eq!(groups(Some("New")), ["Possible rewards 1"]);
        assert_eq!(groups(None), ["Possible rewards 1"]);
    }

    #[test]
    fn the_calendar_has_its_rewards_per_day() {
        let catalogue = catalogue();
        let holdings = Holdings::default();
        let shard = format!("{SHARD}Boreal");
        let store_path = format!("/Lotus/StoreItems{}", &shard["/Lotus".len()..]);
        let calendar = [
            (13, store_path, Some("Azure".to_string())),
            (
                13,
                "/Lotus/StoreItems/Types/BoosterPacks/Pack".to_string(),
                Some("Arcane Enhancements".to_string()),
            ),
            (
                31,
                "/Lotus/StoreItems/Types/BoosterPacks/Other".to_string(),
                None,
            ),
        ];
        let rewards = activity_rewards(&BountyRewards::new(&catalogue, &holdings), None, &calendar);
        let days: Vec<(&str, Vec<&str>)> = rewards["calendar-1999"]
            .iter()
            .map(|g| {
                let names = g.rewards.iter().map(|r| r.name.as_str()).collect();
                (g.name.as_str(), names)
            })
            .collect();
        // A listed item keeps the name of the catalogue.
        assert_eq!(
            days,
            [
                ("Day 13", vec![&shard[1..], "Arcane Enhancements"]),
                ("Day 31", vec!["Other"]),
            ]
        );
    }
}
