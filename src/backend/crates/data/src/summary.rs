//! Every listed item with what the player owns of it, for the lists.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use hexdesk_catalogue::rules::{is_riven, is_veiled_riven, mastery_cap};
use hexdesk_catalogue::{CatalogItem, SyndicateOffer};
use hexdesk_items::CardMeta;
use serde::Serialize;

use crate::{Copies, Holdings};

/// One item of a list: the catalogue's facts and what the player owns.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemSummary {
    #[serde(flatten)]
    pub item: CatalogItem,
    /// Copies owned; 0 for a subsumed warframe.
    pub owned: i64,
    /// Item rank reached for mastery.
    pub mastery: u32,
    pub subsumed: bool,
    /// Copies by rank, for a mod, arcane or riven that is owned.
    pub copies: Option<Copies>,
    /// The warframe.market slug; `None` when the market does not list it.
    pub market_slug: Option<String>,
    /// A prime item or part: its name says so, or it has a vault status.
    pub prime: bool,
    /// Players can trade it: as the corrections say, else when the market
    /// lists it, it has a ducat value, or it is a mod or arcane.
    pub tradeable: bool,
    /// Reached its mastery cap: levelling it further gives no mastery.
    pub mastered: bool,
    /// Done for the collection: mastered for a masterable item, owned for the
    /// rest.
    pub collected: bool,
    /// Syndicate stores that sell the item or its blueprint, sorted by name.
    pub syndicates: Vec<String>,
    /// Relics that drop the item, sorted by name.
    pub relics: Vec<String>,
    /// How Mods & Arcanes files and filters a mod or arcane; `None` for
    /// other items and until [`with_mod_info`] runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mod_info: Option<ModInfo>,
    /// The current market price in platinum; `None` without a price and
    /// until [`with_prices`] runs.
    pub plat: Option<u32>,
    /// Ducats per platinum, for the Items tab's ratio sort; `None` unless
    /// both are known and above zero.
    pub ducats_per_plat: Option<f64>,
}

/// How Mods & Arcanes files and filters one mod or arcane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModInfo {
    /// Every navigator entry it is in: "all", its kind, its type, and
    /// "mod-exilus" where it fits.
    pub groups: Vec<&'static str>,
    /// Fits an exilus slot. WFCD calls that "utility"; its own exilus flag
    /// covers warframe mods only.
    pub exilus: bool,
    /// Owned, with no copy at the max rank yet. False when the max rank is
    /// unknown.
    pub incomplete: bool,
    /// A veiled riven placeholder: the catalogue names it like the unveiled
    /// riven of the same type.
    pub veiled_riven: bool,
}

/// The summary of every item in `list`. `slugs` holds the market slug of
/// each item the market lists, by unique name.
pub fn item_summaries(
    list: Vec<CatalogItem>,
    holdings: &Holdings,
    slugs: &HashMap<String, String>,
) -> Vec<ItemSummary> {
    list.into_iter()
        .map(|item| summarize(item, holdings, slugs))
        .collect()
}

/// The summary of one item.
pub fn summarize(
    item: CatalogItem,
    holdings: &Holdings,
    slugs: &HashMap<String, String>,
) -> ItemSummary {
    let id = item.unique_name.as_str();
    let subsumed = holdings.subsumed.contains(id);
    let market_slug = slugs.get(id).cloned();
    let prime = item.name.contains("Prime") || item.vaulted.is_some();
    let tradeable = item.tradeable_wfm.unwrap_or(
        market_slug.is_some()
            || item.ducats.unwrap_or(0) > 0
            || matches!(item.category.as_str(), "Mods" | "Arcanes"),
    );
    let owned = if subsumed { 0 } else { holdings.owned(id) };
    let mastery = holdings.mastery.get(id).copied().unwrap_or(0);
    let mastered =
        mastery_cap(&item.category, item.max_level_cap).is_some_and(|cap| mastery >= cap);
    ItemSummary {
        owned,
        mastery,
        subsumed,
        copies: holdings.mods.get(id).filter(|c| c.total > 0).cloned(),
        market_slug,
        prime,
        tradeable,
        mastered,
        collected: if item.masterable == Some(true) {
            mastered
        } else {
            owned > 0
        },
        syndicates: Vec::new(),
        relics: Vec::new(),
        mod_info: None,
        plat: None,
        ducats_per_plat: None,
        item,
    }
}

