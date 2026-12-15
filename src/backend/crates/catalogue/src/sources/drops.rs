//! WFCD `transientRewards.json`: the official drop tables of activities that
//! have no mission node. `ExportRewards.json` lacks some of them, such as those
//! of The Descendia.

use std::collections::HashMap;

use serde_json::Value;
use tracing::warn;

use crate::rules::patch_item_name;
use crate::types::{TableReward, WfcdItem};

/// The tables that are kept, by their title in the official drop tables, and
/// what HexDesk calls each in the details of The Descendia.
pub const DESCENDIA: [(&str, &str); 8] = [
    ("The Descendia: Roathe", "Roathe"),
    (
        "The Descendia: Infernum 20 Triple Arcane Rewards",
        "Infernum 20",
    ),
    (
        "The Descendia: Infernum 6 and 13 Arcane Rewards (Steel Path)",
        "Infernum 6 and 13 (Steel Path)",
    ),
    (
        "The Descendia: Infernum 20 Triple Arcane Rewards (Steel Path)",
        "Infernum 20 (Steel Path)",
    ),
    (
        "The Descendia: Common Rewards (Steel Path)",
        "Common (Steel Path)",
    ),
    (
        "The Descendia: Uncommon Rewards (Steel Path)",
        "Uncommon (Steel Path)",
    ),
    (
        "The Descendia: Rare Rewards (Steel Path)",
        "Rare (Steel Path)",
    ),
    (
        "The Descendia: Steel Essence Rewards (Steel Path)",
        "Steel Essence (Steel Path)",
    ),
];

/// The path of `name` among `paths`, the items and blueprints by their
/// lower-cased name, as the drop tables give no paths. Several items can share a
/// name; variants such as an unveiled riven or a pack have the longer path.
fn path_of<'a>(paths: &HashMap<String, Vec<&'a str>>, name: &str) -> Option<&'a str> {
    let paths = paths.get(&name.to_lowercase())?;
    paths
        .iter()
        .min_by_key(|path| (path.len(), **path))
        .copied()
}

/// "3X Arcane Ice" as 3 and "Arcane Ice". A name that only starts with a
/// number, such as "3 Day Affinity Booster", is one item.
fn counted(name: &str) -> (u32, &str) {
    name.split_once("X ")
        .and_then(|(count, item)| Some((count.replace(',', "").parse().ok()?, item)))
        .filter(|(count, _)| *count > 0)
        .unwrap_or((1, name))
}

/// The tables of [`DESCENDIA`] by their title, each with one part. A reward no
/// item is called by keeps its name as its path.
pub(crate) fn parse_drop_tables(
    json: Option<&Value>,
    items: &[WfcdItem],
    blueprint_names: &HashMap<String, (String, Option<u32>)>,
) -> HashMap<String, Vec<Vec<TableReward>>> {
    let Some(tables) = json.and_then(|json| json["transientRewards"].as_array()) else {
        return HashMap::new();
    };
    let mut paths: HashMap<String, Vec<&str>> = HashMap::with_capacity(items.len());
    let listed = items.iter().map(|item| {
        let name = patch_item_name(&item.unique_name, &item.name);
        (name, item.unique_name.as_str())
    });
    let blueprints = blueprint_names
        .iter()
        .map(|(path, (name, _))| (name.clone(), path.as_str()));
    for (name, path) in listed.chain(blueprints) {
        paths.entry(name.to_lowercase()).or_default().push(path);
    }

    let reward = |reward: &Value| {
        let (count, name) = counted(reward["itemName"].as_str()?.trim());
        let path = path_of(&paths, name);
        if path.is_none() {
            warn!(
                item = name,
                "Reward of the drop tables matches no catalogue item"
            );
        }
        Some(TableReward {
            unique_name: path.unwrap_or(name).to_string(),
            name: name.to_string(),
            // The catalogue items add it where the tables are shown.
            category: None,
            count,
            chance: reward["chance"].as_f64()? / 100.0,
        })
    };
    DESCENDIA
        .iter()
        .filter_map(|(title, _)| {
            let table = tables
                .iter()
                .find(|table| table["objectiveName"].as_str() == Some(title))?;
            let rewards = table["rewards"].as_array()?.iter().filter_map(reward);
            Some((title.to_string(), vec![rewards.collect()]))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_count_comes_before_an_x() {
        assert_eq!(counted("3X Arcane Ice"), (3, "Arcane Ice"));
        assert_eq!(counted("1,500X Credits"), (1500, "Credits"));
        assert_eq!(
            counted("3 Day Affinity Booster"),
            (1, "3 Day Affinity Booster")
        );
        assert_eq!(counted("MAX X Mod"), (1, "MAX X Mod"));
        assert_eq!(counted("Forma Blueprint"), (1, "Forma Blueprint"));
    }

    #[test]
    fn the_rewards_are_matched_to_items_by_name() {
        let items: Vec<WfcdItem> = serde_json::from_value(
            json!([
                { "unique_name": "/Lotus/RivenRare", "name": "Rifle Riven Mod" },
                { "unique_name": "/Lotus/RawRiven", "name": "Rifle Riven Mod" },
                { "unique_name": "/Lotus/ArcaneIce", "name": "Arcane Ice" },
            ])
            .as_array()
            .unwrap()
            .iter()
            .map(|item| {
                let mut item = item.clone();
                for field in ["category", "item_type", "product_category"] {
                    item[field] = "".into();
                }
                item
            })
            .collect(),
        )
        .expect("the items are complete");
        let blueprints = HashMap::from([(
            "/Lotus/BarrelBlueprint".to_string(),
            ("Vinquibus Barrel Blueprint".to_string(), None),
        )]);
        let json = json!({ "transientRewards": [
            { "objectiveName": "Arbitrations", "rewards": [{ "itemName": "Arcane Ice", "chance": 5 }] },
            { "objectiveName": "The Descendia: Roathe", "rewards": [
                { "itemName": "3X arcane ice", "chance": 3.7 },
                { "itemName": "Rifle Riven Mod", "chance": 50 },
                { "itemName": "Vinquibus Barrel Blueprint", "chance": 12.5 },
                { "itemName": "2X New Thing", "chance": 1 },
            ]},
        ]});
        let tables = parse_drop_tables(Some(&json), &items, &blueprints);
        assert_eq!(tables.len(), 1, "only the tables HexDesk shows");
        let rewards: Vec<(&str, u32, f64)> = tables["The Descendia: Roathe"][0]
            .iter()
            .map(|r| (r.unique_name.as_str(), r.count, (r.chance * 1000.0).round()))
            .collect();
        assert_eq!(
            rewards,
            [
                ("/Lotus/ArcaneIce", 3, 37.0),
                ("/Lotus/RawRiven", 1, 500.0),
                ("/Lotus/BarrelBlueprint", 1, 125.0),
                ("New Thing", 2, 10.0),
            ]
        );
        assert!(parse_drop_tables(None, &items, &blueprints).is_empty());
    }
}
