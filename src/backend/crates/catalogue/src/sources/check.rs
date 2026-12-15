//! Whether a source body is complete and plausible enough to build from.

use std::collections::HashSet;
use std::fmt;

use hexdesk_model::{Bounds, Implausible};
use serde_json::{Map, Value};

use super::drops::DESCENDIA;

/// The shape a source body must have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A WFCD category: a list of items with a path and a name.
    Items,
    /// Public Export Plus recipes by blueprint path.
    Recipes,
    /// Public Export Plus resources by path.
    Resources,
    /// Display text by language key.
    Dictionary,
    /// Offers by syndicate.
    Syndicates,
    /// Public Export Plus cosmetics and Honoria by path.
    Flavour,
    /// Public Export Plus mission keys by path.
    Keys,
    /// Public Export Plus bundles by item path.
    Bundles,
    /// Public Export Plus syndicates by affiliation tag.
    ExportSyndicates,
    /// Public Export Plus Nightwave challenges by path.
    Nightwave,
    /// Public Export Plus challenges by path.
    Challenges,
    /// Public Export Plus reward tables by path.
    Rewards,
    /// WFCD drop tables of activities without a mission node.
    DropTables,
    /// Public Export Plus vendor manifests by path.
    Vendors,
    /// Ducat values by item name.
    DucatExceptions,
}

/// Why a body is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyError {
    /// It is not JSON.
    Syntax(String),
    /// It is JSON of another kind.
    Shape(&'static str),
    /// More than one record in a hundred lacks what every record has.
    Records {
        invalid: usize,
        total: usize,
    },
    Count(Implausible),
}

impl fmt::Display for BodyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BodyError::Syntax(error) => write!(f, "not JSON: {error}"),
            BodyError::Shape(expected) => write!(f, "not {expected}"),
            BodyError::Records { invalid, total } => {
                write!(f, "{invalid} of {total} records are invalid")
            }
            BodyError::Count(error) => error.fmt(f),
        }
    }
}

/// The most ducats a part can plausibly be worth.
const MAX_DUCATS: u64 = 1000;
/// The most of one component a recipe can plausibly ask for or make.
const MAX_COUNT: u64 = 10_000_000;
/// The most parts a reward table and rewards one part can plausibly have.
const MAX_TABLE_PARTS: usize = 32;
const MAX_PART_REWARDS: usize = 1_000;
/// The most standing a Nightwave challenge can plausibly give.
const MAX_CHALLENGE_STANDING: u64 = 100_000;

fn is_path(text: &str) -> bool {
    text.starts_with('/')
}

fn is_text(value: &Value, field: &str) -> bool {
    value[field].as_str().is_some_and(|s| !s.trim().is_empty())
}

fn is_count(value: &Value) -> bool {
    value.is_null() || value.as_u64().is_some_and(|n| n <= MAX_COUNT)
}

fn is_recipe(recipe: &Value) -> bool {
    recipe["resultType"].as_str().is_some_and(is_path)
        && is_count(&recipe["num"])
        && recipe["ingredients"].as_array().is_some_and(|list| {
            list.iter().all(|part| {
                part["ItemType"].as_str().is_some_and(is_path) && is_count(&part["ItemCount"])
            })
        })
}

/// Whether a reward has an item, an amount, and a chance or a rarity.
fn is_table_reward(reward: &Value) -> bool {
    let chance = reward["probability"].as_f64();
    reward["type"].as_str().is_some_and(is_path)
        && reward["itemCount"]
            .as_u64()
            .is_some_and(|n| (1..=MAX_COUNT).contains(&n))
        && match chance {
            Some(chance) => (0.0..=1.0).contains(&chance),
            None => is_text(reward, "rarity"),
        }
}

/// Whether a drop table has a title and rewards with a name and a chance in
/// percent.
fn is_drop_table(table: &Value) -> bool {
    is_text(table, "objectiveName")
        && table["rewards"].as_array().is_some_and(|rewards| {
            (1..=MAX_PART_REWARDS).contains(&rewards.len())
                && rewards.iter().all(|reward| {
                    is_text(reward, "itemName")
                        && reward["chance"]
                            .as_f64()
                            .is_some_and(|chance| (0.0..=100.0).contains(&chance))
                })
        })
}