/// Fills in where each item is sold and which relics drop it.
pub fn with_sources(
    items: &mut [ItemSummary],
    syndicate_catalog: &HashMap<String, Vec<SyndicateOffer>>,
    relic_drops: &HashMap<String, Vec<String>>,
) {
    let mut stores_by_item: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for (store, offers) in syndicate_catalog {
        for offer in offers {
            stores_by_item
                .entry(offer.unique_name.as_str())
                .or_default()
                .insert(store.as_str());
            if let Some(result) = offer.result_unique.as_deref() {
                stores_by_item
                    .entry(result)
                    .or_default()
                    .insert(store.as_str());
            }
        }
    }
    for summary in items {
        let id = summary.item.unique_name.as_str();
        summary.syndicates = stores_by_item
            .get(id)
            .into_iter()
            .flat_map(|stores| stores.iter().map(|store| (*store).to_string()))
            .collect();
        summary.relics = relic_drops.get(id).cloned().unwrap_or_default();
        summary.relics.sort();
        summary.relics.dedup();
    }
}

/// The inventory list: several items can share a display name (a companion
/// and the resource it is caught as, skin variants). Every one you own is
/// listed, and of a name you own none of, only the first. The catalogue's
/// item named only "Blueprint" is not a real item and is left out.
pub fn listed(items: Vec<ItemSummary>) -> Vec<ItemSummary> {
    let owned_names: HashSet<String> = items
        .iter()
        .filter(|item| item.owned > 0)
        .map(|item| item.item.name.to_lowercase())
        .collect();
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter(|item| item.item.name != "Blueprint")
        .filter(|item| {
            let name = item.item.name.to_lowercase();
            if owned_names.contains(&name) {
                return item.owned > 0;
            }
            seen.insert(name)
        })
        .collect()
}

/// Owned and total listed items per category, and the ranks owned mods have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InventoryCounts {
    /// Listed items owned per category; `all` counts every listed item.
    pub owned: BTreeMap<String, u32>,
    /// Listed items per category; `all` counts every listed item.
    pub total: BTreeMap<String, u32>,
    /// Ranks above 0 that an owned mod has, low to high.
    pub ranks: Vec<u8>,
}

/// The counts of [`listed`] items: what the Items and Mods tabs show.
pub fn inventory_counts(items: &[ItemSummary]) -> InventoryCounts {
    let mut owned: BTreeMap<String, u32> = BTreeMap::from([("all".to_string(), 0)]);
    let mut total: BTreeMap<String, u32> = BTreeMap::from([("all".to_string(), 0)]);
    let mut ranks = BTreeSet::new();
    for item in items {
        let category = item.item.category.clone();
        *total.entry(category.clone()).or_insert(0) += 1;
        *total.get_mut("all").expect("all is set") += 1;
        if item.owned > 0 {
            *owned.entry(category).or_insert(0) += 1;
            *owned.get_mut("all").expect("all is set") += 1;
        }
        for (rank, count) in item.copies.iter().flat_map(|c| &c.by_rank) {
            if *rank > 0 && *count > 0 {
                ranks.insert(*rank);
            }
        }
    }
    InventoryCounts {
        owned,
        total,
        ranks: ranks.into_iter().collect(),
    }
}

/// Owned and total items per Mods & Arcanes navigator entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModGroupCounts {
    /// Owned items per group id; absent when the group has no items.
    pub owned: BTreeMap<String, u32>,
    /// Items per group id; absent when the group has no items.
    pub total: BTreeMap<String, u32>,
}

