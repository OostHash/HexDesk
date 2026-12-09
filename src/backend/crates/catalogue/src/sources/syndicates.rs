//! Public Export Plus syndicate favours and WFCD standing shop data.

use crate::types::{
    SyndicateOffer, WfcdItem, UNIDENTIFIED_ITEM_PREFIX, UNIDENTIFIED_SYNDICATE_PREFIX,
};

use std::collections::{HashMap, HashSet};

use hexdesk_model::ItemId;
use serde_json::Value;
use tracing::warn;

use super::vendors::VendorNames;

/// Exported favours are the shop catalogue. WFCD supplies bundle quantities
/// and merchant labels for the hub shops that share a faction's favour list.
pub(crate) fn apply_syndicate_export(
    catalog: &mut HashMap<String, Vec<SyndicateOffer>>,
    json: Option<&Value>,
    dictionary: Option<&Value>,
    names: &VendorNames<'_>,
) {
    // Chipper trades Stock. WFCD files that price his items in standing
    // would otherwise show a second, incorrectly priced copy of his shop.
    catalog.remove("Kahl's Garrison");
    let Some(syndicates) = json.and_then(Value::as_object) else {
        return;
    };
    let translate = |key: &Value| {
        dictionary?
            .get(key.as_str()?)?
            .as_str()
            .filter(|text| !text.trim().is_empty())
    };
    for (tag, entry) in syndicates {
        if entry["dailyChallenges"].is_array() && tag.starts_with("RadioLegion") {
            continue;
        }
        let Some(favours) = entry["favours"].as_array() else {
            warn!(syndicate = %tag, "syndicate export has no favour list");
            continue;
        };
        if favours.is_empty() {
            if !matches!(tag.as_str(), "KahlSyndicate" | "NightcapJournalSyndicate") {
                warn!(syndicate = %tag, "syndicate has no exported shop offers");
            }
            continue;
        }
        let name = match translate(&entry["name"]) {
            Some(name) => name.to_string(),
            None => {
                warn!(syndicate = %tag, "syndicate name is unavailable");
                format!("{UNIDENTIFIED_SYNDICATE_PREFIX}{tag}")
            }
        };
        let ranks: HashMap<u32, &str> = entry["titles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|title| {
                Some((
                    u32::try_from(title["level"].as_u64()?).ok()?,
                    translate(&title["name"])?,
                ))
            })
            .collect();
        let fallback = catalog.get(&name);
        let mut old_by_path: HashMap<&str, Vec<&SyndicateOffer>> = HashMap::new();
        let mut old_by_name: HashMap<String, Vec<&SyndicateOffer>> = HashMap::new();
        for offer in fallback.into_iter().flatten() {
            old_by_path
                .entry(&offer.unique_name)
                .or_default()
                .push(offer);
            old_by_name
                .entry(offer.name.to_lowercase())
                .or_default()
                .push(offer);
        }
        let mut seen = HashSet::new();
        let mut offers = Vec::new();
        let mut unnamed = 0;
        for favour in favours {
            let Some(path) = favour["storeItem"]
                .as_str()
                .filter(|path| path.starts_with("/Lotus/"))
            else {
                warn!(syndicate = %tag, "syndicate offer has no item path");
                continue;
            };
            let unique = ItemId::from_path(path);
            let unique = unique.as_str();
            let rank_number = favour["requiredLevel"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok());
            let standing = standing_of_field(favour, "standingCost");
            let credits = positive(favour, "creditsCost", 100_000_000);
            if !seen.insert((unique.to_string(), rank_number, standing, credits)) {
                continue;
            }
            let item = names.items.get(unique);
            let display_name = names.name(unique);
            let previous = old_by_path
                .get(unique)
                .or_else(|| {
                    let key = display_name.as_ref()?.to_lowercase();
                    old_by_name.get(&key)
                })
                .and_then(|offers| match offers.as_slice() {
                    [offer] => Some(*offer),
                    _ => None,
                });
            let merchant = previous
                .and_then(|offer| merchant_from_tier(&offer.tier))
                .or_else(|| {
                    if tag == "HexSyndicate" {
                        hex_merchant(unique)
                    } else {
                        hub_merchant(tag, unique)
                    }
                });
            let rank = match rank_number {
                Some(0) if ranks.is_empty() => String::new(),
                Some(0) => "Neutral".to_string(),
                Some(level) => ranks
                    .get(&level)
                    .map_or_else(|| format!("Rank {level}"), |title| (*title).to_string()),
                None => String::new(),
            };
            let result_unique = names.blueprint_results.get(unique).cloned();
            if display_name.is_none() {
                unnamed += 1;
            }
            offers.push(SyndicateOffer {
                unique_name: unique.into(),
                category: item.map_or_else(
                    || {
                        if result_unique.is_some() {
                            "Blueprints".into()
                        } else if names.bundle(unique).is_some() {
                            "Bundles".into()
                        } else if display_name.is_some() {
                            "Misc".into()
                        } else {
                            "Unknown".into()
                        }
                    },
                    |item| item.category.clone(),
                ),
                name: display_name.unwrap_or_else(|| format!("{UNIDENTIFIED_ITEM_PREFIX}{unique}")),
                image_name: item
                    .and_then(|item| item.image_name.clone())
                    .or_else(|| names.resolver.icon(unique).map(str::to_string))
                    .or_else(|| {
                        names.bundle(unique)?["icon"]
                            .as_str()?
                            .rsplit('/')
                            .next()
                            .map(str::to_string)
                    }),
                tier: merchant
                    .map_or_else(|| rank.clone(), |merchant| format!("({merchant}), {rank}")),
                ducats: item.and_then(|item| item.ducats),
                result_unique,
                standing,
                credits,
                rank_number,
                quantity: previous.map_or(1, |offer| offer.quantity),
            });
        }
        if unnamed > 0 {
            warn!(syndicate = %tag, count = unnamed, "syndicate offers have no localized item name");
        }
        if !offers.is_empty() {
            catalog.insert(name, offers);
        }
    }
}

