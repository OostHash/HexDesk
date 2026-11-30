//! Display names and icons by uniqueName, from every name table the sources
//! offer.

use std::collections::HashMap;

/// Every uniqueName → display name lookup the catalogue builder may use.
///
/// WFCD's `components[]` entries carry no `name`, and a component's
/// path is not a name: DE's path token for a warframe's Neuroptics is
/// `...HelmetComponent`. So a component is named by looking its uniqueName up
/// in a database that holds the real text, never by reading the path.
#[derive(Default)]
pub(crate) struct NameResolver {
    /// DE's ExportResources uniqueName → language key, through dict.en.json.
    /// Covers built parts ("Yareli Prime Neuroptics", "Akstiletto Prime Barrel").
    pub(crate) by_unique: HashMap<String, String>,
    /// ExportRecipes blueprint path → the path it crafts.
    pub(crate) blueprint_result: HashMap<String, String>,
    /// Relics.json `rewards[].item`, keyed by the same uniqueName.
    pub(crate) relic_names: HashMap<String, String>,
    /// Names WFCD itself gives top-level items.
    pub(crate) top_level: HashMap<String, String>,
    /// ExportResources uniqueName → icon file name (last segment of DE's `icon` path).
    pub(crate) icons: HashMap<String, String>,
}

impl NameResolver {
    /// The icon file DE's data gives `unique`. A blueprint has no icon entry of
    /// its own; it wears the icon of what it crafts, as it does in the game
    /// ("Yareli Prime Neuroptics Blueprint" shows the Neuroptics icon).
    pub(crate) fn icon(&self, unique: &str) -> Option<&str> {
        self.icons
            .get(unique)
            .or_else(|| self.icons.get(self.blueprint_result.get(unique)?))
            .map(|s| s.as_str())
    }