/// WFCD's mod and arcane types to the navigator's group ids.
const MOD_TYPE_GROUP: &[(&str, &str)] = &[
    ("Warframe Mod", "mod-warframe"),
    ("Primary Mod", "mod-primary"),
    ("Shotgun Mod", "mod-primary"),
    ("Secondary Mod", "mod-secondary"),
    ("Melee Mod", "mod-melee"),
    ("Stance Mod", "mod-stance"),
    ("Companion Mod", "mod-companion"),
    ("Archwing Mod", "mod-archwing"),
    ("Arch-Gun Mod", "mod-archgun"),
    ("Arch-Melee Mod", "mod-archmelee"),
    ("Necramech Mod", "mod-necramech"),
    ("Parazon Mod", "mod-parazon"),
    ("K-Drive Mod", "mod-kdrive"),
    ("Plexus Mod", "mod-railjack"),
    ("Railjack Mod", "mod-railjack"),
    ("Warframe Arcane", "arcane-warframe"),
    ("Primary Arcane", "arcane-weapon"),
    ("Secondary Arcane", "arcane-weapon"),
    ("Melee Arcane", "arcane-weapon"),
    ("Shotgun Arcane", "arcane-weapon"),
    ("Bow Arcane", "arcane-weapon"),
    ("Zaw Arcane", "arcane-weapon"),
    ("Kitgun Arcane", "arcane-weapon"),
    ("Operator Arcane", "arcane-operator"),
    ("Amp Arcane", "arcane-operator"),
];

/// The navigator entry of a mod or arcane's type; an unknown type is "Other"
/// of its kind. Auras are warframe mods in WFCD but keep their own entry.
fn mod_group(category: &str, unique_name: &str, meta: Option<&CardMeta>) -> &'static str {
    if is_riven(unique_name) {
        return "mod-riven";
    }
    if unique_name.contains("/Upgrades/Mods/Aura/") {
        return "mod-aura";
    }
    if let Some(meta) = meta {
        if let Some((_, group)) = MOD_TYPE_GROUP
            .iter()
            .find(|(name, _)| *name == meta.type_name.as_str())
        {
            return group;
        }
    }
    if category == "Arcanes" {
        "arcane-other"
    } else {
        "mod-other"
    }
}

/// Fits an exilus slot: a mod WFCD marks as utility or exilus.
fn is_exilus(category: &str, meta: Option<&CardMeta>) -> bool {
    category == "Mods" && matches!(meta, Some(m) if m.utility || m.exilus)
}

/// Every navigator entry an item is in: "all", its kind, its type, and Exilus
/// where it fits.
fn mod_groups(item: &CatalogItem, meta: Option<&CardMeta>) -> Vec<&'static str> {
    let mut groups = vec![
        "all",
        if item.category == "Arcanes" {
            "arcanes"
        } else {
            "mods"
        },
        mod_group(&item.category, &item.unique_name, meta),
    ];
    if is_exilus(&item.category, meta) {
        groups.push("mod-exilus");
    }
    groups
}

/// Owned, with no copy at `max_rank` yet; false when the max rank is 0, as
/// it is for an item without card facts.
fn is_incomplete(copies: Option<&Copies>, max_rank: u32) -> bool {
    if max_rank == 0 {
        return false;
    }
    let mut ranks = copies
        .into_iter()
        .flat_map(|c| &c.by_rank)
        .filter(|(_, count)| **count > 0)
        .map(|(rank, _)| u32::from(*rank))
        .peekable();
    ranks.peek().is_some() && ranks.all(|rank| rank < max_rank)
}

