//! The English name tables: item names from the item tables, such as
//! `ExportResources_en.json` and `ExportUpgrades_en.json`, and solar node
//! names from `ExportRegions_en.json`. They follow a game update as soon as
//! Digital Extremes publishes it, so they name items and nodes the other
//! catalogue sources do not know yet.

use std::collections::HashMap;

use serde::Deserialize;

use crate::error::ExportError;
use crate::hash::ContentHash;
use crate::manifest::is_unique_name;

/// The node name table's name in the index.
pub const REGIONS: &str = "ExportRegions_en.json";

/// The fewest named nodes a whole region table holds. The export lists
/// about 280.
pub const MIN_NODES: usize = 200;

/// The largest name table read. The largest, the cosmetics table, is about
/// 2 MB.
const MAX_BYTES: usize = 16 * 1024 * 1024;
/// The longest name kept. Real names are far shorter.
const MAX_NAME: usize = 200;

/// An item table of the export: which kind of item it lists decides how the
/// catalogue files its items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemTable {
    /// Resources, decorations and other stackable items.
    Resources,
    /// Mods.
    Upgrades,
    /// Relics and arcanes.
    RelicArcane,
    /// Warframes, archwings and necramechs.
    Warframes,
    /// Weapons.
    Weapons,
    /// Sentinels and pets.
    Sentinels,
    /// Skins and other cosmetics.
    Customs,
    /// Glyphs, emotes, Honoria and other profile and decorative items.
    Flavour,
    /// Blueprints. The recipe table holds no names: it is read with
    /// [`parse_blueprint_results`], and [`ItemNames::name_blueprints`] names
    /// each blueprint after what it builds.
    Recipes,
}

impl ItemTable {
    /// Every table HexDesk reads names from. [`ItemTable::Recipes`] is not
    /// one of them.
    pub const ALL: [ItemTable; 8] = [
        ItemTable::Resources,
        ItemTable::Upgrades,
        ItemTable::RelicArcane,
        ItemTable::Warframes,
        ItemTable::Weapons,
        ItemTable::Sentinels,
        ItemTable::Customs,
        ItemTable::Flavour,
    ];

    /// The list inside the file, such as `ExportUpgrades`.
    pub fn key(self) -> &'static str {
        match self {
            ItemTable::Resources => "ExportResources",
            ItemTable::Upgrades => "ExportUpgrades",
            ItemTable::RelicArcane => "ExportRelicArcane",
            ItemTable::Warframes => "ExportWarframes",
            ItemTable::Weapons => "ExportWeapons",
            ItemTable::Sentinels => "ExportSentinels",
            ItemTable::Customs => "ExportCustoms",
            ItemTable::Flavour => "ExportFlavour",
            ItemTable::Recipes => "ExportRecipes",
        }
    }

    /// The file's name in the index, such as `ExportUpgrades_en.json`.
    pub fn file_name(self) -> String {
        format!("{}_en.json", self.key())
    }

    /// The fewest named items, or for the recipe table blueprints, a whole
    /// table holds: about two thirds of what the export lists, so a cut-off
    /// or changed file is refused.
    pub fn min_items(self) -> usize {
        match self {
            ItemTable::Resources => 2_500,
            ItemTable::Upgrades => 1_000,
            ItemTable::RelicArcane => 2_300,
            ItemTable::Warframes => 80,
            ItemTable::Weapons => 550,
            ItemTable::Sentinels => 20,
            ItemTable::Customs => 3_200,
            ItemTable::Flavour => 1_800,
            ItemTable::Recipes => 1_200,
        }
    }
}

/// One item of an item table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportItem {
    /// The English name.
    pub name: String,
    /// The table that lists it.
    pub table: ItemTable,
    /// The inventory slot, such as `LongGuns`, when the table gives one.
    pub product_category: Option<String>,
}

/// Items by `uniqueName`, from one or more item tables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemNames {
    items: HashMap<String, ExportItem>,
}

