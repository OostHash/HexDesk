//! Public Export Plus `ExportVendors.json`: what the in-game vendors sell.
//!
//! The export names no vendor: it lists offers by manifest path. [`VENDORS`]
//! is HexDesk's own choice of the vendors worth showing, with their names and
//! where they are. It leaves out vendors whose stock is a syndicate store
//! (those are on the Syndicates tab), event vendors, and vendors that sell
//! only packs or bundles no name table knows.

use std::collections::{HashMap, HashSet};

use hexdesk_model::ItemId;
use serde_json::Value;
use tracing::warn;

use crate::names::NameResolver;
use crate::types::{Vendor, VendorOffer, VendorPrice, WfcdItem};

/// Where every vendor manifest path starts.
const MANIFEST_BASE: &str = "/Lotus/Types/Game/VendorManifests/";
/// The Nightwave Cred offerings of every season are kept in the export; the
/// running one is the intermission with the highest number.
const NIGHTWAVE_PREFIX: &str = "Events/RadioLegionIntermission";
const NIGHTWAVE_SUFFIX: &str = "VendorManifest";

/// The most one price part can plausibly be. Focus prices reach 1,000,000 and
/// credit prices stay well below this, so only a broken value is refused.
const MAX_PRICE: u64 = 100_000_000;
/// The most items one purchase or one purchase limit can plausibly be.
const MAX_QUANTITY: u64 = 100_000;

/// Which manifests a vendor sells from.
enum Manifests {
    /// These manifests, under [`MANIFEST_BASE`].
    Fixed(&'static [&'static str]),
    /// The running Nightwave season's.
    Nightwave,
}

/// One vendor HexDesk shows.
struct VendorSpec {
    id: &'static str,
    name: &'static str,
    group: &'static str,
    manifests: Manifests,
}

const fn vendor(
    id: &'static str,
    name: &'static str,
    group: &'static str,
    manifests: &'static [&'static str],
) -> VendorSpec {
    VendorSpec {
        id,
        name,
        group,
        manifests: Manifests::Fixed(manifests),
    }
}

/// The vendors HexDesk shows, in sidebar order.
const VENDORS: &[VendorSpec] = &[
    vendor(
        "teshin",
        "Teshin",
        "Hubs",
        &["Hubs/TeshinHardModeVendorManifest"],
    ),
    vendor(
        "arbitration-honors",
        "Arbitration Honors",
        "Hubs",
        &["Hubs/EliteAlertVendorManifest"],
    ),
    vendor(
        "palladino",
        "Palladino",
        "Hubs",
        &["Hubs/IronwakeDondaVendorManifest"],
    ),
    VendorSpec {
        id: "nightwave",
        name: "Nightwave",
        group: "Hubs",
        manifests: Manifests::Nightwave,
    },
    vendor(
        "acrithis",
        "Acrithis",
        "Hubs",
        &[
            "Duviri/AcrithisVendorManifest",
            "Duviri/AcrithisKullervoShopManifest",
            "Duviri/AcrithisEnigmaGyrumShopManifest",
        ],
    ),
    vendor(
        "eleanor",
        "Eleanor",
        "Hubs",
        &["TheHex/InfestedLichWeaponVendorManifest"],
    ),
    vendor(
        "focus-schools",
        "Focus schools",
        "Hubs",
        &[
            "FocusSchools/MaduraiVendorManifest",
            "FocusSchools/NaramonVendorManifest",
            "FocusSchools/UnairuVendorManifest",
            "FocusSchools/VazarinVendorManifest",
            "FocusSchools/ZenurikVendorManifest",
        ],
    ),
    vendor(
        "hai-luk",
        "Hai-Luk",
        "Cetus",
        &["Ostron/FishmongerVendorManifest"],
    ),
    vendor(
        "old-man-suumbaat",
        "Old Man Suumbaat",
        "Cetus",
        &["Ostron/ProspectorVendorManifest"],
    ),
    vendor(
        "master-teasonai",
        "Master Teasonai",
        "Cetus",
        &["Ostron/ConservationRewardsManifest"],
    ),
    vendor("nakak", "Nakak", "Cetus", &["Ostron/MaskSalesmanManifest"]),
    vendor(
        "the-business",
        "The Business",
        "Fortuna",
        &["Solaris/FishmongerVendorManifest"],
    ),
    vendor(
        "smokefinger",
        "Smokefinger",
        "Fortuna",
        &["Solaris/ProspectorVendorManifest"],
    ),
    vendor(
        "nightcap",
        "Nightcap",
        "Fortuna",
        &[
            "Solaris/NightcapVendorManifest",
            "Solaris/NightcapCosmeticVendorManifest",
        ],
    ),
    vendor(
        "mother",
        "Mother",
        "Necralisk",
        &["Deimos/EntratiFragmentVendorProductsManifest"],
    ),
    vendor(
        "father",
        "Father",
        "Necralisk",
        &["Deimos/ProspectorVendorManifest"],
    ),
    vendor(
        "daughter",
        "Daughter",
        "Necralisk",
        &["Deimos/FishmongerVendorManifest"],
    ),
    vendor(
        "son",
        "Son",
        "Necralisk",
        &[
            "Deimos/PetVendorManifest",
            "Deimos/ConservationRewardsManifest",
        ],
    ),
    vendor(
        "grandmother",
        "Grandmother",
        "Necralisk",
        &["Deimos/HivemindTokenVendorManifest"],
    ),
    vendor(
        "otak",
        "Otak",
        "Necralisk",
        &["Deimos/OtakLastWishManifest"],
    ),
];