/// Fills in [`ItemSummary::plat`] and [`ItemSummary::ducats_per_plat`] from
/// the current prices by unique name.
pub fn with_prices(items: &mut [ItemSummary], prices: &HashMap<String, u32>) {
    for summary in items {
        summary.plat = prices.get(&summary.item.unique_name).copied();
        summary.ducats_per_plat = ducats_per_plat(summary.item.ducats, summary.plat);
    }
}

/// Ducats per platinum; `None` unless both are known and above zero.
pub fn ducats_per_plat(ducats: Option<u32>, plat: Option<u32>) -> Option<f64> {
    match (ducats, plat) {
        (Some(ducats), Some(plat)) if ducats > 0 && plat > 0 => {
            Some(f64::from(ducats) / f64::from(plat))
        }
        _ => None,
    }
}

/// Fills in [`ItemSummary::mod_info`] for every mod and arcane, from its card
/// facts in `meta`.
pub fn with_mod_info(items: &mut [ItemSummary], meta: &HashMap<String, CardMeta>) {
    for summary in items {
        if !matches!(summary.item.category.as_str(), "Mods" | "Arcanes") {
            continue;
        }
        let meta = meta.get(&summary.item.unique_name);
        summary.mod_info = Some(ModInfo {
            groups: mod_groups(&summary.item, meta),
            exilus: is_exilus(&summary.item.category, meta),
            incomplete: is_incomplete(summary.copies.as_ref(), meta.map_or(0, |m| m.max_rank)),
            veiled_riven: is_veiled_riven(&summary.item.unique_name),
        });
    }
}

