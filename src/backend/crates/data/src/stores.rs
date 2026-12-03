//! The syndicate stores and dojo research labs with what the player owns of
//! each offer, without any I/O.

use std::collections::HashMap;

use hexdesk_catalogue::{Catalogue, RecipeComponent, SyndicateOffer, WfcdItem};
use serde::Serialize;

use crate::holdings::{offer_status, Holdings, OfferStatus};

/// The syndicates in the order the stores show them.
pub const SYNDICATE_ORDER: &[&str] = &[
    "Steel Meridian",
    "Arbiters of Hexis",
    "Cephalon Suda",
    "The Perrin Sequence",
    "Red Veil",
    "New Loka",
    "Ostron",
    "Solaris United",
    "Entrati",
    "Necraloid",
    "The Holdfasts",
    "Kahl's Garrison",
    "Cavia",
    "The Quills",
    "Vox Solaris",
    "Ventkids",
    "Cephalon Simaris",
    "Conclave",
    "Operational Supply",
];

/// Each dojo research lab and the names of what it offers, without the
/// " Blueprint" suffix.
pub const LABS: &[(&str, &[&str])] = &[
    (
        "Bio Lab",
        &[
            // Resources
            "Infested Catalyst",
            "Mutagen Mass",
            // Consumables
            "Squad Health Restore (Medium)",
            "Squad Health Restore (Large)",
            // Weapons / Companions
            "Acrid",
            "Bubonico",
            "Caustacyst",
            "Catabolyst",
            "Cerata",
            "Djinn",
            "Dual Ichor",
            "Dual Toxocyst",
            "Embolist",
            "Hema",
            "Mios",
            "Mutalist Quanta",
            "Paracyst",
            "Phage",
            "Pox",
            "Pupacyst",
            "Scoliac",
            "Synapse",
            "Torid",
        ],
    ),
    (
        "Chem Lab",
        &[
            // Resources
            "Detonite Injector",
            // Consumables
            "Squad Ammo Restore (Medium)",
            "Squad Ammo Restore (Large)",
            // Weapons
            "Ack & Brunt",
            "Argonak",
            "Buzlok",
            "Grinlok",
            "Grattler",
            "Ignis",
            "Ignis Wraith",
            "Javlok",
            "Jat Kittag",
            "Jat Kusar",
            "Kesheg",
            "Knux",
            "Kohmak",
            "Marelok",
            "Nukor",
            "Ogris",
            "Sydon",
            "Twin Krohkur",
        ],
    ),
    (
        "Energy Lab",
        &[
            // Resources
            "Fieldron",
            "Antiserum Injector",
            // Consumables
            "Squad Shield Restore (Medium)",
            "Squad Shield Restore (Large)",
            "Squad Energy Restore (Medium)",
            "Squad Energy Restore (Large)",
            // Weapons / Companions
            "Amprex",
            "Arca Plasmor",
            "Arca Scisco",
            "Battacor",
            "Convectrix",
            "Cycron",
            "Cyanex",
            "Dera",
            "Dual Cestra",
            "Falcor",
            "Ferrox",
            "Flux Rifle",
            "Glaxion",
            "Helios",
            "Komorex",
            "Kreska",
            "Lanka",
            "Lenz",
            "Ocucor",
            "Opticor",
            "Prova",
            "Quanta",
            "Serro",
            "Spectra",
            "Staticor",
            "Supra",
        ],
    ),
    (
        "Tenno Lab",
        &[
            // Misc / consumables
            "Air Support Charges",
            "Cipher",
            "Synthula",
            "Loc-Pin",
            "Gravimag",
            "Calcifin Stim",
            "Adrenal Stim",
            "Refract Stim",
            "Clotra Stim",
            // Segments
            "Kavat Incubator Upgrade Segment",
            "Landing Craft Foundry Segment",
            "Nutrio Incubator Upgrade Segment",
            // Weapons
            "Akstiletto",
            "Anku",
            "Attica",
            "Baza",
            "Cassowar",
            "Castanas",
            "Daikyu",
            "Dark Split-Sword",
            "Dual Raza",
            "Endura",
            "Fluctus",
            "Gazal Machete",
            "Guandao",
            "Gunsen",
            "Lacera",
            "Larkspur",
            "Masseter",
            "Nami Skyla",
            "Nikana",
            "Okina",
            "Pyrana",
            "Scourge",
            "Shaku",
            "Silva & Aegis",
            "Sybaris",
            "Talons",
            "Tenora",
            "Tonbo",
            "Veldt",
            "Velocitus",
            "Venato",
            "Venka",
            "Zakti",
            // Warframes + components
            "Banshee",
            "Banshee Chassis",
            "Banshee Neuroptics",
            "Banshee Systems",
            "Nezha",
            "Nezha Chassis",
            "Nezha Neuroptics",
            "Nezha Systems",
            "Volt",
            "Volt Chassis",
            "Volt Neuroptics",
            "Volt Systems",
            "Wukong",
            "Wukong Chassis",
            "Wukong Neuroptics",
            "Wukong Systems",
            "Zephyr",
            "Zephyr Chassis",
            "Zephyr Neuroptics",
            "Zephyr Systems",
            // Archwings + components
            "Amesha",
            "Amesha Harness",
            "Amesha Systems",
            "Amesha Wings",
            "Elytron",
            "Elytron Harness",
            "Elytron Systems",
            "Elytron Wings",
            "Itzal",
            "Itzal Harness",
            "Itzal Systems",
            "Itzal Wings",
        ],
    ),
    (
        "Orokin Lab",
        &[
            "Bleeding Dragon Key",
            "Decaying Dragon Key",
            "Extinguished Dragon Key",
            "Hobbled Dragon Key",
        ],
    ),
    (
        "Ventkids Bash Lab",
        &[
            // Yareli components (base blueprint from Waverider quest, not dojo)
            "Yareli Neuroptics",
            "Yareli Chassis",
            "Yareli Systems",
            // Ghoulsaw + components
            "Ghoulsaw",
            "Ghoulsaw Blade",
            "Ghoulsaw Chassis",
            "Ghoulsaw Engine",
            "Ghoulsaw Grip",
            // Emotes / cosmetics
            "Greedy Milk",
            "Hang Tenno",
            "Puppeteer",
            "Ostron Explorer",
            "Ostron Gatherer",
            "Ostron Relaxed",
            "Ostron Trader Woman",
            "Solaris Foreman",
            "Solaris Hazard Worker",
            "Solaris Rig Jockey",
        ],
    ),
    (
        "Dry Docks",
        &[
            // Railjack weapons (Mk I/II/III — WFCD uses lowercase roman numerals but lookup is case-insensitive)
            "Apoc Mk I",
            "Apoc Mk II",
            "Apoc Mk III",
            "Carcinnox Mk I",
            "Carcinnox Mk II",
            "Carcinnox Mk III",
            "Cryophon Mk I",
            "Cryophon Mk II",
            "Cryophon Mk III",
            "Galvarc Mk I",
            "Galvarc Mk II",
            "Galvarc Mk III",
            "Glazio Mk I",
            "Glazio Mk II",
            "Glazio Mk III",
            "Laith Mk I",
            "Laith Mk II",
            "Laith Mk III",
            "Milati Mk I",
            "Milati Mk II",
            "Milati Mk III",
            "Photor Mk I",
            "Photor Mk II",
            "Photor Mk III",
            "Pulsar Mk I",
            "Pulsar Mk II",
            "Pulsar Mk III",
            "Talyn Mk I",
            "Talyn Mk II",
            "Talyn Mk III",
            "Tycho Seeker Mk I",
            "Tycho Seeker Mk II",
            "Tycho Seeker Mk III",
            "Vort Mk I",
            "Vort Mk II",
            "Vort Mk III",
            // Railjack components
            "Engines Mk I",
            "Engines Mk II",
            "Engines Mk III",
            "Plating Mk I",
            "Plating Mk II",
            "Plating Mk III",
            "Reactor Mk I",
            "Reactor Mk II",
            "Reactor Mk III",
            "Shield Array Mk I",
            "Shield Array Mk II",
            "Shield Array Mk III",
        ],
    ),
    (
        "Dagath's Hollow",
        &[
            // Dagath warframe + components
            "Dagath",
            "Dagath Chassis",
            "Dagath Neuroptics",
            "Dagath Systems",
            // Dorrclave weapon + components (components are raw blueprints in WFCD)
            "Dorrclave",
            "Dorrclave Blade",
            "Dorrclave Hilt",
            "Dorrclave Hook",
            "Dorrclave String",
        ],
    ),
];