/// The focus school a `focusXpCost` polarity pays with.
fn focus_school(polarity: &str) -> Option<&'static str> {
    Some(match polarity {
        "AP_ATTACK" => "Madurai",
        "AP_DEFENSE" => "Vazarin",
        "AP_TACTIC" => "Naramon",
        "AP_POWER" => "Zenurik",
        "AP_WARD" => "Unairu",
        _ => return None,
    })
}

/// Names, categories and icons for the paths the vendors sell and charge.
pub(crate) struct VendorNames<'a> {
    /// The finished catalogue items by uniqueName.
    pub(crate) items: HashMap<&'a str, &'a WfcdItem>,
    pub(crate) resolver: &'a NameResolver,
    /// blueprint uniqueName → what it crafts.
    pub(crate) blueprint_results: &'a HashMap<String, String>,
}

impl VendorNames<'_> {
    fn name(&self, unique: &str) -> Option<String> {
        match self.items.get(unique) {
            Some(item) => Some(item.name.clone()),
            None => self.resolver.resolve(unique),
        }
    }
}

/// The vendors of [`VENDORS`] with what they sell, from ExportVendors. A
/// vendor that is missing from the body or sells nothing with a known name is
/// left out. Offers no name table knows are left out rather than guessed at.
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all)]
pub(crate) fn parse_vendor_catalog(json: Option<&Value>, names: &VendorNames<'_>) -> Vec<Vendor> {
    let Some(manifests) = json.and_then(Value::as_object) else {
        warn!("ExportVendors unavailable — no vendor offers");
        return Vec::new();
    };
    let nightwave = running_nightwave(manifests.keys().map(String::as_str));
    let mut vendors = Vec::new();
    let mut unnamed: Vec<String> = Vec::new();
    for spec in VENDORS {
        let paths: Vec<String> = match &spec.manifests {
            Manifests::Fixed(list) => list.iter().map(|m| format!("{MANIFEST_BASE}{m}")).collect(),
            Manifests::Nightwave => nightwave.iter().cloned().collect(),
        };
        let mut offers = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for path in &paths {
            let Some(manifest) = manifests.get(path) else {
                warn!(vendor = spec.id, manifest = %path, "vendor manifest missing from ExportVendors");
                continue;
            };
            let dynamic = manifest["isDynamic"].as_bool().unwrap_or(false);
            for entry in manifest["items"].as_array().into_iter().flatten() {
                match offer(entry, dynamic, names) {
                    Some(offer) => {
                        if seen.insert(offer.unique_name.clone()) {
                            offers.push(offer);
                        }
                    }
                    None => unnamed.extend(entry["storeItem"].as_str().map(str::to_string)),
                }
            }
        }
        if offers.is_empty() {
            warn!(vendor = spec.id, "vendor has no offers with a known name");
            continue;
        }
        vendors.push(Vendor {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            group: spec.group.to_string(),
            offers,
        });
    }
    if !unnamed.is_empty() {
        warn!(
            count = unnamed.len(),
            sample = ?unnamed.iter().take(10).collect::<Vec<_>>(),
            "vendor offers with no name in any name table were left out"
        );
    }
    vendors
}

