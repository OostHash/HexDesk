//! Details of everything that is no mod, arcane or gear: resources, fish,
//! gear items, railjack parts and pet parts, read from WFCD's category files
//! (`Resources.json`, `Misc.json`, ...).

use serde::{Deserialize, Serialize};

use crate::details::Drop;
use crate::gear::{crafting_of, Crafting, RawComponent};
use crate::parse::{drops_of, RawDrop};
use crate::text;

/// WFCD's `tradable` is left out: it is false for many of these items that
/// warframe.market lists.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlainDetails {
    pub unique_name: String,
    pub name: String,
    /// "Resource", "Fish", "Railjack Turret", ...
    pub type_name: String,
    pub description: Option<String>,
    /// Where to find it, as the game's description says.
    pub location: Option<String>,
    /// Highest chance first.
    pub drops: Vec<Drop>,
    pub crafting: Option<Crafting>,
    pub wiki_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawPlain {
    pub(crate) unique_name: String,
    name: String,
    #[serde(rename = "type", default)]
    type_name: String,
    description: Option<String>,
    #[serde(default)]
    drops: Vec<RawDrop>,
    #[serde(default)]
    components: Vec<RawComponent>,
    build_price: Option<u64>,
    build_time: Option<u64>,
    build_quantity: Option<u32>,
    wikia_url: Option<String>,
}

/// Whether a WFCD category file holds plain items.
pub fn is_plain_category(category: &str) -> bool {
    matches!(
        category,
        "Resources" | "Misc" | "Gear" | "Fish" | "Railjack" | "Pets"
    )
}

/// The description without its location line, and the location.
fn split_location(raw: Option<&str>) -> (Option<String>, Option<String>) {
    let mut location = None;
    let mut description = Vec::new();
    for line in raw.map(text::lines).unwrap_or_default() {
        match line.strip_prefix("Location:") {
            Some(place) if location.is_none() => location = Some(place.trim().to_string()),
            _ => description.push(line),
        }
    }
    let joined = description.join(" ");
    (
        (!joined.is_empty()).then_some(joined),
        location.filter(|place| !place.is_empty()),
    )
}

impl RawPlain {
    pub(crate) fn into_details(self) -> PlainDetails {
        let (description, location) = split_location(self.description.as_deref());
        PlainDetails {
            drops: drops_of(&self.drops, &self.name),
            crafting: crafting_of(
                &self.components,
                self.build_price,
                self.build_time,
                self.build_quantity,
            ),
            description,
            location,
            unique_name: self.unique_name,
            name: self.name,
            type_name: self.type_name,
            wiki_url: self.wikia_url,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn details(value: serde_json::Value) -> PlainDetails {
        RawPlain::deserialize(value)
            .expect("test entry is valid")
            .into_details()
    }

    #[test]
    fn a_resource_keeps_its_location_apart_from_its_description() {
        let ganglion = details(json!({
            "uniqueName": "/r", "name": "Ganglion", "type": "Resource",
            "description": "A fallen clump of nerve fibers.\n\nLocation: Cambion Drift on Deimos",
            "tradable": false,
            "drops": [
                { "location": "Deimos A", "type": "15X Ganglion", "chance": 25.29, "rarity": "Uncommon" },
                { "location": "Deimos B", "type": "Ganglion", "chance": 33.33, "rarity": "Common" }
            ]
        }));
        assert_eq!(
            ganglion.description.as_deref(),
            Some("A fallen clump of nerve fibers.")
        );
        assert_eq!(
            ganglion.location.as_deref(),
            Some("Cambion Drift on Deimos")
        );
        assert_eq!(ganglion.drops[0].location, "Deimos B");
        assert_eq!(ganglion.drops[0].variant, None);
        assert_eq!(ganglion.drops[1].variant.as_deref(), Some("15X Ganglion"));
        assert!(ganglion.crafting.is_none());
    }

    #[test]
    fn an_item_without_text_drops_or_recipe_has_none_of_them() {
        let bare = details(json!({ "uniqueName": "/b", "name": "Bare" }));
        assert_eq!(bare.description, None);
        assert_eq!(bare.location, None);
        assert!(bare.drops.is_empty());
        assert!(bare.crafting.is_none());
    }

    #[test]
    fn a_crafted_item_keeps_its_recipe() {
        let cell = details(json!({
            "uniqueName": "/g", "name": "Specter", "type": "Gear",
            "components": [{ "uniqueName": "/c", "itemCount": 3 }],
            "buildPrice": 1000, "buildTime": 60, "buildQuantity": 10
        }));
        let crafting = cell.crafting.expect("it has a recipe");
        assert_eq!(crafting.components[0].count, 3);
        assert_eq!(crafting.build_quantity, Some(10));
    }
}