impl ItemNames {
    /// The item `unique_name`.
    pub fn get(&self, unique_name: &str) -> Option<&ExportItem> {
        self.items.get(unique_name)
    }

    /// Every item, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ExportItem)> {
        self.items
            .iter()
            .map(|(unique_name, item)| (unique_name.as_str(), item))
    }

    /// How many items have a name.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether no item has a name.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The items of all `tables` together. An item two tables list keeps
    /// the entry of the first.
    pub fn merged<'a>(tables: impl IntoIterator<Item = &'a ItemNames>) -> ItemNames {
        let mut items = HashMap::new();
        for table in tables {
            for (unique_name, item) in &table.items {
                items
                    .entry(unique_name.clone())
                    .or_insert_with(|| item.clone());
            }
        }
        ItemNames { items }
    }

    /// Names each blueprint of `results` these names lack after what it
    /// builds, such as "Brysko Blueprint" for the blueprint that builds
    /// Brysko. A blueprint whose result has no name stays unnamed.
    pub fn name_blueprints(&mut self, results: &BlueprintResults) {
        let mut named = Vec::new();
        for (blueprint, result) in &results.results {
            if self.items.contains_key(blueprint) {
                continue;
            }
            let Some(built) = self.items.get(result) else {
                continue;
            };
            let name = if built.name.ends_with("Blueprint") {
                built.name.clone()
            } else {
                format!("{} Blueprint", built.name)
            };
            named.push((blueprint.clone(), name));
        }
        for (blueprint, name) in named {
            self.items.insert(
                blueprint,
                ExportItem {
                    name,
                    table: ItemTable::Recipes,
                    product_category: None,
                },
            );
        }
    }
}

/// What each blueprint builds, by the blueprint's `uniqueName`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlueprintResults {
    results: HashMap<String, String>,
}

impl BlueprintResults {
    /// The `uniqueName` of what `blueprint` builds.
    pub fn get(&self, blueprint: &str) -> Option<&str> {
        self.results.get(blueprint).map(String::as_str)
    }

    /// How many blueprints are listed.
    pub fn len(&self) -> usize {
        self.results.len()
    }

    /// Whether no blueprint is listed.
    pub fn is_empty(&self) -> bool {
        self.results.is_empty()
    }
}

/// Solar node names by node id, such as `SolNode94`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeNames {
    nodes: HashMap<String, String>,
}

impl NodeNames {
    /// The node's name with its planet, such as "Apollodorus (Mercury)".
    pub fn get(&self, id: &str) -> Option<&str> {
        self.nodes.get(id).map(String::as_str)
    }

    /// Every node id and its name, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.nodes
            .iter()
            .map(|(id, name)| (id.as_str(), name.as_str()))
    }

    /// How many nodes have a name.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether no node has a name.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

#[derive(Deserialize)]
struct RawRecipes {
    #[serde(rename = "ExportRecipes")]
    recipes: Vec<RawRecipe>,
}

#[derive(Deserialize)]
struct RawRecipe {
    #[serde(rename = "uniqueName")]
    unique_name: String,
    #[serde(rename = "resultType")]
    result_type: String,
}

/// An entry of an item table. Other lists in the same file, such as
/// `ExportModSet`, have entries without a name; those are never read.
#[derive(Deserialize)]
struct RawItem {
    #[serde(rename = "uniqueName")]
    unique_name: Option<String>,
    name: Option<String>,
    #[serde(rename = "productCategory")]
    product_category: Option<String>,
}

#[derive(Deserialize)]
struct RawRegions {
    #[serde(rename = "ExportRegions")]
    regions: Vec<RawRegion>,
}

#[derive(Deserialize)]
struct RawRegion {
    #[serde(rename = "uniqueName")]
    unique_name: String,
    name: String,
    #[serde(rename = "systemName")]
    system_name: String,
}

