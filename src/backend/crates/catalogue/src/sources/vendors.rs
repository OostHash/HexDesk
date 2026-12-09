//! Public Export Plus `ExportVendors.json`: what the in-game vendors sell.

use std::collections::{HashMap, HashSet};

use hexdesk_model::ItemId;
use serde::Deserialize;
use serde_json::Value;
use tracing::warn;

use super::shop_metadata::{Shop, NON_SHOPS, SHOPS};
use crate::names::NameResolver;
use crate::types::{
    ShopAvailability, Vendor, VendorOffer, VendorPrice, WfcdItem, UNIDENTIFIED_ITEM_PREFIX,
    UNIDENTIFIED_SHOP_PREFIX,
};

/// Where every vendor manifest path starts.
const MANIFEST_BASE: &str = "/Lotus/Types/Game/VendorManifests/";
const NIGHTWAVE_PREFIX: &str = "Events/RadioLegionIntermission";
const NIGHTWAVE_SUFFIX: &str = "VendorManifest";

/// The most one price part can plausibly be. Focus prices reach 1,000,000 and
/// credit prices stay well below this, so only a broken value is refused.
const MAX_PRICE: u64 = 100_000_000;
/// The most items one purchase or one purchase limit can plausibly be.
const MAX_QUANTITY: u64 = 100_000;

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
    pub(crate) bundles: Option<&'a Value>,
    pub(crate) dictionary: Option<&'a Value>,
}

impl VendorNames<'_> {
    pub(super) fn name(&self, unique: &str) -> Option<String> {
        self.item_name(unique)
            .or_else(|| self.bundle_name(self.bundle(unique)?))
    }

    pub(super) fn bundle(&self, unique: &str) -> Option<&Value> {
        self.bundles?.get(unique)
    }

    fn item_name(&self, unique: &str) -> Option<String> {
        match self.items.get(unique) {
            Some(item) => Some(item.name.clone()),
            None => self.resolver.resolve(unique),
        }
    }

    fn bundle_name(&self, bundle: &Value) -> Option<String> {
        if let Some(name) = bundle["name"]
            .as_str()
            .and_then(|key| self.dictionary?.get(key)?.as_str())
            .map(super::wfcd_items::strip_tags)
            .filter(|name| !name.trim().is_empty())
        {
            return Some(name.to_string());
        }
        let items: Vec<_> = bundle["components"]
            .as_array()?
            .iter()
            .map(|item| {
                let path = ItemId::from_path(item["typeName"].as_str()?);
                let name = self.item_name(path.as_str())?;
                let quantity = item["purchaseQuantity"].as_u64()?;
                Some(if quantity > 1 {
                    format!("{quantity} × {name}")
                } else {
                    name
                })
            })
            .collect::<Option<_>>()?;
        (!items.is_empty()).then(|| items.join(" + "))
    }
}

/// Wiki prices for manifests whose export omits the cost, and the classroom
/// shop's stock for when the export omits its manifest.
#[derive(Deserialize)]
struct WikiOffers {
    amir: Vec<(String, u32)>,
    velimir: Vec<(String, u32)>,
    melica: Vec<(String, u32, u32, Option<u32>)>,
}

fn apply_wiki_prices(offers: &mut [VendorOffer], wiki: &[(String, u32)]) {
    // Match the localized name within this manifest. The wiki has no item paths.
    for offer in offers.iter_mut().filter(|offer| offer.prices.is_empty()) {
        if let Some((_, price)) = wiki
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&offer.name))
        {
            offer.prices.push(VendorPrice {
                currency: "/_standing/HexSyndicate".into(),
                name: None,
                min: *price,
                max: *price,
            });
            offer.syndicate_tag = Some("HexSyndicate".into());
            offer.rank_number = Some(5);
        }
    }
}