    /// The display name DE's data gives `unique`, or `None` when no database
    /// knows it. Callers decide what an unnamed entry means.
    pub(crate) fn resolve(&self, unique: &str) -> Option<String> {
        if let Some(n) = self.by_unique.get(unique) {
            return Some(n.clone());
        }
        // A blueprint has no text of its own in ExportResources: it is named
        // for what it crafts, as the game shows it ("Yareli Prime Neuroptics
        // Blueprint").
        if let Some(result) = self.blueprint_result.get(unique) {
            let crafted = self
                .by_unique
                .get(result)
                .or_else(|| self.top_level.get(result));
            if let Some(n) = crafted {
                return Some(if n.ends_with(" Blueprint") {
                    n.clone()
                } else {
                    format!("{n} Blueprint")
                });
            }
        }
        self.relic_names
            .get(unique)
            .or_else(|| self.top_level.get(unique))
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::export_plus::{parse_blueprint_results, parse_icon_db, parse_name_db};
    use crate::sources::relics::parse_relic_item_names;

    // ── NameResolver: components are named by uniqueName lookup, never by path ─

    fn resolver_fixture() -> NameResolver {
        let resources = serde_json::json!({
            "/Lotus/Types/Recipes/WarframeRecipes/YareliPrimeHelmetComponent": {
                "name": "/Lotus/Language/Primes/CraftingComponent_YareliPrimeHelmetName",
                "icon": "/Lotus/Interface/Icons/StoreIcons/Resources/CraftingComponents/GenericWarframePrimeHelmet.png"
            },
            "/Lotus/Types/Recipes/Weapons/WeaponParts/AkstilettoPrimeBarrel": {
                "name": "/Lotus/Language/Menu/CraftingComponent_AkstilettoPrimeBarrel"
            },
            "/Lotus/Types/Items/NoText": { "name": "/Lotus/Language/Missing" }
        });
        let dict = serde_json::json!({
            "/Lotus/Language/Primes/CraftingComponent_YareliPrimeHelmetName": "Yareli Prime Neuroptics",
            "/Lotus/Language/Menu/CraftingComponent_AkstilettoPrimeBarrel": "Akstiletto Prime Barrel"
        });
        let recipes = serde_json::json!({
            "/Lotus/Types/Recipes/WarframeRecipes/YareliPrimeHelmetBlueprint": {
                "resultType": "/Lotus/Types/Recipes/WarframeRecipes/YareliPrimeHelmetComponent"
            },
            "/Lotus/Types/Recipes/Weapons/CorvasBlueprint": {
                "resultType": "/Lotus/Weapons/Corvas/Corvas"
            }
        });
        let relics = serde_json::json!([{ "rewards": [{ "item": {
            "uniqueName": "/Lotus/Types/Recipes/Weapons/WeaponParts/CorufellPrimeHandle",
            "name": "Corufell Prime Handle"
        }}]}]);
        let mut r = NameResolver {
            by_unique: parse_name_db(Some(&resources), Some(&dict)),
            blueprint_result: parse_blueprint_results(Some(&recipes)),
            relic_names: parse_relic_item_names(Some(&relics)),
            top_level: HashMap::new(),
            icons: parse_icon_db(Some(&resources)),
        };
        r.top_level
            .insert("/Lotus/Weapons/Corvas/Corvas".into(), "Corvas".into());
        r
    }

    #[test]
    fn parts_and_their_blueprints_wear_the_part_icon_not_the_parents() {
        let r = resolver_fixture();
        assert_eq!(
            r.icon("/Lotus/Types/Recipes/WarframeRecipes/YareliPrimeHelmetComponent"),
            Some("GenericWarframePrimeHelmet.png")
        );
        // The blueprint has no icon entry; it shows what it crafts.
        assert_eq!(
            r.icon("/Lotus/Types/Recipes/WarframeRecipes/YareliPrimeHelmetBlueprint"),
            Some("GenericWarframePrimeHelmet.png")
        );
        // Nothing known → no icon, so the caller keeps whatever image it already had.
        assert_eq!(r.icon("/Lotus/Types/Recipes/Weapons/CorvasBlueprint"), None);
        assert!(parse_icon_db(None).is_empty());
    }

    #[test]
    fn neuroptics_is_named_from_the_database_not_the_path() {
        // DE's path token for Neuroptics is "Helmet"; the name table says otherwise.
        let r = resolver_fixture();
        assert_eq!(
            r.resolve("/Lotus/Types/Recipes/WarframeRecipes/YareliPrimeHelmetComponent")
                .as_deref(),
            Some("Yareli Prime Neuroptics")
        );
        assert_eq!(
            r.resolve("/Lotus/Types/Recipes/WarframeRecipes/YareliPrimeHelmetBlueprint")
                .as_deref(),
            Some("Yareli Prime Neuroptics Blueprint")
        );
    }

    #[test]
    fn weapon_parts_and_blueprints_resolve() {
        let r = resolver_fixture();
        assert_eq!(
            r.resolve("/Lotus/Types/Recipes/Weapons/WeaponParts/AkstilettoPrimeBarrel")
                .as_deref(),
            Some("Akstiletto Prime Barrel")
        );
        // A blueprint for a top-level item is named for the item it crafts.
        assert_eq!(
            r.resolve("/Lotus/Types/Recipes/Weapons/CorvasBlueprint")
                .as_deref(),
            Some("Corvas Blueprint")
        );
    }

    #[test]
    fn relic_reward_names_cover_paths_the_export_lacks() {
        let r = resolver_fixture();
        assert_eq!(
            r.resolve("/Lotus/Types/Recipes/Weapons/WeaponParts/CorufellPrimeHandle")
                .as_deref(),
            Some("Corufell Prime Handle")
        );
    }

    #[test]
    fn unknown_paths_are_never_guessed_from_their_tail() {
        let r = resolver_fixture();
        assert_eq!(
            r.resolve("/Lotus/Types/Recipes/WarframeRecipes/SomeNewHelmetComponent"),
            None
        );
        // A language key the dictionary cannot resolve yields no name either.
        assert_eq!(r.resolve("/Lotus/Types/Items/NoText"), None);
    }

    #[test]
    fn missing_name_tables_resolve_nothing() {
        assert!(parse_name_db(None, None).is_empty());
    }
}