/// The manifest path of the running Nightwave season.
fn running_nightwave<'a>(paths: impl Iterator<Item = &'a str>) -> Option<String> {
    paths
        .filter_map(|path| {
            let season = path
                .strip_prefix(MANIFEST_BASE)?
                .strip_prefix(NIGHTWAVE_PREFIX)?
                .strip_suffix(NIGHTWAVE_SUFFIX)?
                .parse::<u32>()
                .ok()?;
            Some((season, path))
        })
        .max_by_key(|(season, _)| *season)
        .map(|(_, path)| path.to_string())
}

/// One offer, or `None` when no name table knows what it sells.
fn offer(entry: &Value, dynamic: bool, names: &VendorNames<'_>) -> Option<VendorOffer> {
    let unique = ItemId::from_path(entry["storeItem"].as_str()?)
        .as_str()
        .to_string();
    let item = names.items.get(unique.as_str());
    let name = names.name(&unique)?;
    let result_unique = names.blueprint_results.get(&unique).cloned();
    let category = match item {
        Some(item) => item.category.clone(),
        None if result_unique.is_some() => "Blueprints".to_string(),
        None => "Misc".to_string(),
    };
    let image_name = match item {
        Some(item) => item.image_name.clone(),
        None => names.resolver.icon(&unique).map(str::to_string),
    };
    let prices = prices_of(entry, names);
    if prices.is_none() {
        warn!(item = %unique, "vendor offer has no valid price");
    }
    let random_price = prices.as_ref().is_some_and(Vec::is_empty)
        && entry["numRandomItemPrices"].as_u64().is_some_and(|n| n > 0);
    Some(VendorOffer {
        unique_name: unique,
        name,
        category,
        image_name,
        result_unique,
        quantity: count(&entry["quantity"], MAX_QUANTITY).unwrap_or(1),
        prices: prices.unwrap_or_default(),
        random_price,
        rotates: dynamic && entry["alwaysOffered"].as_bool() != Some(true),
        purchase_limit: count(&entry["purchaseLimit"], MAX_QUANTITY),
    })
}

/// A whole number from 1 up to `max`.
fn count(value: &Value, max: u64) -> Option<u32> {
    value
        .as_u64()
        .filter(|n| (1..=max).contains(n))
        .and_then(|n| u32::try_from(n).ok())
}

/// A price amount: a number, or a `{minValue, maxValue}` range the vendor
/// picks from.
fn amount(value: &Value) -> Option<(u32, u32)> {
    if value.is_object() {
        let min = count(&value["minValue"], MAX_PRICE)?;
        let max = count(&value["maxValue"], MAX_PRICE)?;
        return (min <= max).then_some((min, max));
    }
    count(value, MAX_PRICE).map(|n| (n, n))
}