fn classroom_offers(
    melica: &[(String, u32, u32, Option<u32>)],
    names: &VendorNames<'_>,
) -> Vec<VendorOffer> {
    let path_by_name = |name: &str| {
        let mut paths = names
            .items
            .values()
            .filter(|item| item.name.eq_ignore_ascii_case(name));
        let item = paths.next()?;
        paths.next().is_none().then_some(*item)
    };
    let currency =
        path_by_name("Entropic Kuva").map_or("vendor/wiki/entropic-kuva", |item| &item.unique_name);
    melica
        .iter()
        .map(|(name, cost, quantity, purchase_limit)| {
            let resolved = path_by_name(name);
            let unique_name = resolved.map_or_else(
                || format!("vendor/wiki/melica/{name}"),
                |item| item.unique_name.clone(),
            );
            VendorOffer {
                result_unique: names.blueprint_results.get(&unique_name).cloned(),
                unique_name,
                category: resolved.map_or_else(|| "Unknown".into(), |item| item.category.clone()),
                image_name: resolved.and_then(|item| item.image_name.clone()),
                name: name.clone(),
                quantity: *quantity,
                prices: vec![VendorPrice {
                    currency: currency.into(),
                    name: Some("Entropic Kuva".into()),
                    min: *cost,
                    max: *cost,
                }],
                random_price: false,
                rotates: false,
                purchase_limit: *purchase_limit,
                syndicate_tag: None,
                rank_number: None,
            }
        })
        .collect()
}

/// Read each exported shop, preserving unnamed offers and uncovered manifests.
pub(crate) fn parse_vendor_catalog(json: Option<&Value>, names: &VendorNames<'_>) -> Vec<Vendor> {
    let Some(manifests) = json.and_then(Value::as_object) else {
        warn!("ExportVendors unavailable");
        return Vec::new();
    };
    let wiki: WikiOffers = serde_json::from_str(include_str!("../../data/vendor_offers.json"))
        .expect("bundled vendor offers");
    let mut classified = HashSet::new();
    let mut vendors = Vec::new();
    for shop in SHOPS {
        if shop.id == "nightwave" {
            for (path, manifest) in manifests {
                let Some(season) = nightwave_season(path) else {
                    continue;
                };
                classified.insert(path.as_str());
                let mut vendor = shop_record(shop, manifest_offers(path, manifest, names));
                vendor.season = Some(format!("RadioLegionIntermission{season}Syndicate"));
                vendors.push(vendor);
            }
            continue;
        }
        let mut offers = Vec::new();
        let mut seen = HashSet::new();
        let mut present = shop.manifests.is_empty();
        for suffix in shop.manifests {
            let path = format!("{MANIFEST_BASE}{suffix}");
            match manifests.get_key_value(&path) {
                Some((path, manifest)) => {
                    present = true;
                    classified.insert(path.as_str());
                    for offer in manifest_offers(path, manifest, names) {
                        let key = (
                            offer.unique_name.clone(),
                            offer.quantity,
                            offer
                                .prices
                                .iter()
                                .map(|price| (price.currency.clone(), price.min, price.max))
                                .collect::<Vec<_>>(),
                            offer.random_price,
                            offer.rank_number,
                        );
                        if seen.insert(key) {
                            offers.push(offer);
                        }
                    }
                }
                None => {
                    warn!(shop = shop.id, manifest = %path, "shop manifest missing from ExportVendors")
                }
            }
        }
        if present {
            match shop.id {
                "amir" => apply_wiki_prices(&mut offers, &wiki.amir),
                "velimir" => apply_wiki_prices(&mut offers, &wiki.velimir),
                _ => {}
            }
            vendors.push(shop_record(shop, offers));
        } else if shop.id == "cephalon-melica" {
            // The export can omit the classroom manifest. The bundled stock keeps
            // the shop listed, and its unmatched paths stay marked as unverified.
            vendors.push(shop_record(shop, classroom_offers(&wiki.melica, names)));
        }
    }

    for (path, manifest) in manifests {
        let suffix = path.strip_prefix(MANIFEST_BASE).unwrap_or(path);
        if classified.contains(path.as_str()) || NON_SHOPS.contains(&suffix) {
            continue;
        }
        warn!(manifest = %path, "vendor manifest has no verified shop identity");
        vendors.push(Vendor {
            id: format!("manifest:{path}"),
            name: format!("{UNIDENTIFIED_SHOP_PREFIX}{suffix}"),
            group: "Unidentified shops".into(),
            npc: None,
            location: None,
            syndicate: None,
            availability: if manifest["requiredGoalTag"]
                .as_str()
                .is_some_and(|tag| !tag.is_empty())
            {
                ShopAvailability::EventOnly
            } else {
                ShopAvailability::Unknown
            },
            season: None,
            offers: manifest_offers(path, manifest, names),
        });
    }
    vendors
}

