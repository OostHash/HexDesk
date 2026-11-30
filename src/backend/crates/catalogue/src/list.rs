//! The item lists the screens show, built from the catalogue items, the
//! blueprint names and the corrections.

use std::collections::{HashMap, HashSet};

use crate::corrections::CorrectionEntry;
use crate::rules::{acquired_source_label, camel_to_words, fix_category, resolve_masterable};
use crate::types::WfcdItem;

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct CatalogItem {
    pub unique_name: String,
    pub name: String,
    pub category: String,
    pub image_name: Option<String>,
    pub vaulted: Option<bool>,
    pub ducats: Option<u32>,
    pub mastery_req: Option<u32>,
    pub max_level_cap: Option<u32>,
    /// Whether levelling this item grants mastery XP (from WFCD).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub masterable: Option<bool>,
    /// Explicit tradeability flag from corrections.json. `Some(false)` = not on WFM.
    /// `None` = auto-detected from ducat_price / category (the normal case for WFCD items).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tradeable_wfm: Option<bool>,
    /// Set on non-craftable weapon items returned by get_craftable_items.
    /// Values: "kuva_lich", "sister", "baro", "duviri", "event", "amp", "zaw", "acquired".
    /// None = craftable (has a recipe in ExportRecipes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_type: Option<String>,
}