/// Every part of an offer's price. `Some(empty)` when the offer names no
/// price; `None` when a price field it has is not valid, so a broken price
/// never reads as a free item.
fn prices_of(entry: &Value, names: &VendorNames<'_>) -> Option<Vec<VendorPrice>> {
    let mut prices = Vec::new();
    if let Some(list) = entry.get("itemPrices") {
        for part in list.as_array()? {
            let currency = part["ItemType"].as_str().filter(|p| p.starts_with('/'))?;
            let n = count(&part["ItemCount"], MAX_PRICE)?;
            prices.push(VendorPrice {
                currency: currency.to_string(),
                name: names.name(currency),
                min: n,
                max: n,
            });
        }
    }
    for (field, currency, name) in [
        ("credits", "/_currency/Credits", "Credits"),
        ("platinum", "/_currency/Platinum", "Platinum"),
    ] {
        if let Some(value) = entry.get(field) {
            let (min, max) = amount(value)?;
            prices.push(VendorPrice {
                currency: currency.to_string(),
                name: Some(name.to_string()),
                min,
                max,
            });
        }
    }
    if let Some(focus) = entry.get("focusXpCost") {
        let school = focus_school(focus["polarity"].as_str()?)?;
        let n = count(&focus["cost"], MAX_PRICE)?;
        prices.push(VendorPrice {
            currency: format!("/_focus/{school}"),
            name: Some(format!("{school} Focus")),
            min: n,
            max: n,
        });
    }
    Some(prices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(unique: &str, name: &str, category: &str) -> WfcdItem {
        WfcdItem {
            name: name.into(),
            unique_name: unique.into(),
            category: category.into(),
            item_type: String::new(),
            product_category: String::new(),
            image_name: Some(format!("{name}.png")),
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

    const ESSENCE: &str = "/Lotus/Types/Items/MiscItems/SteelEssence";
    const KUVA: &str = "/Lotus/Types/Items/MiscItems/Kuva";
    const ARMS_BP: &str =
        "/Lotus/Types/Recipes/OperatorArmour/HardMode/OperatorTeshinArmsBlueprint";
    const ARMS: &str = "/Lotus/Types/Game/OperatorArmour/HardMode/TeshinArms";

    fn catalogue() -> (Vec<WfcdItem>, NameResolver, HashMap<String, String>) {
        let items = vec![
            item(ESSENCE, "Steel Essence", "Resources"),
            item(KUVA, "Kuva", "Resources"),
        ];
        let mut resolver = NameResolver::default();
        resolver.by_unique.insert(ARMS.into(), "Teshin Arms".into());
        resolver
            .blueprint_result
            .insert(ARMS_BP.into(), ARMS.into());
        let results = HashMap::from([(ARMS_BP.to_string(), ARMS.to_string())]);
        (items, resolver, results)
    }

    fn parse(body: Value) -> Vec<Vendor> {
        let (items, resolver, results) = catalogue();
        let names = VendorNames {
            items: items.iter().map(|i| (i.unique_name.as_str(), i)).collect(),
            resolver: &resolver,
            blueprint_results: &results,
        };
        parse_vendor_catalog(Some(&body), &names)
    }

    fn teshin(items: Value) -> Value {
        json!({
            "/Lotus/Types/Game/VendorManifests/Hubs/TeshinHardModeVendorManifest": {
                "isDynamic": true,
                "items": items,
            }
        })
    }

    fn essence(count: Value) -> Value {
        json!([{ "ItemType": ESSENCE, "ItemCount": count }])
    }

    fn offers(body: Value) -> Vec<VendorOffer> {
        let mut vendors = parse(body);
        assert_eq!(vendors.len(), 1, "only Teshin is in the body");
        vendors.remove(0).offers
    }

    #[test]
    fn an_offer_keeps_its_name_price_and_what_it_crafts() {
        let offers = offers(teshin(json!([
            {
                "storeItem": "/Lotus/StoreItems/Types/Recipes/OperatorArmour/HardMode/OperatorTeshinArmsBlueprint",
                "quantity": 1, "alwaysOffered": true, "itemPrices": essence(json!(15)),
            },
            {
                "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/Kuva",
                "quantity": 10000, "probability": 0.8, "purchaseLimit": 1,
                "itemPrices": essence(json!(20)),
            },
        ])));

        assert_eq!(
            offers[0],
            VendorOffer {
                unique_name: ARMS_BP.into(),
                name: "Teshin Arms Blueprint".into(),
                category: "Blueprints".into(),
                image_name: None,
                result_unique: Some(ARMS.into()),
                quantity: 1,
                prices: vec![VendorPrice {
                    currency: ESSENCE.into(),
                    name: Some("Steel Essence".into()),
                    min: 15,
                    max: 15,
                }],
                random_price: false,
                rotates: false,
                purchase_limit: None,
            }
        );
        let kuva = &offers[1];
        assert_eq!(
            (kuva.name.as_str(), kuva.category.as_str(), kuva.quantity),
            ("Kuva", "Resources", 10000)
        );
        assert!(kuva.rotates, "not always offered by a rotating vendor");
        assert_eq!(kuva.purchase_limit, Some(1));
    }

    #[test]
    fn credits_platinum_and_focus_are_prices_too() {
        let offers = offers(teshin(json!([
            { "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/Kuva", "credits": 5000, "platinum": { "minValue": 5, "maxValue": 10 } },
            { "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/SteelEssence", "focusXpCost": { "polarity": "AP_POWER", "cost": 1_000_000 } },
        ])));

        let prices = |offer: &VendorOffer| -> Vec<(String, Option<String>, u32, u32)> {
            offer
                .prices
                .iter()
                .map(|p| (p.currency.clone(), p.name.clone(), p.min, p.max))
                .collect()
        };
        assert_eq!(
            prices(&offers[0]),
            [
                (
                    "/_currency/Credits".into(),
                    Some("Credits".into()),
                    5000,
                    5000
                ),
                ("/_currency/Platinum".into(), Some("Platinum".into()), 5, 10),
            ]
        );
        assert_eq!(
            prices(&offers[1]),
            [(
                "/_focus/Zenurik".into(),
                Some("Zenurik Focus".into()),
                1_000_000,
                1_000_000
            )]
        );
    }

    #[test]
    fn a_price_drawn_from_a_pool_is_random() {
        let offers = offers(teshin(json!([
            { "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/Kuva", "numRandomItemPrices": 2 },
        ])));
        assert!(offers[0].random_price);
        assert!(offers[0].prices.is_empty());
    }

    #[test]
    fn a_missing_or_wrong_typed_price_is_left_out_not_read_as_free() {
        for price in [
            json!({ "itemPrices": essence(json!("15")) }),
            json!({ "itemPrices": essence(json!(0)) }),
            json!({ "itemPrices": essence(json!(-5)) }),
            json!({ "itemPrices": essence(json!(999_999_999_999_u64)) }),
            json!({ "itemPrices": [{ "ItemType": 5, "ItemCount": 1 }] }),
            json!({ "itemPrices": "15" }),
            json!({ "credits": { "minValue": 10, "maxValue": 5 } }),
            json!({ "platinum": null }),
            json!({ "focusXpCost": { "polarity": "AP_UNIVERSAL", "cost": 10 } }),
            json!({ "numRandomItemPrices": 2, "credits": "lots" }),
        ] {
            let mut entry = price.clone();
            entry["storeItem"] = json!("/Lotus/StoreItems/Types/Items/MiscItems/Kuva");
            let offer = &offers(teshin(json!([entry])))[0];
            assert!(offer.prices.is_empty(), "{price}");
            assert!(!offer.random_price, "{price}");
        }
    }

    #[test]
    fn a_wrong_typed_quantity_or_limit_falls_back() {
        let offers = offers(teshin(json!([
            { "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/Kuva", "quantity": "5", "purchaseLimit": 0 },
        ])));
        assert_eq!((offers[0].quantity, offers[0].purchase_limit), (1, None));
    }

    #[test]
    fn unknown_items_are_left_out_and_a_vendor_without_known_items_too() {
        let offers = offers(teshin(json!([
            { "storeItem": "/Lotus/Types/StoreItems/Packages/SomeBundle" },
            { "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/Kuva" },
        ])));
        assert_eq!(offers.len(), 1);

        assert!(parse(teshin(json!([
            { "storeItem": "/Lotus/Types/StoreItems/Packages/SomeBundle" },
        ])))
        .is_empty());
    }

    #[test]
    fn an_item_listed_twice_is_offered_once() {
        let kuva = json!({ "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/Kuva" });
        assert_eq!(offers(teshin(json!([kuva.clone(), kuva]))).len(), 1);
    }

    #[test]
    fn an_empty_or_missing_body_has_no_vendors() {
        assert!(parse(json!({})).is_empty());
        assert!(parse(json!([])).is_empty());
        let (items, resolver, results) = catalogue();
        let names = VendorNames {
            items: items.iter().map(|i| (i.unique_name.as_str(), i)).collect(),
            resolver: &resolver,
            blueprint_results: &results,
        };
        assert!(parse_vendor_catalog(None, &names).is_empty());
    }

    #[test]
    fn nightwave_sells_from_the_running_season() {
        let season = |n: u32, item: &str| {
            (
                format!("{MANIFEST_BASE}{NIGHTWAVE_PREFIX}{n}{NIGHTWAVE_SUFFIX}"),
                json!({ "items": [{ "storeItem": item }] }),
            )
        };
        let body: serde_json::Map<String, Value> = [
            season(9, "/Lotus/StoreItems/Types/Items/MiscItems/SteelEssence"),
            season(16, "/Lotus/StoreItems/Types/Items/MiscItems/Kuva"),
            season(3, "/Lotus/StoreItems/Types/Items/MiscItems/SteelEssence"),
        ]
        .into_iter()
        .collect();

        let vendors = parse(Value::Object(body));
        assert_eq!(vendors.len(), 1);
        assert_eq!(vendors[0].id, "nightwave");
        assert_eq!(vendors[0].offers[0].name, "Kuva");
    }

    #[test]
    fn every_vendor_has_a_unique_id_and_a_known_group() {
        let mut ids = HashSet::new();
        for spec in VENDORS {
            assert!(ids.insert(spec.id), "{} is listed twice", spec.id);
            assert!(
                ["Hubs", "Cetus", "Fortuna", "Necralisk"].contains(&spec.group),
                "{}",
                spec.id
            );
        }
    }
}