/// One item a store offers, with what the player owns of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoreItem {
    pub unique_name: String,
    pub name: String,
    pub category: String,
    pub tier: String,
    pub ducats: Option<u32>,
    /// Quantity of the item or blueprint itself.
    pub owned: u32,
    /// For a blueprint: the unique name of what it builds, or of the item
    /// that part is built into.
    pub result_unique: Option<String>,
    /// For a blueprint: the quantity of `result_unique`.
    pub result_owned: u32,
    /// Whether the player has it.
    pub status: OfferStatus,
}

/// A syndicate store or a dojo research lab with its items.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Store {
    pub name: String,
    pub items: Vec<StoreItem>,
    /// Items with [`OfferStatus::Complete`].
    pub complete: u32,
    /// Every item of the store.
    pub total: u32,
}

/// Every syndicate store: the known syndicates in [`SYNDICATE_ORDER`], then
/// any other syndicate the catalogue lists.
pub fn syndicate_stores(catalogue: &Catalogue, holdings: &Holdings) -> Vec<Store> {
    syndicates(&catalogue.syndicate_catalog, holdings)
}

/// Every dojo research lab in [`LABS`]. Each listed name is looked up in the
/// catalogue: with a "<name> Blueprint" entry the blueprint is tracked and the
/// built item is its result, otherwise the built item itself. Names the
/// catalogue does not have are left out.
pub fn research_lab_stores(catalogue: &Catalogue, holdings: &Holdings) -> Vec<Store> {
    labs(&catalogue.items, &catalogue.recipes, holdings)
}