/// Reads the item table `table`, which must have the hash `expected` from
/// the index. Entries without a plain `uniqueName` or a usable name are left
/// out, and the count of those is returned; a table with fewer than
/// [`ItemTable::min_items`] names is refused.
pub fn parse_item_names(
    table: ItemTable,
    bytes: &[u8],
    expected: &ContentHash,
) -> Result<(ItemNames, usize), ExportError> {
    const WHAT: &str = "item name table";
    if table == ItemTable::Recipes {
        return Err(ExportError::Format {
            what: WHAT,
            reason: "the recipe table holds no names".into(),
        });
    }
    check(WHAT, bytes, expected)?;
    let mut raw: HashMap<String, Vec<RawItem>> = from_json(WHAT, bytes)?;
    let entries = raw.remove(table.key()).ok_or_else(|| ExportError::Format {
        what: WHAT,
        reason: format!("it has no {} list", table.key()),
    })?;
    let mut items = HashMap::with_capacity(entries.len());
    let mut skipped = 0;
    for entry in entries {
        let name = entry.name.as_deref().and_then(clean_name);
        match (entry.unique_name, name) {
            (Some(unique_name), Some(name)) if is_unique_name(&unique_name) => {
                let product_category = entry
                    .product_category
                    .filter(|c| !c.is_empty() && c.chars().all(|c| c.is_ascii_alphanumeric()));
                items.insert(
                    unique_name,
                    ExportItem {
                        name,
                        table,
                        product_category,
                    },
                );
            }
            _ => skipped += 1,
        }
    }
    if items.len() < table.min_items() {
        return Err(ExportError::Incomplete {
            what: WHAT,
            found: items.len(),
            min: table.min_items(),
        });
    }
    Ok((ItemNames { items }, skipped))
}

/// Reads the recipe table, which must have the hash `expected` from the
/// index. Entries whose blueprint or result is not a plain `uniqueName` are
/// left out, and the count of those is returned; a table with fewer than
/// [`ItemTable::min_items`] blueprints is refused.
pub fn parse_blueprint_results(
    bytes: &[u8],
    expected: &ContentHash,
) -> Result<(BlueprintResults, usize), ExportError> {
    const WHAT: &str = "recipe table";
    check(WHAT, bytes, expected)?;
    let raw: RawRecipes = from_json(WHAT, bytes)?;
    let mut results = HashMap::with_capacity(raw.recipes.len());
    let mut skipped = 0;
    for entry in raw.recipes {
        if is_unique_name(&entry.unique_name) && is_unique_name(&entry.result_type) {
            results.insert(entry.unique_name, entry.result_type);
        } else {
            skipped += 1;
        }
    }
    let min = ItemTable::Recipes.min_items();
    if results.len() < min {
        return Err(ExportError::Incomplete {
            what: WHAT,
            found: results.len(),
            min,
        });
    }
    Ok((BlueprintResults { results }, skipped))
}

/// Reads the node name table, which must have the hash `expected` from the
/// index. Entries without a plain node id, a usable name or a planet are
/// left out, and the count of those is returned; a table with fewer than
/// [`MIN_NODES`] nodes is refused.
pub fn parse_node_names(
    bytes: &[u8],
    expected: &ContentHash,
) -> Result<(NodeNames, usize), ExportError> {
    const WHAT: &str = "node name table";
    check(WHAT, bytes, expected)?;
    let raw: RawRegions = from_json(WHAT, bytes)?;
    let mut nodes = HashMap::with_capacity(raw.regions.len());
    let mut skipped = 0;
    for entry in raw.regions {
        let name = clean_name(&entry.name).map(|name| title_case_shouted(&name));
        let system = clean_name(&entry.system_name).map(|name| title_case_shouted(&name));
        match (name, system) {
            (Some(name), Some(system)) if is_node_id(&entry.unique_name) => {
                nodes.insert(entry.unique_name, format!("{name} ({system})"));
            }
            _ => skipped += 1,
        }
    }
    if nodes.len() < MIN_NODES {
        return Err(ExportError::Incomplete {
            what: WHAT,
            found: nodes.len(),
            min: MIN_NODES,
        });
    }
    Ok((NodeNames { nodes }, skipped))
}

