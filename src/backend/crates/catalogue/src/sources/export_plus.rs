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