/// The catalogue list the frontend shows, built from the WFCD items, the
/// blueprint names and the corrections. Each unique name is listed once.
pub fn build_list(
    items: &[WfcdItem],
    bp_names: &HashMap<String, (String, Option<u32>)>,
    corrections: &HashMap<String, CorrectionEntry>,
) -> Vec<CatalogItem> {
    // ExportRecipes is the authoritative source for blueprint items — their paths
    // match what the Warframe API returns in data.Recipes.
    // WFCD is authoritative for everything else (main warframes, weapons, parts).
    //
    // Strategy:
    //  1. Add all non-blueprint WFCD items (category ≠ "Blueprints" and
    //     unique_name doesn't start with /Lotus/Types/Recipes/)
    //  2. Add ALL ExportRecipes blueprint entries (no dedup needed — the map
    //     is keyed by unique_name so each entry appears only once)
    //  3. Add WFCD-only blueprints not covered by ExportRecipes (older content)
    //
    // This eliminates the "Dante Blueprint" duplicate: WFCD's recipe-path entry
    // is replaced by ExportRecipes' entry which matches the API path exactly.

    // ── Rebuild to eliminate cross-source blueprint duplicates ───────────────
    //
    // Root cause: WFCD stores the same blueprint at MULTIPLE paths (recipe path
    // + non-recipe path), causing it to appear in every category.
    //
    // Fix: ExportRecipes blueprints go in FIRST (authoritative API-matching
    // paths). WFCD blueprint items are then skipped if ExportRecipes already
    // has them by display name. WFCD non-blueprint items always go in.
    // ─────────────────────────────────────────────────────────────────────────

    let mut result: Vec<CatalogItem> = Vec::new();

    // Items whose base names can never have a real blueprint (Mods, Arcanes).
    // ExportRecipes sometimes contains phantom entries like "Ballistic Bullseye
    // Blueprint" even though mods cannot be crafted — we skip those here so
    // the inventory never shows a mod under the wrong name or category.
    let non_craftable_names: HashSet<String> = items
        .iter()
        .filter(|i| i.category == "Mods" || i.category == "Arcanes")
        .map(|i| i.name.to_lowercase())
        .collect();

    // Phase 1: ExportRecipes blueprints (correct API paths, 1 per name)
    // Build a name→vaulted map from WFCD so blueprints inherit the correct vaulted status.
    // ExportRecipes has no vaulted field; WFCD does.  We look up by bp_name first, then
    // fall back to the base name without " Blueprint" (covers weapon/warframe entries).
    let wfcd_vaulted: HashMap<String, Option<bool>> = items
        .iter()
        .map(|i| (i.name.to_lowercase(), i.vaulted))
        .collect();

    // Vaulted lookup helper: exact name → base without " Blueprint" → "X Prime" set entry.
    // WFCD's vaulted flag is most reliably set on the assembled warframe/weapon ("Mag Prime",
    // "Venato Prime") rather than on every individual component.  Falling back to the set entry
    // means components never lose the lock icon just because WFCD left their own field null.
    let prime_vaulted = |name: &str| -> Option<bool> {
        let n = name.to_lowercase();
        let base = n.strip_suffix(" blueprint").unwrap_or(&n).to_string();
        let prime_key = n.find("prime").map(|pos| n[..pos + 5].to_string());
        wfcd_vaulted
            .get(&n)
            .and_then(|v| *v)
            .or_else(|| wfcd_vaulted.get(&base).and_then(|v| *v))
            .or_else(|| {
                prime_key
                    .as_deref()
                    .and_then(|pk| wfcd_vaulted.get(pk).and_then(|v| *v))
            })
    };

    let mut bp_names_added: HashSet<String> = HashSet::new();
    for (bp_unique, (bp_name, bp_ducats)) in bp_names.iter() {
        // Skip phantom blueprint entries for mods/arcanes.
        // Strip the " Blueprint" suffix and check against the known mod names.
        let base = bp_name
            .strip_suffix(" Blueprint")
            .unwrap_or(bp_name)
            .to_lowercase();
        if non_craftable_names.contains(&base) {
            continue;
        }

        let n = bp_name.to_lowercase();
        if bp_names_added.insert(n.clone()) {
            let vaulted = prime_vaulted(bp_name);
            result.push(CatalogItem {
                unique_name: bp_unique.clone(),
                name: bp_name.clone(),
                category: "Blueprints".to_string(),
                image_name: None,
                vaulted,
                ducats: *bp_ducats,
                mastery_req: None,
                max_level_cap: None,
                masterable: None,
                tradeable_wfm: None,
                source_type: None,
            });
        }
    }

    // Phase 2: WFCD items — keep WFCD categories, only fix blueprint names.
    // Skip blueprints already covered by ExportRecipes or already added
    // (WFCD may store the same blueprint at multiple paths).
    for i in items
        .iter()
        .filter(|i| !i.unique_name.contains("PvPVariant"))
    {
        let cat = fix_category(
            &i.name,
            &i.item_type,
            &i.product_category,
            &i.category,
            &i.unique_name,
        );
        if cat == "Excluded" {
            continue;
        }
        let n = i.name.to_lowercase();
        if cat == "Blueprints" && !bp_names_added.insert(n) {
            continue;
        } // skip if already seen
          // Inherit vaulted from the prime set entry when WFCD left the component field null.
        let vaulted = i.vaulted.or_else(|| {
            if i.name.to_lowercase().contains("prime") {
                prime_vaulted(&i.name)
            } else {
                None
            }
        });
        result.push(CatalogItem {
            unique_name: i.unique_name.clone(),
            name: i.name.clone(),
            category: cat,
            image_name: i.image_name.clone(),
            vaulted,
            ducats: i.ducats,
            mastery_req: i.mastery_req,
            max_level_cap: i.max_level_cap,
            masterable: i.masterable,
            tradeable_wfm: None,
            source_type: None,
        });
    }

    // Phase 3: WFCD-only blueprints NOT covered by ExportRecipes.
    for item in items.iter() {
        if !item.unique_name.starts_with("/Lotus/Types/Recipes/") {
            continue;
        }
        let n = item.name.to_lowercase();
        if !bp_names_added.insert(n) {
            continue;
        }
        let vaulted = item.vaulted.or_else(|| {
            if item.name.to_lowercase().contains("prime") {
                prime_vaulted(&item.name)
            } else {
                None
            }
        });
        result.push(CatalogItem {
            unique_name: item.unique_name.clone(),
            name: item.name.clone(),
            category: "Blueprints".to_string(),
            image_name: item.image_name.clone(),
            vaulted,
            ducats: item.ducats,
            mastery_req: item.mastery_req,
            max_level_cap: None,
            masterable: None,
            tradeable_wfm: None,
            source_type: None,
        });
    }

    // ── Corrections: remove Ignored items ────────────────────────────────────
    result.retain(|i| {
        corrections
            .get(&i.unique_name)
            .map(|c| c.category.as_deref() != Some("Ignored"))
            .unwrap_or(true)
    });

    // ── Corrections: override name/category/tradeable_wfm ─────────────────────
    for item in result.iter_mut() {
        if let Some(c) = corrections.get(&item.unique_name) {
            if let Some(ref name) = c.name {
                item.name = name.clone();
            }
            if let Some(ref cat) = c.category {
                if cat != "Ignored" {
                    item.category = cat.clone();
                }
            }
            if c.tradeable_wfm.is_some() {
                item.tradeable_wfm = c.tradeable_wfm;
            }
        }
    }

    // ── Phase 2.5: correction-only items (not in WFCD, have a name) ───────────
    {
        let covered: HashSet<String> = result.iter().map(|i| i.unique_name.clone()).collect();
        for (path, c) in corrections.iter() {
            if covered.contains(path) {
                continue;
            }
            if c.category.as_deref() == Some("Ignored") {
                continue;
            }
            let name = match c.name.as_deref() {
                Some(n) if !n.is_empty() => n.to_string(),
                _ => continue,
            };
            let category = c
                .category
                .clone()
                .unwrap_or_else(|| "Miscellaneous".to_string());
            result.push(CatalogItem {
                unique_name: path.clone(),
                name,
                category,
                image_name: None,
                vaulted: None,
                ducats: None,
                mastery_req: None,
                max_level_cap: None,
                masterable: None,
                tradeable_wfm: c.tradeable_wfm,
                source_type: None,
            });
        }
    }

    // Virtual currency entries (tracked via memory scan, not in WFCD).
    for (path, name, img) in [
        ("/_currency/Endo", "Endo", "/endo.webp"),
        ("/_currency/Credits", "Credits", "/credits.webp"),
        ("/_currency/Platinum", "Platinum", "/platinum.webp"),
        (
            "/_currency/PlatinumGift",
            "Platinum (Gift)",
            "/platinum-gift.webp",
        ),
    ] {
        result.push(CatalogItem {
            unique_name: path.to_string(),
            name: name.to_string(),
            category: "Miscellaneous".to_string(),
            image_name: Some(img.to_string()),
            vaulted: None,
            ducats: None,
            mastery_req: None,
            max_level_cap: None,
            masterable: None,
            tradeable_wfm: None,
            source_type: None,
        });
    }

    // Final safety dedup by unique_name
    let mut seen_unique: HashSet<String> = HashSet::new();
    result.retain(|i| seen_unique.insert(i.unique_name.clone()));

    result
}

