//! Public Export Plus `ExportRewards.json`: what the bounties and The Circuit
//! give.

use std::collections::HashMap;

use hexdesk_model::ItemId;
use serde_json::Value;

use super::vendors::VendorNames;
use crate::types::{CurrencyBundle, TableReward};

/// The folders of the tables of the bounties and of The Circuit. The export has
/// the tables of every mission; only these are kept.
const KEPT_FOLDERS: [&str; 7] = [
    "/Lotus/Types/Game/MissionDecks/EidolonJobMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/DeimosMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/ZarimanJobMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/EntratiLabJobMissionReward/",
    "/Lotus/Types/Game/MissionDecks/1999MissionRewards/",
    "/Lotus/Types/Game/MissionDecks/DuviriEndlessCircuitRewards/",
];

/// Mods the tables give that no name table lists, or only as the flawed
/// version. The names are those of the official drop tables.
const UNLISTED_MODS: [(&str, &str); 3] = [
    (
        "/Lotus/Upgrades/Mods/Warframe/AvatarPowerToHealthOnDeathMod",
        "Quick Thinking",
    ),
    (
        "/Lotus/Upgrades/Mods/Warframe/AvatarSlideBoostMod",
        "Maglev",
    ),
    (
        "/Lotus/Weapons/Tenno/Melee/MeleeTrees/StaffCmbOneMeleeTree",
        "Clashing Forest",
    ),
];

/// Where credit rewards are: `…/1500Credits` gives 1,500 credits.
const CREDIT_PICKUPS: &str = "/Lotus/Types/PickUps/Credits/";

/// The bundles of credits, from ExportCreditBundles, and of Endo, from the
/// WFCD items, which call the amount fusion points.
pub(crate) fn currency_bundles(
    items: &[&Value],
    credit_bundles: Option<&Value>,
) -> HashMap<String, CurrencyBundle> {
    let bundle = |path: &str, currency: &str, amount: u32| {
        let currency = currency.to_string();
        (path.to_string(), CurrencyBundle { currency, amount })
    };
    let amount = |value: &Value| {
        let amount = u32::try_from(value.as_u64()?).ok()?;
        (amount > 0).then_some(amount)
    };
    let endo = items.iter().filter_map(|item| {
        let path = item["uniqueName"].as_str()?;
        let points = amount(&item["fusionPoints"])?;
        path.contains("/FusionBundles/")
            .then(|| bundle(path, "Endo", points))
    });
    let credits = credit_bundles
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(path, credits)| Some(bundle(path, "Credits", amount(&credits["credits"])?)));
    endo.chain(credits).collect()
}

/// Reward table path → the rewards of each of its parts, with their names.
pub(crate) fn parse_reward_tables(
    json: Option<&Value>,
    names: &VendorNames<'_>,
    bundles: &HashMap<String, CurrencyBundle>,
) -> HashMap<String, Vec<Vec<TableReward>>> {
    let Some(tables) = json.and_then(Value::as_object) else {
        return HashMap::new();
    };
    tables
        .iter()
        .filter(|(path, _)| KEPT_FOLDERS.iter().any(|f| path.starts_with(f)))
        .filter_map(|(path, parts)| {
            let parts = parts
                .as_array()?
                .iter()
                .map(|part| {
                    let rewards = part.as_array().into_iter().flatten();
                    rewards
                        .filter_map(|r| table_reward(r, names, bundles))
                        .collect()
                })
                .collect();
            Some((path.clone(), parts))
        })
        .collect()
}

fn table_reward(
    reward: &Value,
    names: &VendorNames<'_>,
    bundles: &HashMap<String, CurrencyBundle>,
) -> Option<TableReward> {
    let path = ItemId::from_path(reward["type"].as_str()?);
    let path = path.as_str();
    let count = u32::try_from(reward["itemCount"].as_u64()?).ok()?;
    let chance = reward["probability"].as_f64()?;
    if let Some(reward) = currency_reward(path, count, chance, bundles) {
        return Some(reward);
    }
    let listed = names.items.get(path).map(|item| item.category.clone());
    let unlisted = UNLISTED_MODS.iter().find(|(mod_path, _)| *mod_path == path);
    Some(TableReward {
        unique_name: path.to_string(),
        name: names
            .name(path)
            .or_else(|| unlisted.map(|(_, name)| name.to_string()))
            .unwrap_or_else(|| spelled(path)),
        category: listed.or_else(|| unlisted.map(|_| "Mods".to_string())),
        count,
        chance,
    })
}