fn syndicates(catalog: &HashMap<String, Vec<SyndicateOffer>>, holdings: &Holdings) -> Vec<Store> {
    let store = |name: &str, offers: &[SyndicateOffer]| Store {
        name: name.to_string(),
        items: offers
            .iter()
            .map(|offer| StoreItem {
                unique_name: offer.unique_name.clone(),
                name: offer.name.clone(),
                category: offer.category.clone(),
                tier: offer.tier.clone(),
                ducats: offer.ducats,
                owned: count(holdings, &offer.unique_name),
                result_unique: offer.result_unique.clone(),
                result_owned: offer
                    .result_unique
                    .as_deref()
                    .map_or(0, |result| count(holdings, result)),
                status: OfferStatus::None,
            })
            .collect(),
        complete: 0,
        total: 0,
    };
    let mut stores: Vec<Store> = SYNDICATE_ORDER
        .iter()
        .filter_map(|&name| catalog.get(name).map(|offers| store(name, offers)))
        .collect();
    for (name, offers) in catalog {
        if !SYNDICATE_ORDER.contains(&name.as_str()) {
            stores.push(store(name, offers));
        }
    }
    with_status(stores, holdings)
}

fn labs(
    items: &[WfcdItem],
    recipes: &HashMap<String, Vec<RecipeComponent>>,
    holdings: &Holdings,
) -> Vec<Store> {
    // Each recipe ingredient and the item it is built into.
    let parent_of: HashMap<&str, &str> = recipes
        .iter()
        .flat_map(|(parent, components)| {
            components
                .iter()
                .map(move |component| (component.unique_name.as_str(), parent.as_str()))
        })
        .collect();
    let by_name: HashMap<String, &WfcdItem> = items
        .iter()
        .map(|item| (item.name.to_lowercase(), item))
        .collect();

    let stores = LABS
        .iter()
        .map(|(lab, names)| {
            let mut lab_items: Vec<StoreItem> = names
                .iter()
                .filter_map(|&name| lab_item(name, &by_name, holdings))
                .collect();
            link_consumed_parts(&mut lab_items, &parent_of, holdings);
            lab_items.sort_by(|a, b| a.tier.cmp(&b.tier).then(a.name.cmp(&b.name)));
            Store {
                name: lab.to_string(),
                items: lab_items,
                complete: 0,
                total: 0,
            }
        })
        .collect();
    with_status(stores, holdings)
}

/// The lab entry for `name`: its blueprint paired with the built item when
/// the catalogue has a blueprint, otherwise the built item alone.
fn lab_item(
    name: &str,
    by_name: &HashMap<String, &WfcdItem>,
    holdings: &Holdings,
) -> Option<StoreItem> {
    let built = by_name.get(&name.to_lowercase()).copied();
    let blueprint = by_name
        .get(&format!("{} blueprint", name.to_lowercase()))
        .copied();
    let (tracked, result) = match (blueprint, built) {
        (Some(blueprint), built) => (blueprint, built),
        (None, Some(built)) => (built, None),
        (None, None) => return None,
    };
    // A blueprint takes the category and image of what it builds.
    let shown = result.unwrap_or(tracked);
    Some(StoreItem {
        unique_name: tracked.unique_name.clone(),
        name: name.to_string(),
        category: shown.category.clone(),
        tier: shown.category.clone(),
        ducats: None,
        owned: count(holdings, &tracked.unique_name),
        result_unique: result.map(|item| item.unique_name.clone()),
        result_owned: result.map_or(0, |item| count(holdings, &item.unique_name)),
        status: OfferStatus::None,
    })
}

