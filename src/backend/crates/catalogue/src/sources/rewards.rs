//! Public Export Plus `ExportRewards.json`: what the bounties give.

use std::collections::HashMap;

use hexdesk_model::ItemId;
use serde_json::Value;

use super::vendors::VendorNames;
use crate::types::TableReward;

/// The folders of the bounty tables. The export has the tables of every
/// mission; only these are kept.
const BOUNTY_FOLDERS: [&str; 6] = [
    "/Lotus/Types/Game/MissionDecks/EidolonJobMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/DeimosMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/ZarimanJobMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/EntratiLabJobMissionReward/",
    "/Lotus/Types/Game/MissionDecks/1999MissionRewards/",
];

/// Where credit rewards are: `…/1500Credits` gives 1,500 credits.
const CREDIT_PICKUPS: &str = "/Lotus/Types/PickUps/Credits/";

/// What a bundle of credits or Endo gives: the currency and the amount.
pub(crate) type CurrencyBundles<'a> = HashMap<&'a str, (&'static str, u32)>;

/// The bundles of credits, from ExportCreditBundles, and of Endo, from the
/// WFCD items, which call the amount fusion points.
pub(crate) fn currency_bundles<'a>(
    items: &[&'a Value],
    credit_bundles: Option<&'a Value>,
) -> CurrencyBundles<'a> {
    let amount = |value: &Value| {
        let amount = u32::try_from(value.as_u64()?).ok()?;
        (amount > 0).then_some(amount)
    };
    let endo = items.iter().filter_map(|item| {
        let path = item["uniqueName"].as_str()?;
        let points = amount(&item["fusionPoints"])?;
        path.contains("/FusionBundles/")
            .then_some((path, ("Endo", points)))
    });
    let credits = credit_bundles
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(path, bundle)| {
            Some((path.as_str(), ("Credits", amount(&bundle["credits"])?)))
        });
    endo.chain(credits).collect()
}

/// Reward table path → the rewards of each of its parts, with their names.
pub(crate) fn parse_bounty_tables(
    json: Option<&Value>,
    names: &VendorNames<'_>,
    bundles: &CurrencyBundles<'_>,
) -> HashMap<String, Vec<Vec<TableReward>>> {
    let Some(tables) = json.and_then(Value::as_object) else {
        return HashMap::new();
    };
    tables
        .iter()
        .filter(|(path, _)| BOUNTY_FOLDERS.iter().any(|f| path.starts_with(f)))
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
    bundles: &CurrencyBundles<'_>,
) -> Option<TableReward> {
    let path = ItemId::from_path(reward["type"].as_str()?);
    let path = path.as_str();
    let count = u32::try_from(reward["itemCount"].as_u64()?).ok()?;
    let chance = reward["probability"].as_f64()?;
    let currency = bundles
        .get(path)
        .copied()
        .or_else(|| Some(("Credits", credits(path)?)));
    if let Some((name, amount)) = currency {
        return Some(TableReward {
            unique_name: format!("/_currency/{name}"),
            name: name.to_string(),
            // As the catalogue lists its currencies.
            category: Some("Miscellaneous".to_string()),
            count: amount.checked_mul(count)?,
            chance,
        });
    }
    Some(TableReward {
        unique_name: path.to_string(),
        name: names.name(path).unwrap_or_else(|| spelled(path)),
        category: names.items.get(path).map(|item| item.category.clone()),
        count,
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
fn spelled(path: &str) -> String {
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
    fn bounty_tables_have_named_rewards_with_their_chance() {
        let table = format!("{}TierATableBRewards", BOUNTY_FOLDERS[0]);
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
        let tables = parse_bounty_tables(Some(&export), &names, &bundles);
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
                    ("Garuda Systems Blueprint", 1, None)
                ],
            ]
        );
        assert!(parse_bounty_tables(None, &names, &bundles).is_empty());
    }
}