/// The credits or Endo `count` times the bundle or pick-up `path` gives.
/// `None` when it is something else.
pub(crate) fn currency_reward(
    path: &str,
    count: u32,
    chance: f64,
    bundles: &HashMap<String, CurrencyBundle>,
) -> Option<TableReward> {
    let (name, amount) = match bundles.get(path) {
        Some(bundle) => (bundle.currency.as_str(), bundle.amount),
        None => ("Credits", credits(path)?),
    };
    Some(TableReward {
        unique_name: format!("/_currency/{name}"),
        name: name.to_string(),
        // As the catalogue lists its currencies.
        category: Some("Miscellaneous".to_string()),
        count: amount.saturating_mul(count),
        chance,
    })
}

/// The credits a pick-up gives by its name, for one the bundles lack.
fn credits(path: &str) -> Option<u32> {
    path.strip_prefix(CREDIT_PICKUPS)?
        .strip_suffix("Credits")?
        .parse()
        .ok()
}

/// The last part of a path as words: "Garuda Systems Blueprint".
pub(crate) fn spelled(path: &str) -> String {
    let last = path.rsplit('/').next().unwrap_or(path);
    let mut words = String::with_capacity(last.len() + 4);
    for (i, c) in last.char_indices() {
        if i > 0 && c.is_uppercase() {
            words.push(' ');
        }
        words.push(c);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::NameResolver;
    use crate::types::WfcdItem;
    use serde_json::json;

    #[test]
    fn reward_tables_have_named_rewards_with_their_chance() {
        let table = format!("{}TierATableBRewards", KEPT_FOLDERS[0]);
        let reward = |path: &str, count: u32| json!({ "type": path, "itemCount": count, "probability": 0.2 });
        let export = json!({
            table.clone(): [
                [
                    reward("/Lotus/StoreItems/Types/Items/MiscItems/OxiumAlloy", 100),
                    reward("/Lotus/StoreItems/Upgrades/Mods/FusionBundles/RareFusionBundle", 5),
                    reward("/Lotus/StoreItems/Types/StoreItems/CreditBundles/Zariman/TableACreditsCommon", 1),
                ],
                [
                    reward("/Lotus/StoreItems/Types/PickUps/Credits/1500Credits", 2),
                    reward("/Lotus/StoreItems/Types/Recipes/WarframeRecipes/GarudaSystemsBlueprint", 1),
                    reward("/Lotus/StoreItems/Upgrades/Mods/Warframe/AvatarSlideBoostMod", 1),
                    { "type": "/Lotus/StoreItems/Types/NoChance", "itemCount": 1, "rarity": "RARE" },
                ],
            ],
            "/Lotus/Types/Game/MissionDecks/Other/TableARewards": [[reward("/Lotus/A", 1)]],
        });
        let items: Vec<WfcdItem> = serde_json::from_value(json!([{
            "unique_name": "/Lotus/Types/Items/MiscItems/OxiumAlloy", "name": "Oxium", "category": "Resources",
            "item_type": "", "product_category": "",
        }]))
        .expect("the item is complete");
        let names = VendorNames {
            items: items.iter().map(|i| (i.unique_name.as_str(), i)).collect(),
            resolver: &NameResolver::default(),
            blueprint_results: &HashMap::new(),
            bundles: None,
            dictionary: None,
        };
        let bundle = json!({ "uniqueName": "/Lotus/Upgrades/Mods/FusionBundles/RareFusionBundle", "fusionPoints": 80 });
        let fusion_core = json!({ "uniqueName": "/Lotus/Upgrades/Mods/Other", "fusionPoints": 5 });
        let credit_bundles = json!({
            "/Lotus/Types/StoreItems/CreditBundles/Zariman/TableACreditsCommon": { "credits": 15000 },
            "/Lotus/Types/StoreItems/CreditBundles/Broken": { "credits": "many" },
        });
        let bundles = currency_bundles(&[&bundle, &fusion_core], Some(&credit_bundles));
        assert_eq!(bundles.len(), 2);
        let tables = parse_reward_tables(Some(&export), &names, &bundles);
        assert_eq!(tables.len(), 1);
        let found: Vec<Vec<_>> = tables[&table]
            .iter()
            .map(|part| {
                part.iter()
                    .map(|r| (r.name.as_str(), r.count, r.category.as_deref()))
                    .collect()
            })
            .collect();
        assert_eq!(
            found,
            [
                vec![
                    ("Oxium", 100, Some("Resources")),
                    ("Endo", 400, Some("Miscellaneous")),
                    ("Credits", 15000, Some("Miscellaneous"))
                ],
                vec![
                    ("Credits", 3000, Some("Miscellaneous")),
                    ("Garuda Systems Blueprint", 1, None),
                    ("Maglev", 1, Some("Mods")),
                ],
            ]
        );
        assert!(parse_reward_tables(None, &names, &bundles).is_empty());
    }
}