/// Parts are used up when their item is built, so an owned item would show
/// its parts as missing. Points each part at the item it is built into: by
/// recipe where the catalogue has one, otherwise by name prefix within the
/// lab ("Dorrclave Blade" belongs to "Dorrclave"). The result is set even
/// while its count is 0, so the frontend's live inventory decides once a
/// scan has run.
fn link_consumed_parts(
    items: &mut [StoreItem],
    parent_of: &HashMap<&str, &str>,
    holdings: &Holdings,
) {
    let result_by_name: HashMap<String, String> = items
        .iter()
        .filter_map(|item| {
            item.result_unique
                .as_ref()
                .map(|result| (item.name.clone(), result.clone()))
        })
        .collect();

    for item in items.iter_mut().filter(|item| item.result_owned == 0) {
        let point_at = |item: &mut StoreItem, parent: &str| {
            item.result_unique = Some(parent.to_string());
            let owned = count(holdings, parent);
            if owned > 0 {
                item.result_owned = owned;
            }
        };
        match item.result_unique.clone() {
            // Only warframe and archwing parts: a weapon that is an
            // ingredient of another weapon (Kohmak in Twin Kohmak) is not
            // used up.
            Some(built) if item.tier == "Parts" => {
                if let Some(parent) = parent_of.get(built.as_str()) {
                    point_at(item, parent);
                }
            }
            Some(_) => {}
            None => {
                if let Some(parent) = parent_of.get(item.unique_name.as_str()) {
                    point_at(item, parent);
                } else if let Some(result) = result_by_name.iter().find_map(|(owner, result)| {
                    item.name
                        .strip_prefix(owner.as_str())
                        .is_some_and(|rest| rest.starts_with(' '))
                        .then_some(result)
                }) {
                    // The count stays 0: the status reads the result's own count.
                    item.result_unique = Some(result.clone());
                }
            }
        }
    }
}

/// The owned count of `unique_name`, as the stores show it.
fn count(holdings: &Holdings, unique_name: &str) -> u32 {
    holdings.quantity(unique_name) as u32
}

