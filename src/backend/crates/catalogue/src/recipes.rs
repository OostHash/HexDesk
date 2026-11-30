//! Recipe trees: what an item is crafted from, down to raw resources.

use std::collections::HashMap;

use tracing::warn;

use crate::names::NameResolver;
use crate::sources::export_plus::ExportRecipe;
use crate::types::{RecipeComponent, WfcdItem};

/// Names for recipe tree nodes: the final catalogue names, over the names
/// items had before renaming, which still cover items no longer listed.
pub(crate) fn recipe_tree_names(
    mut before: HashMap<String, String>,
    items: &[WfcdItem],
) -> HashMap<String, String> {
    before.extend(
        items
            .iter()
            .map(|i| (i.unique_name.clone(), i.name.clone())),
    );
    before
}

/// Label for a node in a recipe tree: the catalogue's name, else DE's name
/// tables. A uniqueName no table knows is shown as its own last path segment,
/// verbatim, so the gap is visible rather than dressed up as a real name.
pub(crate) fn tree_node_name(
    unique: &str,
    display_names: &HashMap<String, String>,
    resolver: &NameResolver,
) -> String {
    display_names
        .get(unique)
        .cloned()
        .or_else(|| resolver.resolve(unique))
        .unwrap_or_else(|| {
            warn!(unique, "no name known for recipe ingredient");
            unique.rsplit('/').next().unwrap_or(unique).to_string()
        })
}

/// Build a recipe node. Prefers DE's ExportRecipes for sub-ingredients;
/// falls back to WFCD nested `components` for items not in ExportRecipes.
#[derive(Clone, Copy)]
pub(crate) struct RecipeCtx<'a> {
    pub(crate) display_names: &'a HashMap<String, String>,
    pub(crate) resolver: &'a NameResolver,
    pub(crate) export_recipes: &'a HashMap<String, ExportRecipe>,
}

pub(crate) fn build_recipe_node(
    unique_name: String,
    name: String,
    count: u32,
    wfcd_json: Option<&serde_json::Value>,
    ctx: RecipeCtx<'_>,
    depth: u32,
) -> RecipeComponent {
    let RecipeCtx {
        display_names,
        resolver,
        export_recipes,
    } = ctx;
    if depth > 6 {
        return RecipeComponent {
            unique_name,
            name,
            count,
            result_count: 1,
            components: vec![],
        };
    }

    let (result_count, components) = if let Some(recipe) = export_recipes.get(&unique_name) {
        let blueprint_name = display_names
            .get(&recipe.blueprint_unique)
            .cloned()
            .unwrap_or_else(|| format!("{} Blueprint", name));

        let mut components = vec![RecipeComponent {
            unique_name: recipe.blueprint_unique.clone(),
            name: blueprint_name,
            count: 1,
            result_count: 1,
            components: vec![],
        }];

        for (item_type, item_count) in &recipe.ingredients {
            let item_name = tree_node_name(item_type, display_names, resolver);
            components.push(build_recipe_node(
                item_type.clone(),
                item_name,
                *item_count,
                None,
                ctx,
                depth + 1,
            ));
        }
        (recipe.result_count, components)
    } else if let Some(json) = wfcd_json {
        let comps = json
            .get("components")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| {
                        let cu = c["uniqueName"].as_str()?.trim().to_string();
                        // Resolve by uniqueName: the catalog first, then DE's name
                        // tables. WFCD's components[] carry no `name` to consult.
                        let cn = tree_node_name(&cu, display_names, resolver);
                        let cc = c["itemCount"].as_u64().unwrap_or(1) as u32;
                        Some(build_recipe_node(cu, cn, cc, Some(c), ctx, depth + 1))
                    })
                    .collect()
            })
            .unwrap_or_default();
        (1, comps)
    } else {
        (1, vec![])
    };

    RecipeComponent {
        unique_name,
        name,
        count,
        result_count,
        components,
    }
}