/// Update 38 lists the types of standing wares each of these NPCs sells.
fn hex_merchant(path: &str) -> Option<&'static str> {
    let path = path.strip_prefix("/Lotus/")?;
    if path.starts_with("Types/Items/SongItems/") {
        return Some("Aoi");
    }
    if path.starts_with("Upgrades/CosmeticEnhancers/")
        || path == "Types/Items/MiscItems/ValenceAdapter"
    {
        return Some("Eleanor");
    }
    if path.starts_with("Upgrades/Skins/Sigils/Syndicate/HexRank")
        || path.starts_with("Upgrades/Skins/Operator/Tattoos/TattooTenno")
        || path.starts_with("Types/StoreItems/AvatarImages/AvatarImagePixel")
        || path.starts_with("Upgrades/Skins/Weapons/DSPistols/")
        || path.starts_with("Types/Items/PhotoBooth/Vania/")
        || path.starts_with("Types/Items/DangerRoom/DangerRoomTile1999")
        || path == "Upgrades/Skins/Weapons/Rapier/LasOcelotRapierSkin"
    {
        return Some("Quincy");
    }
    if path.starts_with("Types/StoreItems/AvatarImages/Minigames/")
        || path.starts_with("Types/Items/Arcade/")
        || path.starts_with("Types/Recipes/WarframeRecipes/Cyte09")
        || path.starts_with("Types/Recipes/Weapons/WeaponParts/LasSilencedPistol")
        || path.starts_with("Types/Recipes/Weapons/WeaponParts/TnBeltFedRifle")
        || matches!(
            path,
            "Types/Recipes/Weapons/TC2024AK47Blueprint"
                | "Types/Recipes/Weapons/LasSilencedPistolBlueprint"
                | "Types/Recipes/Weapons/TnBeltFedRifleBlueprint"
        )
    {
        return Some("Amir");
    }
    None
}