/// Blueprints the player owns that `list` does not know, named from their
/// path. They also appear in the Unmatched Paths debug file (reason:
/// "path_inferred").
pub fn owned_blueprints(list: &[CatalogItem], owned_paths: &[String]) -> Vec<CatalogItem> {
    let covered: HashSet<&str> = list.iter().map(|i| i.unique_name.as_str()).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    owned_paths
        .iter()
        .filter(|path| !covered.contains(path.as_str()) && seen.insert(path.as_str()))
        .filter_map(|path| {
            let last = path.rsplit('/').next().unwrap_or(path.as_str());
            (last.ends_with("Blueprint") && path.contains("/Recipes/")).then(|| CatalogItem {
                unique_name: path.clone(),
                name: camel_to_words(last),
                category: "Blueprints".to_string(),
                image_name: None,
                vaulted: None,
                ducats: None,
                mastery_req: None,
                max_level_cap: None,
                masterable: None,
                tradeable_wfm: None,
                source_type: None,
            })
        })
        .collect()
}

/// All Primary, Secondary, Melee and Operator Weapons, for the Weapons
/// completionist tracker. Includes non-craftable weapons (Coda, Prisms, etc.).
pub fn weapon_list(
    items: &[WfcdItem],
    corrections: &HashMap<String, CorrectionEntry>,
) -> Vec<CatalogItem> {
    let mut result: Vec<CatalogItem> = items
        .iter()
        .filter(|i| {
            !i.unique_name.contains("PvPVariant")
                && i.item_type != "Companion Weapon"
                && i.product_category != "SentinelWeapons"
        })
        .filter_map(|i| {
            let mut cat = fix_category(
                &i.name,
                &i.item_type,
                &i.product_category,
                &i.category,
                &i.unique_name,
            );
            let mut name = i.name.clone();
            if let Some(c) = corrections.get(&i.unique_name) {
                if c.category.as_deref() == Some("Ignored") {
                    return None;
                }
                if let Some(ref cn) = c.name {
                    name = cn.clone();
                }
                if let Some(ref cc) = c.category {
                    cat = cc.clone();
                }
            }
            if !matches!(
                cat.as_str(),
                "Primary" | "Secondary" | "Melee" | "Operator Weapons"
            ) {
                return None;
            }
            Some(CatalogItem {
                unique_name: i.unique_name.clone(),
                name,
                category: cat,
                image_name: i.image_name.clone(),
                vaulted: i.vaulted,
                ducats: i.ducats,
                mastery_req: i.mastery_req,
                max_level_cap: i.max_level_cap,
                masterable: resolve_masterable(i.masterable, &i.unique_name),
                tradeable_wfm: None,
                source_type: None,
            })
        })
        .collect();

    // Corrections-only items (e.g. Prisms, Zaw Strikes) not in WFCD but tagged as a weapon category
    let covered: HashSet<String> = result.iter().map(|i| i.unique_name.clone()).collect();
    for (path, c) in corrections.iter() {
        if covered.contains(path) {
            continue;
        }
        let cat = match c.category.as_deref() {
            Some(cat) if matches!(cat, "Primary" | "Secondary" | "Melee" | "Operator Weapons") => {
                cat.to_string()
            }
            _ => continue,
        };
        let name = match c.name.as_deref() {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => continue,
        };
        result.push(CatalogItem {
            unique_name: path.clone(),
            name,
            category: cat,
            image_name: None,
            vaulted: None,
            ducats: None,
            mastery_req: None,
            max_level_cap: None,
            masterable: None,
            tradeable_wfm: c.tradeable_wfm,
            source_type: None,
        });
    }
    result
}