fn shop_record(shop: &Shop, offers: Vec<VendorOffer>) -> Vendor {
    Vendor {
        id: shop.id.into(),
        name: shop.name.into(),
        group: shop.group.into(),
        npc: shop.npc.map(str::to_string),
        location: Some(shop.location.into()),
        syndicate: shop.syndicate.map(str::to_string),
        availability: shop.availability,
        season: None,
        offers,
    }
}

fn manifest_offers(path: &str, manifest: &Value, names: &VendorNames<'_>) -> Vec<VendorOffer> {
    let dynamic = manifest["isDynamic"].as_bool().unwrap_or(false)
        || path.ends_with("/ZarimanWeaponsmithIncarnonShopManifest");
    let Some(items) = manifest["items"].as_array() else {
        warn!(manifest = path, "vendor manifest has no offer list");
        return Vec::new();
    };
    let mut unnamed = 0;
    let offers = items
        .iter()
        .filter_map(|entry| {
            let offer = offer(entry, dynamic, names);
            if offer.as_ref().is_none_or(|item| item.category == "Unknown") {
                unnamed += 1;
            }
            offer
        })
        .collect();
    if unnamed > 0 {
        warn!(
            manifest = path,
            count = unnamed,
            "vendor offers could not be fully identified"
        );
    }
    offers
}

fn nightwave_season(path: &str) -> Option<u32> {
    path.strip_prefix(MANIFEST_BASE)?
        .strip_prefix(NIGHTWAVE_PREFIX)?
        .strip_suffix(NIGHTWAVE_SUFFIX)?
        .parse()
        .ok()
}