/// Owned and total items per Mods & Arcanes navigator entry, from the groups
/// [`with_mod_info`] filled in. The Rivens entry here counts the catalogue's
/// riven items; the app shows the owned rivens' count from
/// `hexdesk_rivens::OwnedRivens` instead.
pub fn mod_group_counts(items: &[ItemSummary]) -> ModGroupCounts {
    let mut owned = BTreeMap::new();
    let mut total = BTreeMap::new();
    for item in items {
        let Some(info) = &item.mod_info else {
            continue;
        };
        for group in &info.groups {
            *total.entry((*group).to_string()).or_insert(0u32) += 1;
            if item.owned > 0 {
                *owned.entry((*group).to_string()).or_insert(0u32) += 1;
            }
        }
    }
    ModGroupCounts { owned, total }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, category: &str) -> CatalogItem {
        CatalogItem {
            unique_name: format!("/{name}"),
            name: name.to_string(),
            category: category.to_string(),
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

    fn summary_of(item: CatalogItem, slug: bool) -> ItemSummary {
        let slugs = if slug {
            HashMap::from([(item.unique_name.clone(), "slug".to_string())])
        } else {
            HashMap::new()
        };
        summarize(item, &Holdings::default(), &slugs)
    }

    #[test]
    fn prices_and_ducats_per_plat_come_from_the_current_prices() {
        assert_eq!(ducats_per_plat(Some(45), Some(4)), Some(11.25));
        assert_eq!(ducats_per_plat(Some(45), None), None);
        assert_eq!(ducats_per_plat(None, Some(4)), None);
        assert_eq!(ducats_per_plat(Some(45), Some(0)), None);
        assert_eq!(ducats_per_plat(Some(0), Some(4)), None);

        let mut part = item("Ash Prime Systems", "Parts");
        part.ducats = Some(100);
        let mut items = vec![
            summary_of(part, true),
            summary_of(item("Ferrite", "Resources"), false),
        ];
        let prices = HashMap::from([("/Ash Prime Systems".to_string(), 20)]);
        with_prices(&mut items, &prices);
        assert_eq!(
            (items[0].plat, items[0].ducats_per_plat),
            (Some(20), Some(5.0))
        );
        assert_eq!((items[1].plat, items[1].ducats_per_plat), (None, None));
    }

    #[test]
    fn prime_items_are_named_or_vaulted() {
        assert!(summary_of(item("Lex Prime", "Secondary"), false).prime);
        let mut vaulted = item("Odd Part", "Misc");
        vaulted.vaulted = Some(false);
        assert!(summary_of(vaulted, false).prime);
        assert!(!summary_of(item("Lex", "Secondary"), false).prime);
    }

    #[test]
    fn sources_include_blueprint_stores_and_relic_drops() {
        let mut items = vec![
            summary_of(item("Blueprint", "Blueprints"), false),
            summary_of(item("Result", "Primary"), false),
        ];
        let offer = SyndicateOffer {
            unique_name: "/Blueprint".to_string(),
            name: "Blueprint".to_string(),
            category: "Blueprints".to_string(),
            image_name: None,
            tier: "Brave".to_string(),
            ducats: None,
            result_unique: Some("/Result".to_string()),
            standing: Some(5_000),
            credits: None,
            rank_number: None,
            quantity: 1,
        };
        with_sources(
            &mut items,
            &HashMap::from([
                ("Steel Meridian".to_string(), vec![offer.clone()]),
                ("Arbiters of Hexis".to_string(), vec![offer]),
            ]),
            &HashMap::from([(
                "/Blueprint".to_string(),
                vec!["Lith A1".to_string(), "Lith A1".to_string()],
            )]),
        );
        assert_eq!(items[0].syndicates, ["Arbiters of Hexis", "Steel Meridian"]);
        assert_eq!(items[0].relics, ["Lith A1"]);
        assert_eq!(items[1].syndicates, ["Arbiters of Hexis", "Steel Meridian"]);
    }

    #[test]
    fn mastery_and_collection_follow_the_cap_and_ownership() {
        let mut frame = item("Ash", "Warframes");
        frame.masterable = Some(true);
        let id = frame.unique_name.clone();
        let mut holdings = Holdings::default();
        holdings.mastery.insert(id.clone(), 30);
        let summary = summarize(frame.clone(), &holdings, &HashMap::new());
        assert!(summary.mastered, "a warframe is mastered at 30");
        assert!(
            summary.collected,
            "a masterable item is collected once mastered, even with none owned"
        );

        holdings.mastery.insert(id, 29);
        let summary = summarize(frame, &holdings, &HashMap::new());
        assert!(!summary.mastered);
        assert!(!summary.collected);

        let mut lich = item("Kuva Bramma", "Primary");
        lich.masterable = Some(true);
        lich.max_level_cap = Some(40);
        let lich_id = lich.unique_name.clone();
        holdings.mastery.insert(lich_id.clone(), 30);
        assert!(
            !summarize(lich.clone(), &holdings, &HashMap::new()).mastered,
            "a 40 cap is not mastered at 30"
        );
        holdings.mastery.insert(lich_id, 40);
        assert!(summarize(lich, &holdings, &HashMap::new()).mastered);

        let mut resource = item("Ferrite", "Resources");
        resource.masterable = Some(false);
        let resource_id = resource.unique_name.clone();
        assert!(!summarize(resource.clone(), &Holdings::default(), &HashMap::new()).collected);
        holdings.quantities.insert(resource_id, 5);
        let summary = summarize(resource, &holdings, &HashMap::new());
        assert!(!summary.mastered, "a resource has no mastery cap");
        assert!(summary.collected, "anything else is collected when owned");
    }

    #[test]
    fn tradeable_follows_the_corrections_then_the_market() {
        assert!(summary_of(item("Lex Prime Set", "Sets"), true).tradeable);
        assert!(summary_of(item("Serration", "Mods"), false).tradeable);
        let mut part = item("Lex Prime Barrel", "Misc");
        part.ducats = Some(45);
        assert!(summary_of(part, false).tradeable);
        assert!(!summary_of(item("Ferrite", "Resources"), false).tradeable);
        let mut corrected = item("Serration", "Mods");
        corrected.tradeable_wfm = Some(false);
        assert!(!summary_of(corrected, true).tradeable);
    }

    fn named(unique_name: &str, name: &str, category: &str) -> CatalogItem {
        let mut item = item(name, category);
        item.unique_name = unique_name.to_string();
        item
    }

    #[test]
    fn listed_keeps_every_owned_duplicate_and_one_unowned() {
        let pet = named("/pet", "Crescent Vulpaphyla", "Companions");
        let resource = named("/res", "Crescent Vulpaphyla", "Resources");
        let arcane = named("/a1", "Arcane Steadfast", "Arcanes");
        let other_arcane = named("/a2", "Arcane Steadfast", "Arcanes");
        let holdings = Holdings {
            quantities: HashMap::from([(resource.unique_name.clone(), 2)]),
            ..Holdings::default()
        };
        let blueprint = named("/bp", "Blueprint", "Blueprints");
        let items: Vec<ItemSummary> = [pet, resource, arcane, other_arcane, blueprint]
            .into_iter()
            .map(|item| summarize(item, &holdings, &HashMap::new()))
            .collect();

        let listed = listed(items);
        let ids: Vec<&str> = listed
            .iter()
            .map(|item| item.item.unique_name.as_str())
            .collect();
        assert_eq!(ids, ["/res", "/a1"], "the generic Blueprint is left out");
    }

    #[test]
    fn inventory_counts_count_listed_items_and_owned_ranks() {
        let ferrite = named("/ferrite", "Ferrite", "Resources");
        let serration = named("/serration", "Serration", "Mods");
        let holdings = Holdings {
            quantities: HashMap::from([
                (ferrite.unique_name.clone(), 900),
                (serration.unique_name.clone(), 3),
            ]),
            mods: HashMap::from([(
                serration.unique_name.clone(),
                Copies {
                    total: 3,
                    by_rank: BTreeMap::from([(0, 1), (10, 2)]),
                },
            )]),
            ..Holdings::default()
        };
        let items: Vec<ItemSummary> = [ferrite, serration]
            .into_iter()
            .map(|item| summarize(item, &holdings, &HashMap::new()))
            .collect();

        let counts = inventory_counts(&items);
        assert_eq!(counts.total["all"], 2);
        assert_eq!(counts.total["Resources"], 1);
        assert_eq!(counts.total["Mods"], 1);
        assert_eq!(counts.owned["all"], 2);
        assert_eq!(counts.owned["Resources"], 1);
        assert_eq!(counts.owned["Mods"], 1);
        assert_eq!(counts.ranks, [10], "rank 0 is not offered as a filter");
        assert_eq!(inventory_counts(&[]).total["all"], 0);
    }

    #[test]
    fn mod_group_counts_group_mods_arcanes_and_exilus() {
        let warframe = named("/wf", "Vitality", "Mods");
        let primary = named("/primary", "Serration", "Mods");
        let aura = named(
            "/Lotus/Upgrades/Mods/Aura/GrowingPower",
            "Growing Power",
            "Mods",
        );
        let exilus = named("/exilus", "Handspring", "Mods");
        let arcane = named("/arcane", "Arcane Energize", "Arcanes");
        let riven = named(
            "/Lotus/Upgrades/Mods/Randomized/RawRifleRandomMod",
            "Rifle Riven Mod",
            "Mods",
        );
        let resource = named("/ferrite", "Ferrite", "Resources");
        let holdings = Holdings {
            quantities: HashMap::from([
                (warframe.unique_name.clone(), 1),
                (primary.unique_name.clone(), 1),
                (aura.unique_name.clone(), 1),
                (arcane.unique_name.clone(), 1),
                (resource.unique_name.clone(), 1),
            ]),
            ..Holdings::default()
        };
        let meta = HashMap::from([
            (
                warframe.unique_name.clone(),
                CardMeta {
                    type_name: "Warframe Mod".into(),
                    ..CardMeta::default()
                },
            ),
            (
                primary.unique_name.clone(),
                CardMeta {
                    type_name: "Primary Mod".into(),
                    ..CardMeta::default()
                },
            ),
            (
                aura.unique_name.clone(),
                CardMeta {
                    type_name: "Warframe Mod".into(),
                    ..CardMeta::default()
                },
            ),
            (
                exilus.unique_name.clone(),
                CardMeta {
                    type_name: "Warframe Mod".into(),
                    utility: true,
                    ..CardMeta::default()
                },
            ),
            (
                arcane.unique_name.clone(),
                CardMeta {
                    type_name: "Warframe Arcane".into(),
                    ..CardMeta::default()
                },
            ),
        ]);
        let mut items: Vec<ItemSummary> =
            [warframe, primary, aura, exilus, arcane, riven, resource]
                .into_iter()
                .map(|item| summarize(item, &holdings, &HashMap::new()))
                .collect();
        with_mod_info(&mut items, &meta);
        assert!(items[6].mod_info.is_none(), "a resource has no mod info");
        let handspring = items[3].mod_info.as_ref().expect("a mod has mod info");
        assert!(handspring.exilus);
        assert!(items[5].mod_info.as_ref().is_some_and(|i| i.veiled_riven));

        let counts = mod_group_counts(&items);
        assert_eq!(counts.total["all"], 6);
        assert_eq!(counts.owned["all"], 4);
        assert_eq!(counts.total["mods"], 5);
        assert_eq!(counts.owned["mods"], 3);
        assert_eq!(counts.total["arcanes"], 1);
        assert_eq!(counts.owned["arcanes"], 1);
        assert_eq!(counts.total["mod-warframe"], 2);
        assert_eq!(counts.owned["mod-warframe"], 1);
        assert_eq!(counts.total["mod-primary"], 1);
        assert_eq!(counts.total["mod-aura"], 1);
        assert_eq!(counts.total["mod-exilus"], 1);
        assert_eq!(counts.owned.get("mod-exilus").copied().unwrap_or(0), 0);
        assert_eq!(counts.total["arcane-warframe"], 1);
        assert_eq!(counts.total["mod-riven"], 1);
        assert_eq!(counts.owned.get("mod-riven").copied().unwrap_or(0), 0);
    }

    #[test]
    fn mod_types_map_to_their_navigator_entry() {
        let of = |category: &str, type_name: &str| {
            let meta = CardMeta {
                type_name: type_name.into(),
                ..CardMeta::default()
            };
            mod_group(category, "/x", Some(&meta))
        };
        assert_eq!(of("Mods", "Shotgun Mod"), "mod-primary");
        assert_eq!(of("Mods", "Stance Mod"), "mod-stance");
        assert_eq!(of("Mods", "Plexus Mod"), "mod-railjack");
        assert_eq!(of("Arcanes", "Amp Arcane"), "arcane-operator");
        assert_eq!(of("Mods", "Focus Way"), "mod-other", "unknown type");
        assert_eq!(mod_group("Arcanes", "/x", None), "arcane-other");
        let unveiled = "/Lotus/Upgrades/Mods/Randomized/LotusRifleRandomModRare";
        assert_eq!(mod_group("Mods", unveiled, None), "mod-riven");
    }

    #[test]
    fn a_mod_is_incomplete_until_a_copy_reaches_the_max_rank() {
        let copies = |ranks: &[(u8, i64)]| Copies {
            total: ranks.iter().map(|(_, n)| n).sum(),
            by_rank: ranks.iter().copied().collect(),
        };
        assert!(is_incomplete(Some(&copies(&[(0, 3), (5, 1)])), 10));
        assert!(!is_incomplete(Some(&copies(&[(0, 3), (10, 1)])), 10));
        assert!(!is_incomplete(Some(&copies(&[(5, 0)])), 10), "no copies");
        assert!(!is_incomplete(None, 10), "not owned");
        assert!(
            !is_incomplete(Some(&copies(&[(0, 1)])), 0),
            "max rank unknown"
        );
    }
}