/// Every item with a crafting recipe, for the Foundry search list, and the
/// weapons acquired without one, labelled with where they come from.
pub fn craftable_list(
    items: &[WfcdItem],
    recipe_keys: &HashSet<String>,
    corrections: &HashMap<String, CorrectionEntry>,
) -> Vec<CatalogItem> {
    let mut result: Vec<CatalogItem> = items
        .iter()
        .filter(|i| recipe_keys.contains(&i.unique_name) && !i.unique_name.contains("PvPVariant"))
        .filter_map(|i| {
            let mut cat = fix_category(
                &i.name,
                &i.item_type,
                &i.product_category,
                &i.category,
                &i.unique_name,
            );
            let mut name = i.name.clone();
            if let Some(c) = corrections.get(&i.unique_name) {
                if c.category.as_deref() == Some("Ignored") {
                    return None;
                }
                if let Some(ref cn) = c.name {
                    name = cn.clone();
                }
                if let Some(ref cc) = c.category {
                    cat = cc.clone();
                }
            }
            if cat == "Excluded" {
                return None;
            }
            Some(CatalogItem {
                unique_name: i.unique_name.clone(),
                name,
                category: cat,
                image_name: i.image_name.clone(),
                vaulted: i.vaulted,
                ducats: i.ducats,
                mastery_req: i.mastery_req,
                max_level_cap: i.max_level_cap,
                masterable: resolve_masterable(i.masterable, &i.unique_name),
                tradeable_wfm: None,
                source_type: None,
            })
        })
        .collect();

    // Corrections-only items (not in WFCD) that have a craftable recipe
    let covered: HashSet<String> = result.iter().map(|i| i.unique_name.clone()).collect();
    for (path, c) in corrections.iter() {
        if covered.contains(path) {
            continue;
        }
        if !recipe_keys.contains(path) {
            continue;
        }
        if c.category.as_deref() == Some("Ignored") {
            continue;
        }
        let name = match c.name.as_deref() {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => continue,
        };
        let category = c
            .category
            .clone()
            .unwrap_or_else(|| "Miscellaneous".to_string());
        result.push(CatalogItem {
            unique_name: path.clone(),
            name,
            category,
            image_name: None,
            vaulted: None,
            ducats: None,
            mastery_req: None,
            max_level_cap: None,
            masterable: None,
            tradeable_wfm: c.tradeable_wfm,
            source_type: None,
        });
    }

    // Non-recipe weapon items — acquired in-game (Wraith, Vandal, Prisma, Coda, Zaw, Amp, etc.)
    let weapon_cats: [&str; 5] = [
        "Primary",
        "Secondary",
        "Melee",
        "Archwing",
        "Operator Weapons",
    ];
    let covered: HashSet<String> = result.iter().map(|i| i.unique_name.clone()).collect();
    for i in items.iter() {
        if i.unique_name.contains("PvPVariant") {
            continue;
        }
        let mut cat = fix_category(
            &i.name,
            &i.item_type,
            &i.product_category,
            &i.category,
            &i.unique_name,
        );
        if !weapon_cats.contains(&cat.as_str()) {
            continue;
        }
        if covered.contains(&i.unique_name) {
            continue;
        }
        let mut name = i.name.clone();
        if let Some(c) = corrections.get(&i.unique_name) {
            if c.category.as_deref() == Some("Ignored") {
                continue;
            }
            if let Some(ref cn) = c.name {
                name = cn.clone();
            }
            if let Some(ref cc) = c.category {
                cat = cc.clone();
            }
        }
        if cat == "Excluded" {
            continue;
        }
        let source = acquired_source_label(&name, &i.unique_name);
        result.push(CatalogItem {
            unique_name: i.unique_name.clone(),
            name,
            category: cat,
            image_name: i.image_name.clone(),
            vaulted: i.vaulted,
            ducats: i.ducats,
            mastery_req: i.mastery_req,
            max_level_cap: i.max_level_cap,
            masterable: resolve_masterable(i.masterable, &i.unique_name),
            tradeable_wfm: None,
            source_type: Some(source.to_string()),
        });
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(unique: &str) -> CatalogItem {
        CatalogItem {
            unique_name: unique.into(),
            name: "Listed".into(),
            category: "Blueprints".into(),
            image_name: None,
            vaulted: None,
            ducats: None,
            mastery_req: None,
            max_level_cap: None,
            masterable: None,
            tradeable_wfm: None,
            source_type: None,
        }
    }

    #[test]
    fn owned_recipe_blueprints_the_list_lacks_are_named_from_their_path() {
        let list = [listed("/Lotus/Types/Recipes/Known/KnownBlueprint")];
        let owned = [
            "/Lotus/Types/Recipes/Known/KnownBlueprint".to_string(),
            "/Lotus/Types/Recipes/New/GarudaSystemsBlueprint".to_string(),
            "/Lotus/Types/Recipes/New/GarudaSystemsBlueprint".to_string(),
            "/Lotus/Types/Items/NotABlueprint".to_string(),
        ];
        let added = owned_blueprints(&list, &owned);
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].name, "Garuda Systems Blueprint");
        assert_eq!(added[0].category, "Blueprints");
    }
}
