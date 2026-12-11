//! Public Export Plus: DE's name tables, icons and recipes.

use std::collections::HashMap;

use tracing::warn;

use super::wfcd_items::strip_tags;

/// ExportResources × dict.en: uniqueName → English name.
pub(crate) fn parse_name_db(
    resources: Option<&serde_json::Value>,
    dict: Option<&serde_json::Value>,
) -> HashMap<String, String> {
    let (Some(resources), Some(dict)) = (
        resources.and_then(|v| v.as_object()),
        dict.and_then(|v| v.as_object()),
    ) else {
        warn!("ExportResources/dict.en unavailable — component names will not resolve");
        return HashMap::new();
    };
    resources
        .iter()
        .filter_map(|(unique, entry)| {
            let key = entry.get("name")?.as_str()?;
            let text = strip_tags(dict.get(key)?.as_str()?);
            (!text.is_empty()).then(|| (unique.clone(), text.to_string()))
        })
        .collect()
}

/// ExportResources: uniqueName → icon file name. The image host serves DE's icons
/// under the bare file name of the `icon` path.
pub(crate) fn parse_icon_db(resources: Option<&serde_json::Value>) -> HashMap<String, String> {
    resources
        .and_then(|v| v.as_object())
        .map(|obj| {
            obj.iter()
                .filter_map(|(unique, entry)| {
                    let file = entry.get("icon")?.as_str()?.rsplit('/').next()?;
                    (!file.is_empty()).then(|| (unique.clone(), file.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// ExportRecipes: blueprint path → crafted path, for every entry that has one.
pub(crate) fn parse_blueprint_results(json: Option<&serde_json::Value>) -> HashMap<String, String> {
    json.and_then(|v| v.as_object())
        .map(|obj| {
            obj.iter()
                .filter_map(|(bp, entry)| {
                    Some((bp.clone(), entry.get("resultType")?.as_str()?.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// One entry from the recipe data: the blueprint consumed + raw ingredients + result count.
pub(crate) struct ExportRecipe {
    pub(crate) blueprint_unique: String,
    pub(crate) ingredients: Vec<(String, u32)>,
    pub(crate) result_count: u32,
}

/// Read DE's recipe export, keyed by resultType (= what gets crafted).
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all)]
pub(crate) fn parse_export_recipes(
    json: Option<&serde_json::Value>,
) -> HashMap<String, ExportRecipe> {
    let mut map: HashMap<String, ExportRecipe> = HashMap::new();
    let json = match json {
        Some(j) => j,
        None => return map,
    };

    // warframe-public-export-plus format:
    //   { "/Lotus/Types/Recipes/...Blueprint": { "resultType": "...", "num": 1, "ingredients": [...] } }
    if let Some(obj) = json.as_object() {
        for (blueprint_unique, entry) in obj {
            let result_type = match entry["resultType"].as_str() {
                Some(s) => s.to_string(),
                None => continue,
            };
            let result_count = entry["num"].as_u64().unwrap_or(1) as u32;
            let ingredients: Vec<(String, u32)> = entry["ingredients"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|ing| {
                            let item_type = ing["ItemType"].as_str()?.to_string();
                            let count = ing["ItemCount"].as_u64().unwrap_or(1) as u32;
                            Some((item_type, count))
                        })
                        .collect()
                })
                .unwrap_or_default();
            if !ingredients.is_empty() {
                map.insert(
                    result_type,
                    ExportRecipe {
                        blueprint_unique: blueprint_unique.clone(),
                        ingredients,
                        result_count,
                    },
                );
            }
        }
    }
    map
}

/// The Honoria a name table lists, by path, with the name the game shows in
/// its Honoria list: the title text and "Honoria", such as "Chosen of
/// Margulis Honoria". Many Honoria share the plain name "Honoria"; their
/// title text is only in `titleTag`. A Honoria without a usable title text
/// keeps its plain name.
pub(crate) fn parse_honoria(
    table: Option<&serde_json::Value>,
    dict: Option<&serde_json::Value>,
) -> Vec<(String, String)> {
    let (Some(table), Some(dict)) = (
        table.and_then(|v| v.as_object()),
        dict.and_then(|v| v.as_object()),
    ) else {
        return Vec::new();
    };
    let text = |key: Option<&serde_json::Value>| {
        key.and_then(|k| k.as_str())
            .and_then(|k| dict.get(k))
            .and_then(|v| v.as_str())
    };
    table
        .iter()
        .filter(|(path, _)| path.contains("/Types/Items/Titles/"))
        .filter_map(|(path, entry)| {
            let title = text(entry.get("titleTag")).and_then(title_text);
            let name = match title {
                Some(title) => format!("{title} Honoria"),
                None => strip_tags(text(entry.get("name"))?).to_string(),
            };
            (!name.is_empty()).then(|| (path.clone(), name))
        })
        .collect()
}

/// The title of a title tag such as
/// `|NAME||BREAK||TITLE_START|Chosen of Margulis|TITLE_END|`.
fn title_text(tag: &str) -> Option<&str> {
    let start = tag.find("|TITLE_START|")? + "|TITLE_START|".len();
    let end = start + tag[start..].find("|TITLE_END|")?;
    let title = tag[start..end].trim();
    (!title.is_empty() && !title.contains('|')).then_some(title)
}

#[cfg(test)]
mod honoria_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn honoria_are_named_after_their_title() {
        let table = json!({
            "/Lotus/Types/Items/Titles/OldPeaceTitle": {
                "name": "/Lotus/Language/Titles/GenericTitle_MarketTitle",
                "titleTag": "/Lotus/Language/Titles/OldPeace"
            },
            "/Lotus/Types/Items/Titles/ArbitersOfHexisTitle": {
                "name": "/Lotus/Language/Titles/TitleArbitersOfHexis_Desc",
                "titleTag": "/Lotus/Language/Titles/TitleArbitersOfHexis"
            },
            "/Lotus/Types/Items/Titles/NoTag": {
                "name": "/Lotus/Language/Titles/GenericTitle_MarketTitle"
            },
            "/Lotus/Types/Items/Emotes/SomeEmote": {
                "name": "/Lotus/Language/Emotes/Some"
            }
        });
        let dict = json!({
            "/Lotus/Language/Titles/GenericTitle_MarketTitle": "Honoria",
            "/Lotus/Language/Titles/TitleArbitersOfHexis_Desc": "Seeker of Truth Honoria",
            "/Lotus/Language/Titles/OldPeace": "|NAME||BREAK||TITLE_START|Chosen of Margulis|TITLE_END|",
            "/Lotus/Language/Titles/TitleArbitersOfHexis": "|TITLE_START|Seeker of Truth|TITLE_END||BREAK||NAME|",
            "/Lotus/Language/Emotes/Some": "Some Emote"
        });
        let mut honoria = parse_honoria(Some(&table), Some(&dict));
        honoria.sort();
        assert_eq!(
            honoria,
            vec![
                (
                    "/Lotus/Types/Items/Titles/ArbitersOfHexisTitle".to_string(),
                    "Seeker of Truth Honoria".to_string()
                ),
                (
                    "/Lotus/Types/Items/Titles/NoTag".to_string(),
                    "Honoria".to_string()
                ),
                (
                    "/Lotus/Types/Items/Titles/OldPeaceTitle".to_string(),
                    "Chosen of Margulis Honoria".to_string()
                ),
            ]
        );
    }
}
