//! The rules that join the catalogue sources into one catalogue.

use std::collections::{HashMap, HashSet};

use tracing::{info, warn};

use crate::names::NameResolver;
use crate::recipes::{build_recipe_node, recipe_tree_names, tree_node_name, RecipeCtx};
use crate::sources::challenges::parse_bounty_challenges;
use crate::sources::drops::parse_drop_tables;
use crate::sources::ducats::{ducat_value_from_rarities, load_ducat_exceptions};
use crate::sources::export_plus::{
    parse_blueprint_results, parse_export_recipes, parse_honoria, parse_icon_db, parse_name_db,
};
use crate::sources::nightwave::parse_challenges;
use crate::sources::relics::{
    add_missing_relic_rewards, merge_relic_drops, parse_relic_drops, parse_relic_item_names,
    parse_relics_rewards,
};
use crate::sources::rewards::{currency_bundles, parse_reward_tables};
use crate::sources::syndicates::{apply_syndicate_export, parse_syndicate_store_catalog};
use crate::sources::vendors::{parse_vendor_catalog, VendorNames};
use crate::sources::wfcd_items::{strip_tags, wfcd_category_to_display};
use crate::types::{FetchResult, RecipeComponent, WfcdItem};

/// The parsed source bodies one build reads. A missing optional source is
/// `None` and costs only what it would have added.
#[derive(Clone, Copy, Default)]
pub struct Bodies<'a> {
    /// The WFCD category files by name, such as `("Mods", ...)`. Order does
    /// not matter: no uniqueName appears in two files, and the builder
    /// regroups by category.
    pub categories: &'a [(&'a str, &'a serde_json::Value)],
    pub recipes: Option<&'a serde_json::Value>,
    pub syndicates: Option<&'a serde_json::Value>,
    pub export_syndicates: Option<&'a serde_json::Value>,
    pub relics: Option<&'a serde_json::Value>,
    pub resources: Option<&'a serde_json::Value>,
    pub dict: Option<&'a serde_json::Value>,
    pub ducat_exceptions: Option<&'a serde_json::Value>,
    pub vendors: Option<&'a serde_json::Value>,
    pub bundles: Option<&'a serde_json::Value>,
    pub nightwave: Option<&'a serde_json::Value>,
    pub rewards: Option<&'a serde_json::Value>,
    pub drop_tables: Option<&'a serde_json::Value>,
    pub challenges: Option<&'a serde_json::Value>,
    pub credit_bundles: Option<&'a serde_json::Value>,
    pub vendor_name_tables: &'a [&'a serde_json::Value],
}