fn check(what: &'static str, bytes: &[u8], expected: &ContentHash) -> Result<(), ExportError> {
    if bytes.len() > MAX_BYTES {
        return Err(ExportError::TooLarge {
            what,
            bytes: bytes.len() as u64,
        });
    }
    if !expected.matches(bytes) {
        return Err(ExportError::HashMismatch { what: what.into() });
    }
    Ok(())
}

fn from_json<'a, T: Deserialize<'a>>(
    what: &'static str,
    bytes: &'a [u8],
) -> Result<T, ExportError> {
    serde_json::from_slice(bytes).map_err(|error| ExportError::Format {
        what,
        reason: error.to_string(),
    })
}

/// The name as the game shows it: markup such as `<RETRO_TM>` removed,
/// spaces collapsed. `None` for an empty, overlong or control-character name.
fn clean_name(raw: &str) -> Option<String> {
    let mut text = String::with_capacity(raw.len());
    let mut in_tag = false;
    for c in raw.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            _ if c.is_control() => return None,
            _ => text.push(c),
        }
    }
    let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty() && name.chars().count() <= MAX_NAME).then_some(name)
}

/// Some node and planet names are all capitals ("VOID CASCADE", "FORNAX");
/// those are spelled in title case like the others.
fn title_case_shouted(name: &str) -> String {
    let shouted = name.chars().any(char::is_alphabetic) && !name.chars().any(char::is_lowercase);
    if !shouted {
        return name.to_string();
    }
    name.split(' ')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_string() + &chars.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A node id as the worldstate writes it, such as `SolNode94` or
/// `TauNode104`: letters, digits and `_` only.
fn is_node_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A whole `table` with `extra` entries besides the filler.
    fn table_json(table: ItemTable, extra: &str) -> String {
        let mut items: Vec<String> = (0..table.min_items())
            .map(|i| {
                format!(
                    r#"{{"uniqueName":"/Lotus/Types/Items/Item{i}","name":"Item {i}","description":"","codexSecret":false}}"#
                )
            })
            .collect();
        if !extra.is_empty() {
            items.push(extra.to_string());
        }
        format!(r#"{{"{}":[{}]}}"#, table.key(), items.join(","))
    }

    fn regions_json(entries: usize, extra: &str) -> String {
        let mut nodes: Vec<String> = (0..entries)
            .map(|i| {
                format!(
                    r#"{{"uniqueName":"SolNode{i}","name":"Node {i}","systemIndex":0,"systemName":"Mercury","nodeType":0}}"#
                )
            })
            .collect();
        if !extra.is_empty() {
            nodes.push(extra.to_string());
        }
        format!(r#"{{"ExportRegions":[{}]}}"#, nodes.join(","))
    }

    fn items(table: ItemTable, json: &str) -> Result<(ItemNames, usize), ExportError> {
        parse_item_names(table, json.as_bytes(), &ContentHash::of(json.as_bytes()))
    }

    fn nodes(json: &str) -> Result<(NodeNames, usize), ExportError> {
        parse_node_names(json.as_bytes(), &ContentHash::of(json.as_bytes()))
    }

    #[test]
    fn a_new_item_gets_its_english_name() {
        let json = table_json(
            ItemTable::Resources,
            r#"{"uniqueName":"/Lotus/Types/Gameplay/TauFornax/Resources/TauFornaxDogTagAce","name":"Fornax Alliance Ace Card"}"#,
        );
        let (names, skipped) = items(ItemTable::Resources, &json).unwrap();
        assert_eq!(skipped, 0);
        let ace = names
            .get("/Lotus/Types/Gameplay/TauFornax/Resources/TauFornaxDogTagAce")
            .unwrap();
        assert_eq!(ace.name, "Fornax Alliance Ace Card");
        assert_eq!(ace.table, ItemTable::Resources);
    }

    #[test]
    fn a_table_keeps_its_items_slot_and_ignores_its_other_lists() {
        let extra = r#"{"uniqueName":"/Lotus/Weapons/Sentients/SentBryskoShotgun/SentBryskoShotgunPlayer","name":"Vondar","productCategory":"LongGuns"}"#;
        let json = table_json(ItemTable::Weapons, extra).replace(
            r#"]}"#,
            r#"],"ExportRailjackWeapons":[{"uniqueName":"/Lotus/Other","name":"Other"}]}"#,
        );
        let (names, _) = items(ItemTable::Weapons, &json).unwrap();
        let vondar = names
            .get("/Lotus/Weapons/Sentients/SentBryskoShotgun/SentBryskoShotgunPlayer")
            .unwrap();
        assert_eq!(vondar.product_category.as_deref(), Some("LongGuns"));
        assert!(names.get("/Lotus/Other").is_none());
        // The weapons file is not a mod table.
        assert!(matches!(
            items(ItemTable::Upgrades, &json),
            Err(ExportError::Format { .. })
        ));
    }

    #[test]
    fn merged_tables_keep_the_first_entry() {
        let shared = r#"{"uniqueName":"/Lotus/Types/Items/Shared","name":"From Resources"}"#;
        let (resources, _) = items(
            ItemTable::Resources,
            &table_json(ItemTable::Resources, shared),
        )
        .unwrap();
        let other = shared.replace("From Resources", "From Customs");
        let (customs, _) =
            items(ItemTable::Customs, &table_json(ItemTable::Customs, &other)).unwrap();
        let merged = ItemNames::merged([&resources, &customs]);
        assert_eq!(
            merged.get("/Lotus/Types/Items/Shared").unwrap().name,
            "From Resources"
        );
    }

    #[test]
    fn markup_is_removed_and_unusable_entries_are_skipped() {
        let extra = [
            r#"{"uniqueName":"/Lotus/Types/Items/Retro","name":"Kinemantik<RETRO_TM> Hockey  Table "}"#,
            r#"{"uniqueName":"/Lotus/Types/Items/Unnamed","name":""}"#,
            r#"{"uniqueName":"/Lotus/Types/Items/OnlyMarkup","name":"<ARCHWING>"}"#,
            r#"{"uniqueName":"/Lotus/../Escape","name":"Escape"}"#,
            r#"{"uniqueName":"/Lotus/Types/Items/Control","name":"Bad\u0007Name"}"#,
        ]
        .join(",");
        let table = ItemTable::Resources;
        let (names, skipped) = items(table, &table_json(table, &extra)).unwrap();
        assert_eq!(
            names.get("/Lotus/Types/Items/Retro").unwrap().name,
            "Kinemantik Hockey Table"
        );
        assert_eq!(skipped, 4);
        assert_eq!(names.len(), table.min_items() + 1);
    }

    #[test]
    fn a_cut_off_or_changed_item_table_is_refused() {
        let table = ItemTable::Resources;
        let short = r#"{"ExportResources":[{"uniqueName":"/Lotus/Types/Items/A","name":"A"}]}"#;
        assert!(matches!(
            items(table, short),
            Err(ExportError::Incomplete { .. })
        ));
        assert!(matches!(
            items(table, r#"{"Other":[]}"#),
            Err(ExportError::Format { .. })
        ));

        let json = table_json(table, "");
        let other = ContentHash::of(b"another file");
        assert!(matches!(
            parse_item_names(table, json.as_bytes(), &other),
            Err(ExportError::HashMismatch { .. })
        ));
    }

    fn recipes_json(extra: &str) -> String {
        let mut recipes: Vec<String> = (0..ItemTable::Recipes.min_items())
            .map(|i| {
                format!(
                    r#"{{"uniqueName":"/Lotus/Types/Recipes/Item{i}Blueprint","resultType":"/Lotus/Types/Items/Item{i}","num":1,"ingredients":[]}}"#
                )
            })
            .collect();
        if !extra.is_empty() {
            recipes.push(extra.to_string());
        }
        format!(r#"{{"ExportRecipes":[{}]}}"#, recipes.join(","))
    }

    #[test]
    fn blueprints_are_named_after_what_they_build() {
        let brysko = r#"{"uniqueName":"/Lotus/Powersuits/Brysko/Brysko","name":"Brysko"}"#;
        let (mut names, _) = items(
            ItemTable::Warframes,
            &table_json(ItemTable::Warframes, brysko),
        )
        .unwrap();
        let extra = [
            r#"{"uniqueName":"/Lotus/Types/Recipes/WarframeRecipes/Brysko/BryskoBlueprint","resultType":"/Lotus/Powersuits/Brysko/Brysko"}"#,
            r#"{"uniqueName":"/Lotus/Types/Recipes/Unknown/UnknownBlueprint","resultType":"/Lotus/Types/Items/NotNamed"}"#,
            r#"{"uniqueName":"/Lotus/../Escape","resultType":"/Lotus/Powersuits/Brysko/Brysko"}"#,
        ]
        .join(",");
        let json = recipes_json(&extra);
        let (results, skipped) =
            parse_blueprint_results(json.as_bytes(), &ContentHash::of(json.as_bytes())).unwrap();
        assert_eq!(skipped, 1);

        names.name_blueprints(&results);

        let blueprint = names
            .get("/Lotus/Types/Recipes/WarframeRecipes/Brysko/BryskoBlueprint")
            .unwrap();
        assert_eq!(blueprint.name, "Brysko Blueprint");
        assert_eq!(blueprint.table, ItemTable::Recipes);
        // The filler blueprints build items the table names too.
        assert_eq!(
            names
                .get("/Lotus/Types/Recipes/Item1Blueprint")
                .unwrap()
                .name,
            "Item 1 Blueprint"
        );
        assert!(names
            .get("/Lotus/Types/Recipes/Unknown/UnknownBlueprint")
            .is_none());
    }

    #[test]
    fn the_recipe_table_is_not_a_name_table() {
        let json = recipes_json("");
        assert!(matches!(
            items(ItemTable::Recipes, &json),
            Err(ExportError::Format { .. })
        ));
        let short = r#"{"ExportRecipes":[]}"#;
        assert!(matches!(
            parse_blueprint_results(short.as_bytes(), &ContentHash::of(short.as_bytes())),
            Err(ExportError::Incomplete { .. })
        ));
    }

    #[test]
    fn a_new_node_is_named_with_its_planet_in_title_case() {
        let extra = [
            r#"{"uniqueName":"TauNode104","name":"VOID CASCADE","systemName":"FORNAX"}"#,
            r#"{"uniqueName":"TauNode155","name":"Coral ","systemName":"Perita"}"#,
            r#"{"uniqueName":"Bad Node","name":"Bad","systemName":"Perita"}"#,
            r#"{"uniqueName":"TauNode999","name":"Nameless","systemName":""}"#,
        ]
        .join(",");
        let (names, skipped) = nodes(&regions_json(MIN_NODES, &extra)).unwrap();
        assert_eq!(names.get("TauNode104"), Some("Void Cascade (Fornax)"));
        assert_eq!(names.get("TauNode155"), Some("Coral (Perita)"));
        assert_eq!(names.get("SolNode1"), Some("Node 1 (Mercury)"));
        assert_eq!(skipped, 2);
    }

    #[test]
    fn a_cut_off_node_table_is_refused() {
        let short = regions_json(MIN_NODES - 1, "");
        assert!(matches!(nodes(&short), Err(ExportError::Incomplete { .. })));
    }

    #[test]
    fn names_with_lower_case_letters_keep_their_spelling() {
        assert_eq!(title_case_shouted("Mayhem"), "Mayhem");
        assert_eq!(title_case_shouted("SPY"), "Spy");
        assert_eq!(title_case_shouted("Manifold 90-BF"), "Manifold 90-BF");
    }
}