/// Counts the valid ones of `records`, refusing a body with too many others.
fn count_valid(total: usize, records: impl Iterator<Item = bool>) -> Result<usize, BodyError> {
    let valid = records.filter(|valid| *valid).count();
    let invalid = total - valid;
    if invalid * 100 > total {
        return Err(BodyError::Records { invalid, total });
    }
    Ok(valid)
}

fn count_entries(
    map: &Map<String, Value>,
    valid: impl Fn(&str, &Value) -> bool,
) -> Result<usize, BodyError> {
    count_valid(map.len(), map.iter().map(|(key, value)| valid(key, value)))
}

fn object<'a>(
    value: &'a Value,
    expected: &'static str,
) -> Result<&'a Map<String, Value>, BodyError> {
    value.as_object().ok_or(BodyError::Shape(expected))
}

/// Parses `body` and checks its shape, its records and how many distinct
/// records it holds. An item listed twice counts once.
pub(crate) fn parse(shape: Shape, bounds: Bounds, body: &str) -> Result<Value, BodyError> {
    let json: Value =
        serde_json::from_str(body).map_err(|error| BodyError::Syntax(error.to_string()))?;
    let count = match shape {
        Shape::Items => {
            let list = json.as_array().ok_or(BodyError::Shape("a list of items"))?;
            let mut paths: HashSet<&str> = HashSet::with_capacity(list.len());
            count_valid(
                list.len(),
                list.iter().map(|item| match item["uniqueName"].as_str() {
                    Some(path) if is_path(path) && is_text(item, "name") => {
                        paths.insert(path);
                        true
                    }
                    _ => false,
                }),
            )?;
            paths.len()
        }
        Shape::Recipes => count_entries(object(&json, "recipes by path")?, |path, recipe| {
            is_path(path) && is_recipe(recipe)
        })?,
        Shape::Resources => count_entries(object(&json, "resources by path")?, |path, r| {
            is_path(path) && is_text(r, "name")
        })?,
        Shape::Dictionary => {
            count_entries(object(&json, "text by key")?, |_, text| text.is_string())?
        }
        Shape::Syndicates => {
            let offers = object(&json["syndicates"], "offers by syndicate")?;
            count_entries(offers, |_, list| {
                list.as_array()
                    .is_some_and(|list| !list.is_empty() && list.iter().all(|o| is_text(o, "item")))
            })?
        }
        Shape::Flavour => count_entries(object(&json, "flavour items by path")?, |path, entry| {
            path.starts_with("/Lotus/")
                && entry.is_object()
                && entry.get("name").is_none_or(|name| {
                    name.as_str()
                        .is_some_and(|s| s.is_empty() || s.starts_with("/Lotus/Language/"))
                })
        })?,
        Shape::Keys => count_entries(object(&json, "mission keys by path")?, |path, entry| {
            path.starts_with("/Lotus/")
                && entry.is_object()
                && entry.get("name").is_none_or(Value::is_string)
        })?,
        Shape::Bundles => count_entries(object(&json, "bundles by item path")?, |path, entry| {
            path.starts_with("/Lotus/")
                && entry.get("name").is_none_or(|name| {
                    name.as_str()
                        .is_some_and(|s| s.starts_with("/Lotus/Language/"))
                })
                && entry["components"].as_array().is_some_and(|items| {
                    (1..=256).contains(&items.len())
                        && items.iter().all(|item| {
                            item["typeName"]
                                .as_str()
                                .is_some_and(|path| path.starts_with("/Lotus/"))
                                && item["purchaseQuantity"]
                                    .as_u64()
                                    .is_some_and(|n| (1..=MAX_COUNT).contains(&n))
                        })
                })
        })?,
        Shape::ExportSyndicates => {
            let syndicates = object(&json, "syndicates by affiliation tag")?;
            for tag in [
                "ArbitersSyndicate",
                "CetusSyndicate",
                "EntratiLabSyndicate",
                "HexSyndicate",
                "LibrarySyndicate",
                "ZarimanSyndicate",
            ] {
                if syndicates
                    .get(tag)
                    .and_then(|entry| entry["favours"].as_array())
                    .is_none_or(Vec::is_empty)
                {
                    return Err(BodyError::Shape("a complete syndicate export"));
                }
            }
            count_entries(syndicates, |tag, entry| {
                entry["uniqueName"]
                    .as_str()
                    .and_then(|path| path.strip_prefix("/Lotus/Syndicates/"))
                    .and_then(|path| path.rsplit('/').next())
                    == Some(tag)
                    && entry["name"]
                        .as_str()
                        .is_some_and(|s| s.starts_with("/Lotus/Language/"))
                    && entry["favours"].as_array().is_some_and(|offers| {
                        offers.len() <= 2_000
                            && offers.iter().all(|offer| {
                                offer["storeItem"]
                                    .as_str()
                                    .is_some_and(|path| path.starts_with("/Lotus/"))
                                    && offer["standingCost"]
                                        .as_u64()
                                        .is_some_and(|n| n <= 1_000_000)
                                    && offer["creditsCost"]
                                        .as_u64()
                                        .is_some_and(|n| n <= 100_000_000)
                                    && offer["requiredLevel"].as_u64().is_some_and(|n| n <= 1_000)
                            })
                    })
            })?
        }
        Shape::Nightwave => {
            let challenges = object(&json["challenges"], "Nightwave challenges by path")?;
            let is_key = |value: &Value| {
                value
                    .as_str()
                    .is_some_and(|s| s.starts_with("/Lotus/Language/"))
            };
            count_entries(challenges, |path, entry| {
                path.starts_with("/Lotus/")
                    && is_key(&entry["name"])
                    && is_key(&entry["description"])
                    && entry["standing"]
                        .as_u64()
                        .is_some_and(|n| n <= MAX_CHALLENGE_STANDING)
                    && entry["required"].as_u64().is_some_and(|n| n <= MAX_COUNT)
            })?
        }
        // Title challenges have no text, and only some challenges count.
        Shape::Challenges => count_entries(object(&json, "challenges by path")?, |path, entry| {
            let is_key = |value: &Value| value.is_null() || value.as_str().is_some_and(is_path);
            path.starts_with("/Lotus/")
                && entry.is_object()
                && is_key(&entry["name"])
                && is_key(&entry["description"])
                && is_count(&entry["requiredCount"])
        })?,
        Shape::Rewards => count_entries(object(&json, "reward tables by path")?, |path, table| {
            is_path(path)
                && table.as_array().is_some_and(|parts| {
                    (1..=MAX_TABLE_PARTS).contains(&parts.len())
                        && parts.iter().all(|part| {
                            part.as_array().is_some_and(|rewards| {
                                rewards.len() <= MAX_PART_REWARDS
                                    && rewards.iter().all(is_table_reward)
                            })
                        })
                })
        })?,
        Shape::DropTables => {
            let tables = json["transientRewards"]
                .as_array()
                .ok_or(BodyError::Shape("a list of drop tables"))?;
            let is_listed = |title: &str| {
                tables
                    .iter()
                    .any(|table| table["objectiveName"].as_str() == Some(title))
            };
            if !DESCENDIA.iter().all(|(title, _)| is_listed(title)) {
                return Err(BodyError::Shape("drop tables with those of The Descendia"));
            }
            count_valid(tables.len(), tables.iter().map(is_drop_table))?
        }
        Shape::Vendors => count_entries(object(&json, "vendor manifests by path")?, |path, v| {
            is_path(path)
                && v["items"].as_array().is_some_and(|items| {
                    items
                        .iter()
                        .all(|item| item["storeItem"].as_str().is_some_and(is_path))
                })
        })?,
        Shape::DucatExceptions => {
            let values = object(&json["exceptions"], "ducats by item name")?;
            count_entries(values, |_, ducats| {
                ducats.as_u64().is_some_and(|n| n <= MAX_DUCATS)
            })?
        }
    };
    bounds.check("records", count).map_err(BodyError::Count)?;
    Ok(json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FEW: Bounds = Bounds::new(2, 4);

    fn items(paths: &[&str]) -> String {
        let list: Vec<Value> = paths
            .iter()
            .map(|path| json!({ "uniqueName": path, "name": "Item" }))
            .collect();
        Value::from(list).to_string()
    }

    fn refused(shape: Shape, body: &str) -> BodyError {
        parse(shape, FEW, body).expect_err("the body is refused")
    }

    #[test]
    fn a_complete_category_is_accepted() {
        assert!(parse(Shape::Items, FEW, &items(&["/a", "/b"])).is_ok());
    }

    #[test]
    fn a_malformed_or_cut_off_body_is_refused() {
        let whole = items(&["/a", "/b"]);
        assert!(matches!(
            refused(Shape::Items, &whole[..whole.len() - 3]),
            BodyError::Syntax(_)
        ));
        assert!(matches!(
            refused(Shape::Items, "<html>502</html>"),
            BodyError::Syntax(_)
        ));
    }

    #[test]
    fn a_body_of_another_kind_is_refused() {
        assert!(matches!(
            refused(Shape::Items, r#"{"message":"Not Found"}"#),
            BodyError::Shape(_)
        ));
        for shape in [
            Shape::Recipes,
            Shape::Resources,
            Shape::Dictionary,
            Shape::Syndicates,
            Shape::Nightwave,
            Shape::Challenges,
            Shape::Rewards,
            Shape::Vendors,
            Shape::DucatExceptions,
        ] {
            assert!(matches!(refused(shape, "[]"), BodyError::Shape(_)));
        }
    }

    #[test]
    fn a_partial_oversized_or_empty_list_is_refused() {
        for paths in [&[][..], &["/a"], &["/a", "/b", "/c", "/d", "/e"]] {
            assert!(matches!(
                refused(Shape::Items, &items(paths)),
                BodyError::Count(_)
            ));
        }
    }

    #[test]
    fn duplicated_items_count_once() {
        assert!(matches!(
            refused(Shape::Items, &items(&["/a", "/a", "/a"])),
            BodyError::Count(_)
        ));
    }

    #[test]
    fn records_without_their_fields_are_refused() {
        let body = json!([{ "uniqueName": "/a", "name": "A" }, { "uniqueName": "b", "name": "B" }, { "uniqueName": "/c", "name": " " }]);
        assert_eq!(
            refused(Shape::Items, &body.to_string()),
            BodyError::Records {
                invalid: 2,
                total: 3
            }
        );
    }

    #[test]
    fn vendor_manifests_need_items_with_a_store_path() {
        let offer = |store: Value| json!({ "storeItem": store, "quantity": 1 });
        let body = |second: Value| {
            json!({
                "/Vendors/A": { "items": [offer(json!("/Lotus/StoreItems/A"))] },
                "/Vendors/B": second,
            })
            .to_string()
        };
        assert!(parse(Shape::Vendors, FEW, &body(json!({ "items": [] }))).is_ok());
        for second in [
            json!({ "items": [offer(json!("A"))] }),
            json!({ "items": [offer(json!(5))] }),
            json!({ "items": {} }),
            json!({}),
        ] {
            assert!(
                matches!(
                    refused(Shape::Vendors, &body(second.clone())),
                    BodyError::Records { .. }
                ),
                "{second}"
            );
        }
        let manifests = |n: usize| {
            let map: Map<String, Value> = (0..n)
                .map(|i| (format!("/Vendors/{i}"), json!({ "items": [] })))
                .collect();
            Value::Object(map).to_string()
        };
        for n in [0, 1, 5] {
            assert!(
                matches!(refused(Shape::Vendors, &manifests(n)), BodyError::Count(_)),
                "{n} manifests"
            );
        }
    }

    #[test]
    fn challenges_can_lack_texts_but_not_have_wrong_ones() {
        let body = |second: Value| {
            json!({ "/Lotus/A": { "countedRewards": [] }, "/Lotus/B": second }).to_string()
        };
        let whole = json!({ "name": "/Lotus/Language/A", "description": "/Lotus/Language/B", "requiredCount": 5 });
        assert!(parse(Shape::Challenges, FEW, &body(whole)).is_ok());
        for wrong in [
            json!([]),
            json!({ "name": "Artist" }),
            json!({ "description": 5 }),
            json!({ "requiredCount": -1 }),
            json!({ "requiredCount": "5" }),
        ] {
            assert!(
                matches!(
                    refused(Shape::Challenges, &body(wrong.clone())),
                    BodyError::Records { .. }
                ),
                "{wrong}"
            );
        }
    }

    #[test]
    fn reward_tables_need_items_amounts_and_plausible_chances() {
        let body = |second: Value| {
            let reward = json!({ "type": "/Lotus/A", "itemCount": 1, "probability": 0.25 });
            json!({ "/Lotus/A": [[reward]], "/Lotus/B": second }).to_string()
        };
        for accepted in [
            json!([[{ "type": "/Lotus/B", "itemCount": 3, "rarity": "RARE" }], []]),
            json!([[{ "type": "/Lotus/B", "itemCount": 3, "probability": 1.0 }]]),
        ] {
            assert!(
                parse(Shape::Rewards, FEW, &body(accepted.clone())).is_ok(),
                "{accepted}"
            );
        }
        for wrong in [
            json!([]),
            json!({}),
            json!([{}]),
            json!([[{ "type": "B", "itemCount": 1, "probability": 0.5 }]]),
            json!([[{ "type": "/Lotus/B", "itemCount": 0, "probability": 0.5 }]]),
            json!([[{ "type": "/Lotus/B", "itemCount": 1, "probability": 1.5 }]]),
            json!([[{ "type": "/Lotus/B", "itemCount": 1 }]]),
        ] {
            assert!(
                matches!(
                    refused(Shape::Rewards, &body(wrong.clone())),
                    BodyError::Records { .. }
                ),
                "{wrong}"
            );
        }
    }

    #[test]
    fn drop_tables_need_the_descendia_and_plausible_chances() {
        let body = |change: &dyn Fn(&mut Vec<Value>)| {
            let reward = json!([{ "itemName": "3X Arcane Ice", "rarity": "Rare", "chance": 3.7 }]);
            let mut tables: Vec<Value> = DESCENDIA
                .iter()
                .map(|(title, _)| json!({ "objectiveName": title, "rewards": reward }))
                .collect();
            change(&mut tables);
            json!({ "transientRewards": tables }).to_string()
        };
        let parse = |body: &str| parse(Shape::DropTables, Bounds::new(2, 20), body);
        assert!(parse(&body(&|_| {})).is_ok());
        assert!(matches!(
            parse(&body(&|tables| {
                tables.pop();
            })),
            Err(BodyError::Shape(_))
        ));
        for (field, value) in [
            ("chance", json!(101)),
            ("chance", json!("3.7")),
            ("itemName", json!(" ")),
        ] {
            let body = body(&|tables| tables[0]["rewards"][0][field] = value.clone());
            assert!(
                matches!(parse(&body), Err(BodyError::Records { .. })),
                "{field}"
            );
        }
        assert!(matches!(
            parse(&body(&|tables| tables[0]["rewards"] = json!([]))),
            Err(BodyError::Records { .. })
        ));
        assert!(matches!(parse("[]"), Err(BodyError::Shape(_))));
        assert!(matches!(parse("<html>"), Err(BodyError::Syntax(_))));
    }

    #[test]
    fn nightwave_challenges_need_text_keys_and_plausible_numbers() {
        let body = |field: &str, value: Value| {
            let challenge = json!({
                "name": "/Lotus/Language/A_Name", "description": "/Lotus/Language/A_Description",
                "standing": 1000, "required": 15,
            });
            let mut changed = challenge.clone();
            changed[field] = value;
            json!({ "challenges": { "/Lotus/A": challenge, "/Lotus/B": changed } }).to_string()
        };
        assert!(parse(Shape::Nightwave, FEW, &body("standing", json!(7000))).is_ok());
        for (field, value) in [
            ("name", json!("Artist")),
            ("description", Value::Null),
            ("standing", json!(-1)),
            ("standing", json!(1_000_000)),
            ("required", json!("15")),
        ] {
            assert!(
                matches!(
                    refused(Shape::Nightwave, &body(field, value.clone())),
                    BodyError::Records { .. }
                ),
                "{field}: {value}"
            );
        }
    }

    #[test]
    fn flavour_records_can_explicitly_have_no_translation() {
        let body = |untranslated| {
            json!({
            "/Lotus/Types/Items/Titles/RoatheTitles/TitleArgon": { "name": "/Lotus/Language/Titles/TitleArgonDesc" },
            "/Lotus/Types/Items/Titles/InternalTitle": { "name": untranslated },
        }).to_string()
        };
        assert!(parse(Shape::Flavour, FEW, &body(json!(""))).is_ok());
        assert!(parse(Shape::Flavour, FEW, &body(json!(123))).is_err());
    }

    #[test]
    fn key_records_can_have_localization_keys_literal_labels_or_no_name() {
        let body = json!({
            "/Lotus/Types/Keys/GrendelKeyA": { "name": "/Lotus/Language/Items/GrendelChassisKeyName" },
            "/Lotus/Types/Keys/Test": { "name": "DESIGN TEST KEY" },
            "/Lotus/Types/Keys/Internal": {}
        }).to_string();
        assert!(parse(Shape::Keys, FEW, &body).is_ok());
    }

    #[test]
    fn bundle_components_need_item_paths_and_positive_quantities() {
        let body = |quantity| {
            json!({
            "/Lotus/Bundle": { "components": [{ "typeName": "/Lotus/StoreItems/A", "purchaseQuantity": quantity }] }
        }).to_string()
        };
        assert!(parse(Shape::Bundles, Bounds::new(1, 4), &body(1)).is_ok());
        assert!(parse(Shape::Bundles, Bounds::new(1, 4), &body(0)).is_err());
    }

    #[test]
    fn syndicate_export_requires_the_established_shops_and_valid_favour_costs() {
        let tags = [
            "ArbitersSyndicate",
            "CetusSyndicate",
            "EntratiLabSyndicate",
            "HexSyndicate",
            "LibrarySyndicate",
            "ZarimanSyndicate",
        ];
        let mut body: Map<String, Value> = tags.into_iter().map(|tag| (tag.into(), json!({
            "name": "/Lotus/Language/Syndicates/Test",
            "uniqueName": format!("/Lotus/Syndicates/{tag}"),
            "favours": [{ "storeItem": "/Lotus/StoreItems/A", "standingCost": 10, "creditsCost": 0, "requiredLevel": 1 }]
        }))).collect();
        let bounds = Bounds::new(6, 8);
        let check = |body: Map<String, Value>| {
            parse(
                Shape::ExportSyndicates,
                bounds,
                &Value::Object(body).to_string(),
            )
        };
        assert!(check(body.clone()).is_ok());
        body.get_mut("HexSyndicate").unwrap()["favours"][0]["standingCost"] = json!("10");
        assert!(matches!(
            check(body.clone()),
            Err(BodyError::Records { .. })
        ));
        body.remove("HexSyndicate");
        assert!(matches!(check(body), Err(BodyError::Shape(_))));
    }

    #[test]
    fn numbers_outside_their_bounds_are_refused() {
        let recipe = |count: Value| {
            json!({
                "/a": { "resultType": "/x", "num": 1, "ingredients": [{ "ItemType": "/i", "ItemCount": count }] },
                "/b": { "resultType": "/y", "ingredients": [] },
            })
            .to_string()
        };
        assert!(parse(Shape::Recipes, FEW, &recipe(json!(5))).is_ok());
        for count in [json!(-1), json!(99_999_999_999_u64), json!("5")] {
            assert!(matches!(
                refused(Shape::Recipes, &recipe(count)),
                BodyError::Records { .. }
            ));
        }
        let ducats = |value: u64| json!({ "exceptions": { "a": 15, "b": value } }).to_string();
        assert!(parse(Shape::DucatExceptions, FEW, &ducats(100)).is_ok());
        assert!(matches!(
            refused(Shape::DucatExceptions, &ducats(5000)),
            BodyError::Records { .. }
        ));
    }
}
