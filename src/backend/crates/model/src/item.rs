//! Item identities and the index that resolves paths and names to them.
//!
//! An item definition is identified by its unique path, normalized
//! ([`ItemId`]). A display name is a label: several items can share one, so a
//! name lookup can be ambiguous and says so ([`NameMatch`]). A warframe.market
//! slug is a foreign key ([`MarketSlug`]).

use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// The identity of an item definition: its unique path, normalized.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ItemId(String);

impl ItemId {
    /// The identity for a path as the game, WFCD or the Public Export writes
    /// it. The game's paths for store items carry an extra `/StoreItems`
    /// segment that the catalogue does not, so it is dropped.
    pub fn from_path(path: &str) -> ItemId {
        let path = path.trim();
        ItemId(match path.strip_prefix("/Lotus/StoreItems/") {
            Some(rest) => format!("/Lotus/{rest}"),
            None => path.to_string(),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A warframe.market item slug.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MarketSlug(String);

impl MarketSlug {
    pub fn new(slug: impl Into<String>) -> MarketSlug {
        MarketSlug(slug.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The slug and its blueprint-suffix sibling. warframe.market lists a
    /// prime component blueprint under the suffixless slug
    /// (`nautilus_prime_systems`) while the catalogue names it "... Blueprint",
    /// so a price can arrive under either spelling.
    pub fn variants(&self) -> [MarketSlug; 2] {
        let sibling = match self.0.strip_suffix("_blueprint") {
            Some(base) => base.to_string(),
            None => format!("{}_blueprint", self.0),
        };
        [self.clone(), MarketSlug(sibling)]
    }
}

impl fmt::Display for MarketSlug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a path resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathMatch {
    /// A known item.
    Known(ItemId),
    /// A known alternate path of another item.
    Alias { alias: ItemId, canonical: ItemId },
    /// No item has this path.
    Unknown(ItemId),
}

impl PathMatch {
    /// The item the path stands for, when it is known.
    pub fn id(&self) -> Option<&ItemId> {
        match self {
            PathMatch::Known(id) | PathMatch::Alias { canonical: id, .. } => Some(id),
            PathMatch::Unknown(_) => None,
        }
    }
}

/// What a display name resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameMatch {
    /// Exactly one item has this name.
    Known(ItemId),
    /// Several items have this name, in index order.
    Ambiguous(Vec<ItemId>),
    /// No item has this name.
    Unknown,
}

impl NameMatch {
    /// The single item with this name, or the first of several in index
    /// order. Callers that cannot ask which one was meant use this, and
    /// should log an ambiguous match.
    pub fn first(&self) -> Option<&ItemId> {
        match self {
            NameMatch::Known(id) => Some(id),
            NameMatch::Ambiguous(ids) => ids.first(),
            NameMatch::Unknown => None,
        }
    }
}

/// Resolves paths and display names to item identities, and knows aliases
/// and blueprint relations.
#[derive(Debug, Clone, Default)]
pub struct ItemIndex {
    names: HashMap<ItemId, String>,
    /// Lower-cased display name → items with that name, in index order.
    by_name: HashMap<String, Vec<ItemId>>,
    aliases: HashMap<ItemId, ItemId>,
    result_of: HashMap<ItemId, ItemId>,
    blueprint_of: HashMap<ItemId, ItemId>,
}

impl ItemIndex {
    /// An index of items and their display names, in the given order. A path
    /// listed twice keeps its first name.
    pub fn new<P: AsRef<str>, N: Into<String>>(
        items: impl IntoIterator<Item = (P, N)>,
    ) -> ItemIndex {
        let mut index = ItemIndex::default();
        for (path, name) in items {
            let id = ItemId::from_path(path.as_ref());
            if index.names.contains_key(&id) {
                continue;
            }
            let name = name.into();
            index
                .by_name
                .entry(name.to_lowercase())
                .or_default()
                .push(id.clone());
            index.names.insert(id, name);
        }
        index
    }

    /// Records `alias` as an alternate path of `canonical`.
    pub fn add_alias(&mut self, alias: &str, canonical: &str) {
        self.aliases
            .insert(ItemId::from_path(alias), ItemId::from_path(canonical));
    }

    /// Records that `blueprint` builds `result`.
    pub fn add_blueprint(&mut self, blueprint: &str, result: &str) {
        let (blueprint, result) = (ItemId::from_path(blueprint), ItemId::from_path(result));
        self.result_of.insert(blueprint.clone(), result.clone());
        self.blueprint_of.insert(result, blueprint);
    }

    /// What `path` stands for. A known item wins over an alias with the same
    /// path.
    pub fn resolve_path(&self, path: &str) -> PathMatch {
        let id = ItemId::from_path(path);
        if self.names.contains_key(&id) {
            return PathMatch::Known(id);
        }
        match self.aliases.get(&id) {
            Some(canonical) => PathMatch::Alias {
                alias: id,
                canonical: canonical.clone(),
            },
            None => PathMatch::Unknown(id),
        }
    }

    /// The items named `name`, case-insensitively.
    pub fn resolve_name(&self, name: &str) -> NameMatch {
        match self
            .by_name
            .get(&name.trim().to_lowercase())
            .map(Vec::as_slice)
        {
            None | Some([]) => NameMatch::Unknown,
            Some([id]) => NameMatch::Known(id.clone()),
            Some(ids) => NameMatch::Ambiguous(ids.to_vec()),
        }
    }

    /// The display name of an item.
    pub fn name(&self, id: &ItemId) -> Option<&str> {
        self.names.get(id).map(String::as_str)
    }

    /// Whether `id` is an alias of an item that is in the index.
    pub fn is_alias_of_known(&self, id: &ItemId) -> bool {
        self.aliases
            .get(id)
            .is_some_and(|canonical| self.names.contains_key(canonical))
    }

    /// The item a blueprint builds.
    pub fn result_of(&self, blueprint: &ItemId) -> Option<&ItemId> {
        self.result_of.get(blueprint)
    }

    /// The blueprint that builds an item.
    pub fn blueprint_of(&self, result: &ItemId) -> Option<&ItemId> {
        self.blueprint_of.get(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> ItemIndex {
        let mut index = ItemIndex::new([
            ("/Lotus/Powersuits/Ninja/NinjaPrime", "Ash Prime"),
            (
                "/Lotus/Types/Recipes/WarframeRecipes/AshPrimeBlueprint",
                "Ash Prime Blueprint",
            ),
            (
                "/Lotus/Types/Recipes/ArchwingRecipes/PrimeArchwing/PrimeArchwingChassisComponent",
                "Odonata Prime Harness Blueprint",
            ),
            (
                "/Lotus/Types/Recipes/ArchwingRecipes/PrimeArchwing/PrimeArchwingChassisBlueprint",
                "Odonata Prime Harness Blueprint",
            ),
            ("/Lotus/Powersuits/SiriusOrion/SiriusSuit", "Sirius & Orion"),
        ]);
        index.add_alias(
            "/Lotus/Powersuits/SiriusOrion/OrionSuit",
            "/Lotus/Powersuits/SiriusOrion/SiriusSuit",
        );
        index.add_blueprint(
            "/Lotus/Types/Recipes/WarframeRecipes/AshPrimeBlueprint",
            "/Lotus/Powersuits/Ninja/NinjaPrime",
        );
        index
    }

    #[test]
    fn store_item_paths_lose_their_store_segment() {
        assert_eq!(
            ItemId::from_path("/Lotus/StoreItems/Upgrades/Mods/Rifle/DualStat/Serration").as_str(),
            "/Lotus/Upgrades/Mods/Rifle/DualStat/Serration"
        );
        // Only the leading segment: other paths that mention store items stay.
        assert_eq!(
            ItemId::from_path("/Lotus/Types/StoreItems/AvatarImages/GlyphA").as_str(),
            "/Lotus/Types/StoreItems/AvatarImages/GlyphA"
        );
        assert_eq!(ItemId::from_path(" /Lotus/X ").as_str(), "/Lotus/X");
    }

    #[test]
    fn a_known_path_resolves_to_itself_also_as_a_store_path() {
        let index = index();
        assert_eq!(
            index.resolve_path("/Lotus/StoreItems/Powersuits/Ninja/NinjaPrime"),
            PathMatch::Known(ItemId::from_path("/Lotus/Powersuits/Ninja/NinjaPrime"))
        );
    }

    #[test]
    fn an_alias_resolves_to_its_canonical_item() {
        let index = index();
        let resolved = index.resolve_path("/Lotus/Powersuits/SiriusOrion/OrionSuit");
        assert_eq!(
            resolved.id(),
            Some(&ItemId::from_path(
                "/Lotus/Powersuits/SiriusOrion/SiriusSuit"
            ))
        );
        assert!(matches!(resolved, PathMatch::Alias { .. }));
        assert!(index.is_alias_of_known(&ItemId::from_path(
            "/Lotus/Powersuits/SiriusOrion/OrionSuit"
        )));
    }

    #[test]
    fn an_unknown_path_says_so() {
        let resolved = index().resolve_path("/Lotus/Nothing/Here");
        assert_eq!(
            resolved,
            PathMatch::Unknown(ItemId::from_path("/Lotus/Nothing/Here"))
        );
        assert_eq!(resolved.id(), None);
    }

    #[test]
    fn names_resolve_case_insensitively() {
        assert_eq!(
            index().resolve_name("  ash prime "),
            NameMatch::Known(ItemId::from_path("/Lotus/Powersuits/Ninja/NinjaPrime"))
        );
        assert_eq!(index().resolve_name("Excalibur"), NameMatch::Unknown);
    }

    #[test]
    fn a_shared_name_is_ambiguous_and_keeps_index_order() {
        let resolved = index().resolve_name("Odonata Prime Harness Blueprint");
        let NameMatch::Ambiguous(ids) = &resolved else {
            panic!("expected an ambiguous match, got {resolved:?}");
        };
        assert_eq!(ids.len(), 2);
        assert_eq!(resolved.first(), Some(&ids[0]));
        assert!(ids[0].as_str().ends_with("ChassisComponent"));
    }

    #[test]
    fn blueprints_and_results_point_at_each_other() {
        let index = index();
        let blueprint = ItemId::from_path("/Lotus/Types/Recipes/WarframeRecipes/AshPrimeBlueprint");
        let result = ItemId::from_path("/Lotus/Powersuits/Ninja/NinjaPrime");
        assert_eq!(index.result_of(&blueprint), Some(&result));
        assert_eq!(index.blueprint_of(&result), Some(&blueprint));
        assert_eq!(index.name(&result), Some("Ash Prime"));
    }

    #[test]
    fn a_path_listed_twice_keeps_its_first_name() {
        let index = ItemIndex::new([("/Lotus/A", "First"), ("/Lotus/A", "Second")]);
        assert_eq!(index.name(&ItemId::from_path("/Lotus/A")), Some("First"));
        assert_eq!(index.resolve_name("Second"), NameMatch::Unknown);
    }

    #[test]
    fn slug_variants_add_and_strip_the_blueprint_suffix() {
        assert_eq!(
            MarketSlug::new("nautilus_prime_systems_blueprint").variants(),
            [
                MarketSlug::new("nautilus_prime_systems_blueprint"),
                MarketSlug::new("nautilus_prime_systems"),
            ]
        );
        assert_eq!(
            MarketSlug::new("serration").variants(),
            [
                MarketSlug::new("serration"),
                MarketSlug::new("serration_blueprint")
            ]
        );
    }
}