/// One offer with a path that can be used to track its ownership.
fn offer(entry: &Value, dynamic: bool, names: &VendorNames<'_>) -> Option<VendorOffer> {
    let unique = ItemId::from_path(
        entry["storeItem"]
            .as_str()
            .filter(|path| path.starts_with("/Lotus/"))?,
    )
    .as_str()
    .to_string();
    let item = names.items.get(unique.as_str());
    let bundle = names.bundle(&unique);
    let name = names.name(&unique);
    let result_unique = names.blueprint_results.get(&unique).cloned();
    let category = match item {
        Some(item) => item.category.clone(),
        None if result_unique.is_some() => "Blueprints".to_string(),
        None if name.is_none() => "Unknown".to_string(),
        None if bundle.is_some() => "Bundles".to_string(),
        None => "Misc".to_string(),
    };
    let image_name = match item {
        Some(item) => item.image_name.clone(),
        None => names
            .resolver
            .icon(&unique)
            .or_else(|| bundle?["icon"].as_str()?.rsplit('/').next())
            .map(str::to_string),
    };
    let prices = prices_of(entry, names);
    let tag = entry["syndicate"]["tag"].as_str();
    if prices.is_none() {
        warn!(item = %unique, "vendor offer has no valid price");
    }
    let random_price =
        prices.is_some() && entry["numRandomItemPrices"].as_u64().is_some_and(|n| n > 0);
    Some(VendorOffer {
        name: name.unwrap_or_else(|| format!("{UNIDENTIFIED_ITEM_PREFIX}{unique}")),
        unique_name: unique,
        category,
        image_name,
        result_unique,
        quantity: count(&entry["quantity"], MAX_QUANTITY).unwrap_or(1),
        prices: prices.unwrap_or_default(),
        random_price,
        rotates: entry["rotatedWeekly"].as_bool() == Some(true)
            || (dynamic && entry["alwaysOffered"].as_bool() != Some(true)),
        purchase_limit: count(&entry["purchaseLimit"], MAX_QUANTITY),
        syndicate_tag: tag.map(str::to_string),
        rank_number: entry["syndicate"]["minRank"]
            .as_u64()
            .filter(|n| *n <= 100)
            .map(|n| n as u32),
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
    if let Some(syndicate) = entry.get("syndicate") {
        let tag = syndicate["tag"].as_str().filter(|tag| !tag.is_empty())?;
        let cost = syndicate["standingCost"].as_u64()?;
        if cost > 0 {
            let cost = count(&syndicate["standingCost"], MAX_PRICE)?;
            prices.push(VendorPrice {
                currency: format!("/_standing/{tag}"),
                name: None,
                min: cost,
                max: cost,
            });
        }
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
            bundles: None,
            dictionary: None,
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
        parse(body)
            .into_iter()
            .find(|shop| shop.id == "teshin")
            .expect("Teshin is in the body")
            .offers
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
                syndicate_tag: None,
                rank_number: None,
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
    fn unknown_items_keep_their_path_and_an_explicit_fallback() {
        let offers = offers(teshin(json!([
            { "storeItem": "/Lotus/Types/StoreItems/Packages/SomeBundle" },
            { "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/Kuva" },
        ])));
        assert_eq!(offers.len(), 2);
        assert!(offers[0].name.starts_with("Unidentified item"));
        assert_eq!(offers[0].category, "Unknown");
        assert_eq!(offers[1].name, "Kuva");
    }

    #[test]
    fn an_item_listed_twice_is_offered_once() {
        let kuva = json!({ "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/Kuva" });
        assert_eq!(offers(teshin(json!([kuva.clone(), kuva]))).len(), 1);
    }

    #[test]
    fn an_empty_or_missing_body_has_no_vendors() {
        assert!(parse(json!({}))
            .iter()
            .all(|shop| shop.id == "cephalon-melica" || shop.offers.is_empty()));
        assert!(parse(json!([])).is_empty());
        let (items, resolver, results) = catalogue();
        let names = VendorNames {
            items: items.iter().map(|i| (i.unique_name.as_str(), i)).collect(),
            resolver: &resolver,
            blueprint_results: &results,
            bundles: None,
            dictionary: None,
        };
        assert!(parse_vendor_catalog(None, &names).is_empty());
    }

    #[test]
    fn nightwave_stock_is_keyed_by_worldstate_affiliation() {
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
        let nightwave: Vec<_> = vendors
            .iter()
            .filter(|shop| shop.id == "nightwave")
            .collect();
        assert_eq!(nightwave.len(), 3);
        assert!(nightwave.iter().any(|shop| shop.season.as_deref()
            == Some("RadioLegionIntermission16Syndicate")
            && shop.offers[0].name == "Kuva"));
    }

    #[test]
    fn chippers_garrison_rank_gates_stock_and_does_not_add_a_standing_price() {
        let shops = parse(json!({
            "/Lotus/Types/Game/VendorManifests/Kahl/ChipperVendorManifest": {
                "items": [{
                    "storeItem": KUVA,
                    "itemPrices": [{ "ItemType": "/Lotus/Types/Items/Kahl/KahlCreds", "ItemCount": 60 }],
                    "syndicate": { "tag": "KahlSyndicate", "minRank": 2, "standingCost": 0 }
                }]
            }
        }));
        let chipper = shops.iter().find(|shop| shop.id == "chipper").unwrap();
        assert_eq!(chipper.npc.as_deref(), Some("Chipper"));
        assert_eq!(chipper.syndicate.as_deref(), Some("Kahl's Garrison"));
        let offer = &chipper.offers[0];
        assert_eq!(offer.rank_number, Some(2));
        assert_eq!(offer.syndicate_tag.as_deref(), Some("KahlSyndicate"));
        assert_eq!(offer.prices.len(), 1);
        assert!(offer.prices[0].currency.ends_with("/KahlCreds"));
        assert_eq!(offer.prices[0].max, 60);
    }

    #[test]
    fn known_shops_have_unique_ids_and_manifests() {
        let mut ids = HashSet::new();
        let mut manifests = HashSet::new();
        for shop in SHOPS {
            assert!(ids.insert(shop.id), "{} is listed twice", shop.id);
            for manifest in shop.manifests {
                assert!(manifests.insert(manifest), "{manifest} is assigned twice");
            }
        }
    }

    #[test]
    fn known_and_unidentified_manifests_keep_their_availability_and_location() {
        let item = json!({ "items": [{ "storeItem": KUVA }] });
        let sample = [
            (
                "Deimos/ProspectorVendorManifest",
                "otak",
                "Necralisk, Deimos",
                ShopAvailability::Permanent,
            ),
            (
                "Deimos/EntratiFragmentVendorProductsManifest",
                "grandmother",
                "Necralisk, Deimos",
                ShopAvailability::Permanent,
            ),
            (
                "GameModes/AscensionVendorManifest",
                "ordis",
                "Drifter’s Camp, Earth",
                ShopAvailability::Permanent,
            ),
            (
                "TheHex/InfestedLichWeaponVendorManifest",
                "eleanor",
                "Höllvania Central Mall",
                ShopAvailability::Permanent,
            ),
            (
                "Hubs/AspirantZorbaVendorManifest",
                "aspirant-zorba",
                "Relays · outside the Arbiters of Hexis enclave",
                ShopAvailability::Permanent,
            ),
            (
                "Events/WaterFightVendorManifest",
                "dog-days",
                "Cetus, Earth",
                ShopAvailability::EventOnly,
            ),
            (
                "Events/ScarletSpearManifest",
                "scarlet-spear",
                "Scarlet Spear Flotilla",
                ShopAvailability::Unavailable,
            ),
            (
                "Events/RoadToTauEventVendorManifest",
                "taubound",
                "Praghasa relay, Eris",
                ShopAvailability::Unavailable,
            ),
        ];
        let mut body: serde_json::Map<String, Value> = sample
            .iter()
            .map(|(path, ..)| (format!("{MANIFEST_BASE}{path}"), item.clone()))
            .collect();
        body.insert(
            format!("{MANIFEST_BASE}New/UnmappedManifest"),
            json!({
                "requiredGoalTag": "NewEvent", "items": [{ "storeItem": "/Lotus/Types/Unknown" }]
            }),
        );
        let shops = parse(body.into());
        for (_, id, location, availability) in sample {
            let shop = shops.iter().find(|shop| shop.id == id).unwrap();
            assert_eq!(shop.location.as_deref(), Some(location));
            assert_eq!(shop.availability, availability);
            assert_eq!(shop.offers[0].name, "Kuva");
        }
        let unknown = shops
            .iter()
            .find(|shop| shop.id.starts_with("manifest:"))
            .unwrap();
        assert_eq!(unknown.availability, ShopAvailability::EventOnly);
        assert!(unknown.location.is_none());
        assert!(unknown.npc.is_none());
        assert_eq!(unknown.offers[0].unique_name, "/Lotus/Types/Unknown");
    }

    #[test]
    fn melica_uses_the_exported_manifest_and_falls_back_to_bundled_stock() {
        let melica = |body: Value| {
            parse(body)
                .into_iter()
                .find(|shop| shop.id == "cephalon-melica")
                .expect("Melica is listed")
        };

        let exported = melica(json!({
            "/Lotus/Types/Game/VendorManifests/Hubs/MelicaVendorManifest": {
                "items": [{ "storeItem": "/Lotus/StoreItems/Types/Items/MiscItems/Kuva" }]
            }
        }));
        assert_eq!(exported.offers.len(), 1);
        assert_eq!(exported.offers[0].unique_name, KUVA);

        let bundled = melica(json!({}));
        assert_eq!(bundled.offers.len(), 44);
        assert!(bundled
            .offers
            .iter()
            .any(|offer| offer.unique_name.starts_with("vendor/wiki/melica/")));
    }

    #[test]
    fn non_shop_manifests_are_not_listed() {
        let body: serde_json::Map<String, Value> = NON_SHOPS
            .iter()
            .map(|suffix| {
                (
                    format!("{MANIFEST_BASE}{suffix}"),
                    json!({ "items": [{ "storeItem": KUVA }] }),
                )
            })
            .collect();
        assert!(parse(body.into())
            .iter()
            .all(|shop| !shop.id.starts_with("manifest:")));
    }
}