/// Builds the catalogue from the source bodies. Fails only when the WFCD
/// categories hold no usable item. `wiki_reward_names` is left empty: the
/// caller fills it from [`crate::sources::wiki`].
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all)]
pub fn build(bodies: Bodies<'_>) -> Result<FetchResult, String> {
    let all_items_raw: Vec<&serde_json::Value> = bodies
        .categories
        .iter()
        .filter_map(|(_, file)| file.as_array())
        .flatten()
        .collect();
    let Bodies {
        categories: _,
        recipes: recipes_json,
        syndicates: syndicates_json,
        export_syndicates,
        relics: relics_json,
        resources: resources_json,
        dict: dict_json,
        ducat_exceptions: ducat_exceptions_json,
        vendors: vendors_json,
        bundles,
        nightwave,
        rewards,
        drop_tables,
        challenges,
        credit_bundles,
        vendor_name_tables,
    } = bodies;
    let mut items: Vec<WfcdItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut raw_craftable: Vec<(String, &serde_json::Value)> = Vec::new();
    // relic_path → Vec<(item_unique, item_name, rarity)>
    // Built by inverting each item's drops[] array (item→relics stored per-item).
    // WFCD canonicalizes all refinements under the Bronze path — dedup at build time.
    let mut raw_drop_entries: HashMap<String, Vec<(String, String, String)>> = HashMap::new();

    // Group items by display category to preserve the two-pass structure below.
    let mut category_map: HashMap<String, Vec<&serde_json::Value>> = HashMap::new();
    for item in all_items_raw.iter() {
        let wfcd_cat = item.get("category").and_then(|v| v.as_str()).unwrap_or("");
        let display_cat = wfcd_category_to_display(wfcd_cat).to_string();
        category_map.entry(display_cat).or_default().push(item);
    }
    let mut all_files: Vec<(String, Vec<&serde_json::Value>)> = category_map.into_iter().collect();
    all_files.sort_by(|a, b| a.0.cmp(&b.0));

    // Pass 1: record all top-level unique_names before processing components.
    // "Bronco" (a standalone Secondary) must be known before it appears as a
    // component of "Akbolto" so it keeps "Secondary" not "Parts".
    let mut top_level_uniques: HashSet<String> = HashSet::new();
    let mut resolver = NameResolver {
        by_unique: parse_name_db(resources_json, dict_json),
        blueprint_result: parse_blueprint_results(recipes_json),
        relic_names: parse_relic_item_names(relics_json),
        top_level: HashMap::new(),
        icons: parse_icon_db(resources_json),
    };
    for (_, arr) in &all_files {
        for item in arr.iter() {
            if let Some(u) = item.get("uniqueName").and_then(|v| v.as_str()) {
                top_level_uniques.insert(u.trim().to_string());
                if let Some(n) = item.get("name").and_then(|v| v.as_str()) {
                    let n = strip_tags(n);
                    if n.len() >= 2 && n != "Blueprint" {
                        resolver
                            .top_level
                            .insert(u.trim().to_string(), n.to_string());
                    }
                }
            }
        }
    }
    let mut unresolved_components: Vec<String> = Vec::new();

    // Pass 2: full processing using cached data
    for (category, arr) in &all_files {
        for item in arr {
            let name = match item.get("name").and_then(|v| v.as_str()) {
                Some(n) => {
                    let s = strip_tags(n);
                    if s.len() < 2 {
                        continue;
                    }
                    if s == "Blueprint" {
                        continue;
                    }
                    s.to_string()
                }
                _ => continue,
            };
            let unique_name = match item.get("uniqueName").and_then(|v| v.as_str()) {
                Some(u) => u.trim().to_string(),
                None => continue,
            };

            let item_type = item
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let product_category = item
                .get("productCategory")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let image_name = item
                .get("imageName")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let vaulted = item.get("vaulted").and_then(|v| v.as_bool());
            let ducats = item
                .get("ducats")
                .and_then(|v| v.as_u64())
                .map(|n| n as u32);
            let mastery_req = item
                .get("masteryReq")
                .and_then(|v| v.as_u64())
                .map(|n| n as u32);
            let omega_attenuation = item
                .get("omegaAttenuation")
                .and_then(|v| v.as_f64())
                .map(|n| n as f32);
            let fusion_limit = item
                .get("fusionLimit")
                .and_then(|v| v.as_u64())
                .map(|n| n as u32);
            let max_level_cap = item
                .get("maxLevelCap")
                .and_then(|v| v.as_u64())
                .map(|n| n as u32)
                .or_else(|| {
                    if unique_name.contains("/EntratiMech/") {
                        Some(40)
                    } else {
                        None
                    }
                });
            let tradable = item.get("tradable").and_then(|v| v.as_bool());
            let masterable = item.get("masterable").and_then(|v| v.as_bool());

            // `category` (display category from wfcd_category_to_display) groups similar WFCD
            // categories together (e.g. "Sentinels"+"SentinelWeapons"+"Pets" → "Companions").
            // `wfcd_item_cat` is the raw WFCD category on the item itself; used to preserve
            // fine-grained categories that would otherwise fall into "Misc".
            let wfcd_item_cat = item.get("category").and_then(|v| v.as_str()).unwrap_or("");

            // Correct category before inserting:
            // • Blueprint items always go to "Blueprints"
            // • Fine-grained categories (Sigils, Skins) → keep as-is
            // • Non-relic items that WFCD groups under Relics (segments, etc.) → "Misc"
            let corrected_cat = if name.contains("Blueprint") {
                "Blueprints".to_string()
            } else if matches!(wfcd_item_cat, "Sigils" | "Skins") {
                wfcd_item_cat.to_string()
            } else if category == "Relics" {
                let n = name.to_lowercase();
                if n.ends_with("intact")
                    || n.ends_with("exceptional")
                    || n.ends_with("flawless")
                    || n.ends_with("radiant")
                {
                    "Relics".to_string()
                } else {
                    "Misc".to_string() // segments/blueprints that WFCD mis-groups under Relics
                }
            } else {
                category.clone()
            };

            if seen.insert(unique_name.clone()) {
                items.push(WfcdItem {
                    name: name.clone(),
                    unique_name: unique_name.clone(),
                    category: corrected_cat.clone(),
                    item_type: item_type.clone(),
                    product_category: product_category.clone(),
                    image_name: image_name.clone(),
                    vaulted,
                    ducats,
                    mastery_req,
                    omega_attenuation,
                    fusion_limit,
                    max_level_cap,
                    tradable,
                    masterable,
                });
            }

            if let Some(comps) = item.get("components").and_then(|v| v.as_array()) {
                if !comps.is_empty() {
                    raw_craftable.push((unique_name.clone(), *item));
                }
            }

            // Invert each item's drops[] to build relic_path → reward_items.
            // The category files store drops on the item side (item → relics).
            // WFCD uses the Bronze path as the canonical key for all refinements.
            if let Some(drops_arr) = item.get("drops").and_then(|v| v.as_array()) {
                for drop in drops_arr {
                    let relic_path = match drop.get("uniqueName").and_then(|v| v.as_str()) {
                        Some(p) if p.contains("/Game/Projections/") => p.to_string(),
                        _ => continue,
                    };
                    let rarity_raw = drop
                        .get("rarity")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Common");
                    let rarity = match rarity_raw.to_lowercase().as_str() {
                        "uncommon" => "Silver",
                        "rare" => "Gold",
                        _ => "Bronze",
                    }
                    .to_string();
                    // Stored as-is: raw_drop_entries only builds relic_drops
                    // (component → relics). relic_rewards comes from Relics.json,
                    // which lists every refinement explicitly.
                    raw_drop_entries.entry(relic_path).or_default().push((
                        unique_name.clone(),
                        name.clone(),
                        rarity,
                    ));
                }
            }

            // Add component parts to catalog
            if let Some(comps) = item.get("components").and_then(|v| v.as_array()) {
                for comp in comps {
                    let cunique = match comp.get("uniqueName").and_then(|v| v.as_str()) {
                        Some(u) => u.trim().to_string(),
                        None => continue,
                    };
                    // WFCD's components[] do not carry a `name`. Look the
                    // component's uniqueName up in DE's name tables; the result is
                    // the full display name ("Ash Prime Chassis"), parent included.
                    let resolved = resolver.resolve(&cunique);
                    let cname = resolved.as_deref().unwrap_or("");
                    let is_part = cunique.starts_with("/Lotus/Types/Recipes/")
                        || cunique.starts_with("/Lotus/Powersuits/")
                        || cunique.starts_with("/Lotus/Weapons/")
                        || cunique.starts_with("/Lotus/Companions/")
                        || cunique.starts_with("/Lotus/Sentinels/")
                        || cunique.starts_with("/Lotus/Types/Sentinels/") // SentinelParts crafted components
                        || cunique.starts_with("/Lotus/Archwing/")
                        || cunique.starts_with("/Lotus/Types/Game/") // Kubrow/Kavat pet parts
                        || cname.contains("Blueprint");
                    if !is_part {
                        continue;
                    }
                    if resolved.is_none() {
                        unresolved_components.push(cunique.clone());
                        continue;
                    }

                    // KEY: if this component is a TOP-LEVEL item in any WFCD file,
                    // skip it here — it will be added with its correct standalone category.
                    // This prevents "Bronco" (Secondary) from being labelled "Parts"
                    // when it appears as a component of "Akbolto" (Primary).
                    if top_level_uniques.contains(&cunique) {
                        continue;
                    }

                    let comp_cat = if cunique.starts_with("/Lotus/Types/Recipes/") {
                        "Blueprints"
                    } else {
                        category // keep parent's category (Warframes, Primary, etc.)
                    };
                    let comp_image = comp
                        .get("imageName")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| image_name.clone());

                    if seen.insert(cunique.clone()) {
                        let raw_comp_name = if cunique.starts_with("/Lotus/Powersuits/")
                            || cunique.starts_with("/Lotus/Companions/")
                            || cunique.starts_with("/Lotus/Sentinels/")
                            || cunique.starts_with("/Lotus/Types/Sentinels/")
                            || cunique.starts_with("/Lotus/Types/Game/")
                            || cunique.starts_with("/Lotus/Archwing/")
                        {
                            // These paths are BUILT parts (not blueprints).
                            // WFCD sometimes names them "Chassis Blueprint" already —
                            // strip the " Blueprint" suffix so the built part gets the
                            // correct name and ExportRecipes can provide a distinct blueprint entry.
                            // Also guard against WFCD including the parent name in the component name.
                            cname
                                .strip_suffix(" Blueprint")
                                .unwrap_or(cname)
                                .to_string()
                        } else {
                            cname.to_string()
                        };
                        if raw_comp_name.trim() == "Blueprint" || raw_comp_name.trim().is_empty() {
                            seen.remove(&cunique);
                            continue;
                        }
                        // Warframe/Archwing component blueprints drop from relics and are
                        // displayed in-game with "Blueprint" in the name (e.g. "Lavos Prime
                        // Neuroptics Blueprint"). WFCD stores them as just "Neuroptics".
                        // Sentinel/MOA companion parts under /Weapons/WeaponParts/ are physical
                        // items (like weapon parts), NOT blueprints — Relics.json confirms this
                        // by omitting "Blueprint" from names like "Nautilus Prime Carapace".
                        // Only append "Blueprint" for /WarframeRecipes/ paths.
                        let comp_name = if comp_cat == "Blueprints"
                            && (category == "Warframes"
                                || category == "Archwing"
                                || (category == "Companions"
                                    && cunique.contains("/WarframeRecipes/")))
                            && !raw_comp_name.ends_with("Blueprint")
                        {
                            format!("{} Blueprint", raw_comp_name)
                        } else {
                            raw_comp_name
                        };
                        let comp_ducats = comp
                            .get("ducats")
                            .and_then(|v| v.as_u64())
                            .map(|n| n as u32);
                        items.push(WfcdItem {
                            name: comp_name.clone(),
                            unique_name: cunique.clone(),
                            category: comp_cat.to_string(),
                            item_type: String::new(),
                            product_category: String::new(),
                            image_name: comp_image.clone(),
                            vaulted: None,
                            ducats: comp_ducats,
                            mastery_req: None,
                            omega_attenuation: None,
                            fusion_limit: None,
                            max_level_cap: None,
                            tradable: None,
                            masterable: None,
                        });

                        // Blueprints for these components come from ExportRecipes,
                        // DE's authoritative source. Deriving them from WFCD
                        // sub-components would invent "X Blueprint" entries for
                        // weapon parts that drop directly and have no blueprint.
                    }
                }
            }
        }
    }

    if !unresolved_components.is_empty() {
        // Left out rather than guessed at: no name table knows these paths yet.
        warn!(
            count = unresolved_components.len(),
            sample = ?unresolved_components.iter().take(10).collect::<Vec<_>>(),
            "components with no name in ExportResources, ExportRecipes or Relics.json were not catalogued"
        );
    }

    if items.is_empty() {
        return Err("upstream categories held no usable items".to_string());
    }

    let display_names: HashMap<String, String> = items
        .iter()
        .map(|i| (i.unique_name.clone(), i.name.clone()))
        .collect();

    // Use DE's authoritative recipe data (best-effort; fall back to WFCD-only if absent)
    let export_recipes = parse_export_recipes(recipes_json);

    // Reverse map: blueprint unique_name → result item unique_name
    let bp_to_result: HashMap<String, String> = export_recipes
        .iter()
        .map(|(result, recipe)| (recipe.blueprint_unique.clone(), result.clone()))
        .collect();

    // Build syndicate store catalog from pre-fetched JSON
    let mut syndicate_catalog = parse_syndicate_store_catalog(syndicates_json, &items);

    // Fill result_unique on blueprint offers so the frontend can show crafted-item status
    for offers in syndicate_catalog.values_mut() {
        for offer in offers.iter_mut() {
            if offer.category == "Blueprints" {
                offer.result_unique = bp_to_result.get(&offer.unique_name).cloned();
            }
        }
    }

    // ── Second pass: add Warframe component blueprints ────────────────────────
    // In Warframe, relics drop Chassis/Neuroptics/Systems BLUEPRINTs — separate items
    // from the built components.
    //
    // Strategy A: use ExportRecipes (resultType → blueprintUnique) if available.
    // Strategy B (fallback): generate synthetic entries for every Powersuits component
    //   already in the catalog whose name doesn't end with "Blueprint".
    //   The synthetic unique_name follows DE's pattern (<component_path>Blueprint).
    {
        let image_by_unique: HashMap<String, Option<String>> = items
            .iter()
            .map(|i| (i.unique_name.clone(), i.image_name.clone()))
            .collect();

        let mut bp_items: Vec<WfcdItem> = Vec::new();
        // Tracks result_types (built-part paths) that Strategy A already handled,
        // so Strategy B doesn't create a duplicate synthetic blueprint for the same item.
        let mut handled_by_a: HashSet<String> = HashSet::new();

        // Strategy A: ExportRecipes — covers warframe components, sentinel parts, archwing
        // components, and any other intermediate craftable items.
        for (result_type, recipe) in &export_recipes {
            // Only process result paths that are tracked owned-item prefixes.
            let is_tracked = result_type.starts_with("/Lotus/Powersuits/")
                || result_type.starts_with("/Lotus/Types/Sentinels/SentinelParts/")
                || result_type.starts_with("/Lotus/Archwing/");
            if !is_tracked {
                continue;
            }
            let bp_unique = &recipe.blueprint_unique;

            // Always mark the result_type as handled so Strategy B never creates a
            // synthetic "X Blueprint" when the real blueprint already exists.
            handled_by_a.insert(result_type.clone());

            // Add the blueprint entry if it isn't in the catalog yet.
            if !seen.contains(bp_unique) {
                // Get the built-item name from display_names (older warframes that have the
                // Powersuits path item already), or derive it from the recipe path item name.
                let result_name = display_names.get(result_type).cloned();
                if let Some(rname) = result_name {
                    if seen.insert(bp_unique.clone()) {
                        bp_items.push(WfcdItem {
                            name: format!("{} Blueprint", rname),
                            unique_name: bp_unique.clone(),
                            category: "Blueprints".to_string(),
                            item_type: String::new(),
                            product_category: String::new(),
                            image_name: image_by_unique.get(result_type).and_then(|i| i.clone()),
                            vaulted: None,
                            ducats: None,
                            mastery_req: None,
                            omega_attenuation: None,
                            fusion_limit: None,
                            max_level_cap: None,
                            tradable: None,
                            masterable: None,
                        });
                    }
                }
            }

            // Add the built result item (e.g. "Xaku Prime Chassis") if missing.
            // WFCD stores newer warframe components only at their Recipe path, leaving
            // the Powersuits result path absent from the catalog — so built parts that
            // the memory scanner finds would never get a display name.
            if !seen.contains(result_type) {
                // Derive the built-item name from the blueprint catalog entry: strip " Blueprint".
                let built_name = display_names
                    .get(bp_unique.as_str())
                    .and_then(|n| n.strip_suffix(" Blueprint"))
                    .map(|s| s.to_string())
                    .or_else(|| display_names.get(result_type).cloned());
                if let Some(bname) = built_name {
                    if seen.insert(result_type.clone()) {
                        bp_items.push(WfcdItem {
                            name: bname,
                            unique_name: result_type.clone(),
                            category: "Parts".to_string(),
                            item_type: String::new(),
                            product_category: String::new(),
                            image_name: image_by_unique.get(result_type).and_then(|i| i.clone()),
                            vaulted: None,
                            ducats: None,
                            mastery_req: None,
                            omega_attenuation: None,
                            fusion_limit: None,
                            max_level_cap: None,
                            tradable: None,
                            masterable: None,
                        });
                    }
                }
            }
        }

        // Strategy B: synthetic fallback for every warframe component not covered above.
        // Covers the case where export_recipes fetch failed or is incomplete.
        for item in items.iter() {
            if !item.unique_name.starts_with("/Lotus/Powersuits/") {
                continue;
            }
            if item.name.ends_with("Blueprint") {
                continue;
            }
            if item.category == "Blueprints" {
                continue;
            }
            // Skip if Strategy A already created a blueprint for this built-part path
            if handled_by_a.contains(&item.unique_name) {
                continue;
            }
            // Derive a synthetic blueprint unique_name by appending "Blueprint"
            let bp_unique = format!("{}Blueprint", item.unique_name);
            if seen.contains(&bp_unique) {
                continue;
            }
            if seen.insert(bp_unique.clone()) {
                bp_items.push(WfcdItem {
                    name: format!("{} Blueprint", item.name),
                    unique_name: bp_unique,
                    category: "Blueprints".to_string(),
                    item_type: String::new(),
                    product_category: String::new(),
                    image_name: item.image_name.clone(),
                    vaulted: None,
                    ducats: None,
                    mastery_req: None,
                    omega_attenuation: None,
                    fusion_limit: None,
                    max_level_cap: None,
                    tradable: None,
                    masterable: None,
                });
            }
        }

        items.extend(bp_items);
    }

    // ── Pass 3: Fix warframe component naming ─────────────────────────────────
    // ExportRecipes stores: blueprint_path → { resultType: component_path }.
    // Example: XakuPrimeChassisBlueprint → { resultType: XakuPrimeChassisComponent }
    // WFCD lists XakuPrimeChassisComponent as a warframe component, so our code
    // (correctly) classifies it as "Blueprints" — but it is actually the BUILT PART.
    // The actual relic-drop blueprint (XakuPrimeChassisBlueprint) is absent.
    // Fix: rename component-path items to strip " Blueprint", add the real blueprint.
    {
        // result_type → blueprint_unique, restricted to WarframeRecipes components
        let warframe_component_map: HashMap<String, String> = export_recipes
            .iter()
            .filter(|(result_type, recipe)| {
                result_type.starts_with("/Lotus/Types/Recipes/WarframeRecipes/")
                    && !result_type.ends_with("Blueprint")
                    && recipe
                        .blueprint_unique
                        .starts_with("/Lotus/Types/Recipes/WarframeRecipes/")
            })
            .map(|(rt, recipe)| (rt.clone(), recipe.blueprint_unique.clone()))
            .collect();

        let mut bp_additions: Vec<WfcdItem> = Vec::new();

        for item in items.iter_mut() {
            if let Some(bp_unique) = warframe_component_map.get(&item.unique_name) {
                if item.category == "Blueprints" && item.name.ends_with(" Blueprint") {
                    let built_name = item.name[..item.name.len() - " Blueprint".len()].to_string();

                    // Add the actual blueprint if it isn't already in the catalog
                    if !seen.contains(bp_unique) {
                        seen.insert(bp_unique.clone());
                        bp_additions.push(WfcdItem {
                            name: item.name.clone(),
                            unique_name: bp_unique.clone(),
                            category: "Blueprints".to_string(),
                            item_type: String::new(),
                            product_category: String::new(),
                            image_name: item.image_name.clone(),
                            vaulted: item.vaulted,
                            ducats: item.ducats,
                            mastery_req: item.mastery_req,
                            omega_attenuation: None,
                            fusion_limit: None,
                            max_level_cap: None,
                            tradable: None,
                            masterable: None,
                        });
                    }

                    // Rename to reflect this is the built component, not the blueprint
                    item.name = built_name;
                    item.category = "Parts".to_string();
                }
            }
        }

        items.extend(bp_additions);
    }

    // Safety net: remove any remaining "Foo Blueprint Blueprint" names.
    for item in items.iter_mut() {
        if item.name.contains(" Blueprint Blueprint") {
            item.name = item.name.replace(" Blueprint Blueprint", " Blueprint");
        }
    }

    // Recipe trees name their nodes after the items as they are now: Pass 3
    // renamed warframe components ("Ash Prime Chassis Blueprint" became the
    // part "Ash Prime Chassis") and added their blueprints.
    let display_names = recipe_tree_names(display_names, &items);

    // Build recipe trees
    let mut recipes: HashMap<String, Vec<RecipeComponent>> = HashMap::new();
    for (parent_unique, item_json) in &raw_craftable {
        if let Some(comps) = item_json.get("components").and_then(|v| v.as_array()) {
            let tree: Vec<RecipeComponent> = comps
                .iter()
                .filter_map(|c| {
                    let cu = c["uniqueName"].as_str()?.trim().to_string();
                    // Resolve by uniqueName (see build_recipe_node).
                    let cn = tree_node_name(&cu, &display_names, &resolver);
                    let cc = c["itemCount"].as_u64().unwrap_or(1) as u32;
                    Some(build_recipe_node(
                        cu,
                        cn,
                        cc,
                        Some(c),
                        RecipeCtx {
                            display_names: &display_names,
                            resolver: &resolver,
                            export_recipes: &export_recipes,
                        },
                        0,
                    ))
                })
                .collect();
            if !tree.is_empty() {
                recipes.insert(parent_unique.clone(), tree);
            }
        }
    }

    // WFCD's components[] do not carry an `imageName`, so every part and blueprint
    // above inherited its parent's image (all of Yareli Prime's parts wore
    // Yareli Prime's portrait). Give each the icon DE's data lists for its own
    // uniqueName; entries DE has no icon for keep what they have. This runs before
    // the name-based lookup below so relic rewards pick the right icons up too.
    for item in items.iter_mut() {
        if item.category == "Parts" || item.category == "Blueprints" {
            if let Some(icon) = resolver.icon(&item.unique_name) {
                item.image_name = Some(icon.to_string());
            }
        }
    }

    // Name-based image lookup that gives relic rewards their icons.
    let image_by_name: HashMap<String, String> = items
        .iter()
        .filter_map(|i| {
            i.image_name
                .as_ref()
                .map(|img| (i.name.to_lowercase(), img.clone()))
        })
        .collect();

    // Build relic_drops (item → relics) from raw_drop_entries.
    let mut relic_drops: HashMap<String, Vec<String>> = HashMap::new();
    for (relic_path, entries) in &raw_drop_entries {
        let mut seen: HashSet<String> = HashSet::new();
        for (item_unique, _, _) in entries {
            if seen.insert(item_unique.clone()) {
                relic_drops
                    .entry(item_unique.clone())
                    .or_default()
                    .push(relic_path.clone());
            }
        }
    }
    // WFCD's item components carry no drops[], so raw_drop_entries can be empty;
    // Relics.json lists every relic's rewards and fills the map.
    merge_relic_drops(&mut relic_drops, parse_relic_drops(relics_json));

    // Build relic_rewards from pre-fetched Relics.json.
    let relic_rewards = parse_relics_rewards(relics_json, &image_by_name);

    // A new prime's parts can be in Relics.json before the public export names
    // them; catalogue them so the set lists every part. The ducat backfill below
    // gives them their ducats from the relic rarities.
    let catalogued = add_missing_relic_rewards(&mut items, &relic_rewards);
    if catalogued > 0 {
        info!(
            catalogued,
            "relic rewards the name tables did not know were catalogued from Relics.json"
        );
    }

    // Backfill ducat values that WFCD's components[] do not carry (the same
    // upstream schema change that dropped `name`/`imageName` from every component
    // sub-object also dropped `ducats`, but with no parent-item fallback available —
    // see `ducat_value_from_rarities`). This must run before blueprint_names below,
    // which reads item.ducats.
    {
        let ducat_exceptions = load_ducat_exceptions(ducat_exceptions_json);
        let mut rarities_by_unique: HashMap<String, HashSet<String>> = HashMap::new();
        let mut rarities_by_name: HashMap<String, HashSet<String>> = HashMap::new();
        for rewards in relic_rewards.values() {
            for r in rewards {
                if !r.unique_name.is_empty() {
                    rarities_by_unique
                        .entry(r.unique_name.clone())
                        .or_default()
                        .insert(r.rarity.clone());
                }
                rarities_by_name
                    .entry(r.name.to_lowercase())
                    .or_default()
                    .insert(r.rarity.clone());
            }
        }
        let mut backfilled = 0u32;
        for item in items.iter_mut() {
            if item.ducats.is_some() {
                continue;
            }
            if let Some(&v) = ducat_exceptions.get(&item.name.to_lowercase()) {
                item.ducats = Some(v);
                backfilled += 1;
                continue;
            }
            let rarities = rarities_by_unique
                .get(&item.unique_name)
                .or_else(|| rarities_by_name.get(&item.name.to_lowercase()));
            if let Some(rarities) = rarities {
                let set: HashSet<&str> = rarities.iter().map(|s| s.as_str()).collect();
                if let Some(v) = ducat_value_from_rarities(&set) {
                    item.ducats = Some(v);
                    backfilled += 1;
                }
            }
        }
        info!(
            backfilled,
            "backfilled ducat values from relic drop rarity (WFCD components[] do not carry them)"
        );
    }

    // Build blueprint_names: blueprint_path → (display_name, ducats)
    // Lets the frontend create virtual catalog entries for component blueprints that
    // are tracked by the API but may be absent from the WFCD catalog.
    // IMPORTANT: use the post-Pass3 items list — display_names was built before Pass 3
    // renamed warframe components, so deriving names from it would produce
    // "Xaku Prime Chassis Blueprint Blueprint" style duplicates.
    let items_by_unique: HashMap<&str, &WfcdItem> =
        items.iter().map(|i| (i.unique_name.as_str(), i)).collect();

    let blueprint_names: HashMap<String, (String, Option<u32>)> = export_recipes
        .iter()
        .filter_map(|(result_type, recipe)| {
            let bp_unique = &recipe.blueprint_unique;
            // Primary: the blueprint item itself is in the post-Pass3 catalog
            if let Some(item) = items_by_unique.get(bp_unique.as_str()) {
                return Some((bp_unique.clone(), (item.name.clone(), item.ducats)));
            }
            // Fallback: derive name from result item, guarding against double "Blueprint"
            if let Some(result_item) = items_by_unique.get(result_type.as_str()) {
                let name = if result_item.name.ends_with(" Blueprint") {
                    result_item.name.clone()
                } else {
                    format!("{} Blueprint", result_item.name)
                };
                return Some((bp_unique.clone(), (name, result_item.ducats)));
            }
            // Last resort: display_names (older content not in items), guard "Blueprint Blueprint"
            let display = display_names.get(result_type)?;
            let name = if display.ends_with(" Blueprint") {
                display.clone()
            } else {
                format!("{} Blueprint", display)
            };
            Some((bp_unique.clone(), (name, None)))
        })
        .collect();

    // Propagate imageName from items that have one to same-named items that don't.
    // StoreItems proxy entries (e.g. /Lotus/StoreItems/.../Kuva) often lack imageName while
    // the canonical inventory path (/Lotus/Types/.../Kuva) has it. If the scanner ever
    // returns the StoreItems path, the lookup would find no image without this fix.
    //
    // A blueprint is named "<crafted item> Blueprint" but is never *named* the same as
    // what it crafts, so the exact-name match above never fires for it — even when the
    // crafted item sits right there in the same catalog with a real WFCD imageName
    // (e.g. "Gorgon" the weapon vs. "Gorgon Blueprint" the separate catalog entry).
    // DE gives blueprints no icon of their own; they wear the icon of what they craft,
    // same as in-game, so strip the suffix and match again before giving up.
    {
        let name_to_image: HashMap<String, String> = items
            .iter()
            .filter_map(|i| {
                i.image_name
                    .as_ref()
                    .map(|img| (i.name.clone(), img.clone()))
            })
            .collect();
        for item in items.iter_mut() {
            if item.image_name.is_none() {
                if let Some(img) = name_to_image.get(&item.name) {
                    item.image_name = Some(img.clone());
                } else if let Some(base) = item.name.strip_suffix(" Blueprint") {
                    if let Some(img) = name_to_image.get(base) {
                        item.image_name = Some(img.clone());
                    }
                }
            }
        }
    }

    // Honoria are no WFCD item; the export's flavour table lists them all.
    let known: HashSet<String> = items.iter().map(|i| i.unique_name.clone()).collect();
    for &table in vendor_name_tables {
        for (path, name) in parse_honoria(Some(table), dict_json) {
            if known.contains(&path) {
                continue;
            }
            items.push(WfcdItem {
                name,
                unique_name: path,
                category: "Honoria".to_string(),
                item_type: "Honoria".to_string(),
                product_category: String::new(),
                image_name: None,
                vaulted: None,
                ducats: None,
                mastery_req: None,
                omega_attenuation: None,
                fusion_limit: None,
                max_level_cap: None,
                tradable: Some(false),
                masterable: Some(false),
            });
        }
    }

    // Vendors need names for cosmetics and packs that the ownership list does not use.
    for &table in vendor_name_tables {
        for (path, name) in parse_name_db(Some(table), dict_json) {
            resolver.by_unique.entry(path).or_insert(name);
        }
        for (path, icon) in parse_icon_db(Some(table)) {
            resolver.icons.entry(path).or_insert(icon);
        }
    }
    let vendor_names = VendorNames {
        items: items.iter().map(|i| (i.unique_name.as_str(), i)).collect(),
        resolver: &resolver,
        blueprint_results: &bp_to_result,
        bundles,
        dictionary: dict_json,
    };
    apply_syndicate_export(
        &mut syndicate_catalog,
        export_syndicates,
        dict_json,
        &vendor_names,
    );
    let vendors = parse_vendor_catalog(vendors_json, &vendor_names);
    let currency_bundles = currency_bundles(&all_items_raw, credit_bundles);
    let mut reward_tables = parse_reward_tables(rewards, &vendor_names, &currency_bundles);
    let drop_tables = parse_drop_tables(drop_tables, &items, &blueprint_names);
    reward_tables.extend(drop_tables);

    // Riven dispositions are the omegaAttenuation values already in the item list.
    let weapon_dispositions: HashMap<String, f32> = items
        .iter()
        .filter_map(|i| i.omega_attenuation.map(|d| (i.unique_name.clone(), d)))
        .collect();

    Ok(FetchResult {
        items,
        recipes,
        relic_drops,
        relic_rewards,
        blueprint_names,
        blueprint_results: bp_to_result,
        // Filled in by the caller, which fetches them separately.
        wiki_reward_names: HashSet::new(),
        syndicate_catalog,
        vendors,
        weapon_dispositions,
        nightwave_challenges: parse_challenges(nightwave, dict_json),
        reward_tables,
        currency_bundles,
        bounty_challenges: parse_bounty_challenges(challenges, dict_json),
    })
}