/// The stores with each item's status from what the player owns.
/// Fills in each item's status and each store's progress.
fn with_status(mut stores: Vec<Store>, holdings: &Holdings) -> Vec<Store> {
    for store in &mut stores {
        for item in &mut store.items {
            item.status = offer_status(
                holdings,
                &item.unique_name,
                item.result_unique.as_deref(),
                i64::from(item.result_owned),
            );
        }
        store.complete = store
            .items
            .iter()
            .filter(|item| item.status == OfferStatus::Complete)
            .count() as u32;
        store.total = store.items.len() as u32;
    }
    stores
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, unique_name: &str, category: &str) -> WfcdItem {
        WfcdItem {
            name: name.to_string(),
            unique_name: unique_name.to_string(),
            category: category.to_string(),
            item_type: String::new(),
            product_category: String::new(),
            image_name: None,
            vaulted: None,
            ducats: None,
            mastery_req: None,
            omega_attenuation: None,
            fusion_limit: None,
            max_level_cap: None,
            tradable: None,
            masterable: None,
        }
    }

    fn component(unique_name: &str) -> RecipeComponent {
        RecipeComponent {
            unique_name: unique_name.to_string(),
            name: String::new(),
            count: 1,
            result_count: 1,
            components: Vec::new(),
        }
    }

    fn holdings(counts: &[(&str, i64)]) -> Holdings {
        Holdings {
            quantities: counts
                .iter()
                .map(|(path, n)| (path.to_string(), *n))
                .collect(),
            ..Holdings::default()
        }
    }

    fn lab<'a>(stores: &'a [Store], name: &str) -> &'a Store {
        stores.iter().find(|store| store.name == name).unwrap()
    }

    fn entry<'a>(store: &'a Store, name: &str) -> &'a StoreItem {
        store.items.iter().find(|item| item.name == name).unwrap()
    }

    #[test]
    fn known_syndicates_come_first_in_their_order() {
        let offer = |unique_name: &str| SyndicateOffer {
            unique_name: unique_name.to_string(),
            name: unique_name.to_string(),
            category: "Mods".to_string(),
            image_name: None,
            tier: "Rank 1".to_string(),
            ducats: None,
            result_unique: None,
        };
        let catalog = HashMap::from([
            ("A New Syndicate".to_string(), vec![offer("/New")]),
            ("Red Veil".to_string(), vec![offer("/Veil")]),
            ("Steel Meridian".to_string(), vec![offer("/Steel")]),
        ]);

        let stores = syndicates(&catalog, &holdings(&[("/Veil", 2)]));

        let names: Vec<&str> = stores.iter().map(|store| store.name.as_str()).collect();
        assert_eq!(names, ["Steel Meridian", "Red Veil", "A New Syndicate"]);
        let veil = &stores[1].items[0];
        assert_eq!(veil.owned, 2);
        assert_eq!(veil.status, OfferStatus::Complete);
        assert_eq!((stores[1].complete, stores[1].total), (1, 1));
        assert_eq!((stores[0].complete, stores[0].total), (0, 1));
    }

    #[test]
    fn a_lab_tracks_the_blueprint_with_the_built_item_as_its_result() {
        let items = [
            item("Dera Blueprint", "/Dera/Blueprint", "Misc"),
            item("Dera", "/Dera", "Primary"),
        ];

        let stores = labs(
            &items,
            &HashMap::new(),
            &holdings(&[("/Dera/Blueprint", 1)]),
        );

        let dera = entry(lab(&stores, "Energy Lab"), "Dera");
        assert_eq!(dera.unique_name, "/Dera/Blueprint");
        assert_eq!(dera.category, "Primary");
        assert_eq!(dera.result_unique.as_deref(), Some("/Dera"));
        assert_eq!(dera.status, OfferStatus::Blueprint);
    }

    #[test]
    fn a_built_warframe_completes_its_used_up_parts() {
        let items = [
            item("Volt Chassis Blueprint", "/Volt/ChassisBlueprint", "Misc"),
            item("Volt Chassis", "/Volt/Chassis", "Parts"),
        ];
        let recipes = HashMap::from([("/Volt".to_string(), vec![component("/Volt/Chassis")])]);

        let stores = labs(&items, &recipes, &holdings(&[("/Volt", 1)]));

        let chassis = entry(lab(&stores, "Tenno Lab"), "Volt Chassis");
        assert_eq!(chassis.result_unique.as_deref(), Some("/Volt"));
        assert_eq!(chassis.result_owned, 1);
        assert_eq!(chassis.status, OfferStatus::Complete);
    }

    #[test]
    fn a_weapon_built_into_another_weapon_is_not_used_up() {
        let items = [
            item("Kohmak Blueprint", "/Kohmak/Blueprint", "Misc"),
            item("Kohmak", "/Kohmak", "Secondary"),
        ];
        let recipes = HashMap::from([("/TwinKohmak".to_string(), vec![component("/Kohmak")])]);

        let stores = labs(&items, &recipes, &holdings(&[("/TwinKohmak", 1)]));

        let kohmak = entry(lab(&stores, "Chem Lab"), "Kohmak");
        assert_eq!(kohmak.result_unique.as_deref(), Some("/Kohmak"));
        assert_eq!(kohmak.status, OfferStatus::None);
    }

    #[test]
    fn a_part_without_a_recipe_belongs_to_the_item_its_name_starts_with() {
        let items = [
            item("Dorrclave Blueprint", "/Dorrclave/Blueprint", "Misc"),
            item("Dorrclave", "/Dorrclave", "Melee"),
            item("Dorrclave Blade", "/Dorrclave/Blade", "Misc"),
        ];

        let stores = labs(&items, &HashMap::new(), &holdings(&[]));

        let blade = entry(lab(&stores, "Dagath's Hollow"), "Dorrclave Blade");
        assert_eq!(blade.result_unique.as_deref(), Some("/Dorrclave"));
        assert_eq!(blade.result_owned, 0);
    }

    #[test]
    fn names_missing_from_the_catalogue_are_left_out() {
        let stores = labs(&[], &HashMap::new(), &holdings(&[]));

        assert_eq!(stores.len(), LABS.len());
        assert!(stores.iter().all(|store| store.items.is_empty()));
    }
}