/// Hub merchants the Warframe Wiki names for favours the WFCD data cannot
/// place, such as each hub's Relic Pack, which shares one path across
/// factions. Without a merchant an offer is listed apart from the hub's NPCs.
fn hub_merchant(tag: &str, path: &str) -> Option<&'static str> {
    const RELIC_PACK: &str = "Types/BoosterPacks/RandomSyndicateProjectionPack";
    let path = path.strip_prefix("/Lotus/")?;
    Some(match (tag, path) {
        ("CetusSyndicate", RELIC_PACK) => "Old Man Suumbaat",
        ("CetusSyndicate", "Weapons/Tenno/Melee/MeleeTrees/SawBladeCmbOneMeleeTree") => "Hok",
        ("SolarisSyndicate", RELIC_PACK) => "Smokefinger",
        ("SolarisSyndicate", "Types/Sentinels/SentinelPrecepts/VoidBond/VoidVinculum") => {
            "The Business"
        }
        ("EntratiSyndicate", RELIC_PACK) => "Otak",
        (
            "EntratiSyndicate",
            "Types/Recipes/WarframeRecipes/LavosChassisBlueprint"
            | "Types/Recipes/WarframeRecipes/LavosHelmetBlueprint"
            | "Types/Recipes/WarframeRecipes/LavosSystemsBlueprint"
            | "Types/Recipes/Weapons/WeaponParts/InfTransformClawsWeaponBladeBlueprint"
            | "Upgrades/Mods/Rifle/Event/ParisHealOnStatusMod",
        ) => "Father",
        (
            "ZarimanSyndicate",
            "Types/Recipes/WarframeSkins/VoidAngelEphemeraABlueprint"
            | "Types/Recipes/WarframeSkins/VoidAngelEphemeraBBlueprint",
        ) => "Cavalero",
        ("ZarimanSyndicate", "Types/Items/ShipDecos/ZarimanApartment/ZARxMomPortrait") => "Hombask",
        _ => return None,
    })
}

fn merchant_from_tier(tier: &str) -> Option<&str> {
    let (merchant, _) = tier.strip_prefix('(')?.split_once("),")?;
    (!merchant.is_empty()).then_some(merchant)
}

fn positive(entry: &Value, field: &str, max: u64) -> Option<u32> {
    entry[field]
        .as_u64()
        .filter(|n| (1..=max).contains(n))
        .map(|n| n as u32)
}

/// The most standing a store price can plausibly be. Store prices go up to
/// 130,000, so only a broken value is refused.
const MAX_STANDING: u64 = 1_000_000;
/// The most items one purchase can plausibly give.
const MAX_QUANTITY: u32 = 1000;

/// Read the syndicate store catalog from warframe-drop-data/syndicates.json.
/// This covers all vendor-purchased items: sigils, specters, health restores,
/// weapon blueprints, augment mods — items that WFCD's `drops` field mostly omits.
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all)]
pub(crate) fn parse_syndicate_store_catalog(
    json: Option<&serde_json::Value>,
    items: &[WfcdItem],
) -> HashMap<String, Vec<SyndicateOffer>> {
    let json = match json {
        Some(v) => v,
        None => {
            warn!("no syndicates.json available");
            return HashMap::new();
        }
    };

    // Lowercase name → index lookup into items slice
    let by_name: HashMap<String, usize> = items
        .iter()
        .enumerate()
        .map(|(i, item)| (item.name.to_lowercase(), i))
        .collect();

    let mut catalog: HashMap<String, Vec<SyndicateOffer>> = HashMap::new();
    let mut seen: HashSet<(String, String, String)> = HashSet::new();

    let syndicates_obj = match json.get("syndicates").and_then(|v| v.as_object()) {
        Some(o) => o,
        None => return catalog,
    };

    for (raw_key, entries_val) in syndicates_obj {
        // Normalize "NecraLoid" → "Necraloid" to match SYNDICATE_META keys
        let syn_name = if raw_key == "NecraLoid" {
            "Necraloid".to_string()
        } else {
            raw_key.clone()
        };

        let entries = match entries_val.as_array() {
            Some(a) => a,
            None => continue,
        };

        for entry in entries {
            let raw_item = match entry.get("item").and_then(|v| v.as_str()) {
                Some(s) => s.trim(),
                None => continue,
            };

            // Cephalon Simaris has non-item gate entries like "Complete Natah (Quest)"
            if raw_item.starts_with("Complete ")
                || raw_item.starts_with("Defeat ")
                || raw_item.starts_with("Unlock ")
            {
                continue;
            }

            let raw_place = entry.get("place").and_then(|v| v.as_str()).unwrap_or("");

            // Extract tier from "SyndicateName, Tier" → "Tier".
            // For Cephalon Simaris the place holds the item name as the tier — use "" so
            // all Simaris items land in one un-tiered group.
            let tier = if syn_name == "Cephalon Simaris" {
                String::new()
            } else if raw_place.starts_with(raw_key.as_str()) {
                let after = &raw_place[raw_key.len()..];
                let t = after.trim_start_matches(", ").trim();
                // Some entries have "Rank N\u{a0}: TierName" with non-breaking space — normalise
                if t.contains('\u{00a0}') || t.starts_with("Rank ") {
                    String::new()
                } else {
                    t.to_string()
                }
            } else {
                String::new()
            };

            let (unique_name, display_name, category, image_name, ducats) =
                resolve_syn_item(raw_item, items, &by_name);
            let standing = standing_of(entry);
            if standing.is_none() {
                warn!(
                    syndicate = %syn_name,
                    item = raw_item,
                    "offer has no valid standing price"
                );
            }

            if seen.insert((syn_name.clone(), unique_name.clone(), tier.clone())) {
                catalog
                    .entry(syn_name.clone())
                    .or_default()
                    .push(SyndicateOffer {
                        unique_name,
                        name: display_name,
                        category,
                        image_name,
                        tier,
                        ducats,
                        result_unique: None,
                        standing,
                        credits: if syn_name == "Operational Supply" {
                            positive(entry, "cost", 100_000_000)
                        } else {
                            None
                        },
                        rank_number: None,
                        quantity: quantity_of(raw_item),
                    });
            }
        }
    }

    catalog
}

/// The standing an offer costs: a positive whole number up to [`MAX_STANDING`].
fn standing_of(entry: &serde_json::Value) -> Option<u32> {
    standing_of_field(entry, "standing")
}

fn standing_of_field(entry: &Value, field: &str) -> Option<u32> {
    positive(entry, field, MAX_STANDING)
}

/// How many one purchase gives: the 5 of "5x Roller Specter", 1 without a
/// count or with an implausible one.
fn quantity_of(raw: &str) -> u32 {
    raw.trim()
        .split_once("x ")
        .filter(|(count, _)| !count.is_empty() && count.chars().all(|c| c.is_ascii_digit()))
        .and_then(|(count, _)| count.parse::<u32>().ok())
        .filter(|count| (1..=MAX_QUANTITY).contains(count))
        .unwrap_or(1)
}

/// Resolve a syndicates.json display name to a WFCD catalog entry.
/// Returns (unique_name, display_name, category, image_name, ducats).
fn resolve_syn_item(
    raw: &str,
    items: &[WfcdItem],
    by_name: &HashMap<String, usize>,
) -> (String, String, String, Option<String>, Option<u32>) {
    // Normalize internal whitespace (some entries have double spaces)
    let normed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");

    // Strip leading "Nx " quantity prefix ("5x Roller Specter" → "Roller Specter")
    let no_qty = {
        let mut s = normed.clone();
        if let Some(x_pos) = s.find("x ") {
            if x_pos > 0 && s[..x_pos].chars().all(|c| c.is_ascii_digit()) {
                s = s[x_pos + 2..].trim().to_string();
            }
        }
        s
    };

    // Strip trailing " (Something)" only when string ends with ")" — augment mod labels like
    // "Path of Statues (Atlas)" → "Path of Statues". Does NOT strip "(Large)" from
    // "Squad Health Restore (Large) Blueprint" since that doesn't end with ")".
    let strip_trailing_paren = |s: &str| -> String {
        if s.ends_with(')') {
            if let Some(p) = s.rfind(" (") {
                return s[..p].trim().to_string();
            }
        }
        s.to_string()
    };

    let no_paren = strip_trailing_paren(&normed);
    let no_qty_no_paren = strip_trailing_paren(&no_qty);

    // Strip inline "xN" / "XN" quantity from resource bundle blueprints.
    // syndicates.json: "Tear Azurite x10 Blueprint" → WFCD: "Tear Azurite Blueprint"
    let no_inline_xqty = {
        let suffix = if normed.ends_with(" Blueprint") {
            " Blueprint"
        } else if normed.ends_with(" blueprint") {
            " blueprint"
        } else {
            ""
        };
        if !suffix.is_empty() {
            let base = &normed[..normed.len() - suffix.len()];
            // Try both uppercase " X" and lowercase " x"
            let x_pos = base.rfind(" X").or_else(|| base.rfind(" x"));
            if let Some(xp) = x_pos {
                let digits = &base[xp + 2..];
                if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                    format!("{}{}", &base[..xp], suffix)
                } else {
                    normed.clone()
                }
            } else {
                normed.clone()
            }
        } else {
            normed.clone()
        }
    };

    let candidates: [&str; 5] = [
        &normed,
        &no_qty,
        &no_paren,
        &no_qty_no_paren,
        &no_inline_xqty,
    ];

    for &candidate in &candidates {
        if candidate.is_empty() {
            continue;
        }
        if let Some(&idx) = by_name.get(&candidate.to_lowercase()) {
            let item = &items[idx];
            return (
                item.unique_name.clone(),
                item.name.clone(),
                item.category.clone(),
                item.image_name.clone(),
                item.ducats,
            );
        }
    }

    // No WFCD match — create a stub so the item still appears in the completionist view.
    // Stubs use a synthetic unique_name that never matches inventory paths.
    let stub_id = format!(
        "syndicate/stub/{}",
        normed
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("_")
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_')
            .collect::<String>()
    );
    let lower = normed.to_lowercase();
    let category = if lower.contains("sigil") {
        "Sigils"
    } else if lower.contains("specter") {
        "Specters"
    } else if lower.ends_with("blueprint") || lower.contains("blueprint") {
        "Blueprints"
    } else if lower.contains("restore") {
        "Consumables"
    } else {
        "Unknown"
    };
    (stub_id, normed, category.to_string(), None, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn offers(entries: serde_json::Value) -> Vec<SyndicateOffer> {
        let json = json!({ "syndicates": { "Steel Meridian": entries } });
        parse_syndicate_store_catalog(Some(&json), &[])
            .remove("Steel Meridian")
            .unwrap_or_default()
    }

    #[test]
    fn an_offer_keeps_its_standing_and_bundle_size() {
        let offers = offers(json!([
            { "item": "Steel Meridian Sigil", "place": "Steel Meridian, Brave", "standing": 1000 },
            { "item": "5x Roller Specter", "place": "Steel Meridian, Brave", "standing": 2500 },
        ]));

        let prices: Vec<(Option<u32>, u32)> =
            offers.iter().map(|o| (o.standing, o.quantity)).collect();
        assert_eq!(prices, [(Some(1000), 1), (Some(2500), 5)]);
    }

    #[test]
    fn a_missing_or_implausible_standing_leaves_the_price_out() {
        let offers = offers(json!([
            { "item": "A", "place": "Steel Meridian, Brave" },
            { "item": "B", "place": "Steel Meridian, Brave", "standing": "1000" },
            { "item": "C", "place": "Steel Meridian, Brave", "standing": 0 },
            { "item": "D", "place": "Steel Meridian, Brave", "standing": -5 },
            { "item": "E", "place": "Steel Meridian, Brave", "standing": 5_000_000 },
        ]));

        assert_eq!(offers.len(), 5, "the offers themselves are kept");
        assert!(offers.iter().all(|o| o.standing.is_none()));
    }

    #[test]
    fn export_adds_cavia_and_the_hex_and_keeps_wfcd_merchant_and_bundle_metadata() {
        let cyte = "/Lotus/Types/Recipes/WarframeRecipes/Cyte09Blueprint";
        let fish = "/Lotus/Types/Items/Fish/Murkray";
        let bundles = json!({ "/Lotus/Types/StoreItems/Packages/TestBundle": { "name": "/Bundle", "icon": "/Lotus/Interface/Bundle.png" } });
        let dict = json!({ "/Cavia": "Cavia", "/Hex": "The Hex", "/Ostron": "Ostron", "/Hot": "Hot & Fresh", "/Offworlder": "Offworlder", "/Bundle": "Test Armor Set" });
        let resolver = crate::names::NameResolver {
            by_unique: HashMap::from([
                (fish.into(), "Murkray".into()),
                (cyte.into(), "Cyte-09 Blueprint".into()),
            ]),
            ..Default::default()
        };
        let names = VendorNames {
            items: HashMap::new(),
            resolver: &resolver,
            blueprint_results: &HashMap::new(),
            bundles: Some(&bundles),
            dictionary: Some(&dict),
        };
        let wfcd = json!({ "syndicates": {
            "Ostron": [{ "item": "5x Murkray", "place": "Ostron (Fisher Hai-Luk), Kin", "standing": 2 }],
            "Kahl's Garrison": [{ "item": "Slaytra Blueprint", "place": "Kahl's Garrison (Chipper), Fort", "standing": 60 }]
        }});
        let favour = |path: &str, level, standing, credits| {
            json!({
                "storeItem": path, "requiredLevel": level, "standingCost": standing, "creditsCost": credits
            })
        };
        let export = json!({
            "EntratiLabSyndicate": { "name": "/Cavia", "favours": [favour("/Lotus/A", 0, 1, 0), favour("/Lotus/Types/StoreItems/Packages/TestBundle", 2, 2000, 0)] },
            "HexSyndicate": { "name": "/Hex", "favours": [favour(cyte, 4, 50000, 0)], "titles": [{ "level": 4, "name": "/Hot" }] },
            "CetusSyndicate": { "name": "/Ostron", "favours": [favour(fish, 1, 1500, 100)], "titles": [{ "level": 1, "name": "/Offworlder" }] },
            "NewSyndicate": { "name": "/Untranslated", "favours": [favour("/Lotus/B", 0, 100, 0)] }
        });
        let mut catalog = parse_syndicate_store_catalog(Some(&wfcd), &[]);
        // The WFCD fixture lacks the item path, so the exact localized name joins it.
        catalog.get_mut("Ostron").unwrap()[0].name = "Murkray".into();
        apply_syndicate_export(&mut catalog, Some(&export), Some(&dict), &names);

        assert_eq!(catalog["Cavia"][0].unique_name, "/Lotus/A");
        let bundle = &catalog["Cavia"][1];
        assert_eq!(bundle.name, "Test Armor Set");
        assert_eq!(bundle.category, "Bundles");
        assert_eq!(bundle.image_name.as_deref(), Some("Bundle.png"));
        assert_eq!(catalog["The Hex"][0].tier, "(Amir), Hot & Fresh");
        let ostron = &catalog["Ostron"][0];
        assert_eq!(ostron.tier, "(Fisher Hai-Luk), Offworlder");
        assert_eq!(
            (
                ostron.quantity,
                ostron.standing,
                ostron.credits,
                ostron.rank_number
            ),
            (5, Some(1500), Some(100), Some(1))
        );
        assert!(!catalog.contains_key("Kahl's Garrison"));
        assert!(catalog.contains_key("Unidentified syndicate · NewSyndicate"));
    }

    #[test]
    fn only_a_leading_count_is_a_bundle_size() {
        assert_eq!(quantity_of("5x Roller Specter"), 5);
        assert_eq!(quantity_of("Roller Specter"), 1);
        assert_eq!(quantity_of("Tear Azurite x10 Blueprint"), 1);
        assert_eq!(quantity_of("0x Nothing"), 1);
        assert_eq!(quantity_of("99999x Too Many"), 1);
    }

    #[test]
    fn the_shared_relic_pack_goes_to_each_hubs_own_merchant() {
        let pack = "/Lotus/StoreItems/Types/BoosterPacks/RandomSyndicateProjectionPack";
        assert_eq!(hub_merchant("CetusSyndicate", pack), None);
        let pack = ItemId::from_path(pack);
        let merchants: Vec<_> = [
            "CetusSyndicate",
            "SolarisSyndicate",
            "EntratiSyndicate",
            "SteelMeridianSyndicate",
        ]
        .into_iter()
        .map(|tag| hub_merchant(tag, pack.as_str()))
        .collect();
        assert_eq!(
            merchants,
            [
                Some("Old Man Suumbaat"),
                Some("Smokefinger"),
                Some("Otak"),
                None
            ]
        );
    }
}
