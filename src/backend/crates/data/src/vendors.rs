//! The vendors with what the player owns of each offer and whether the
//! player holds the currency for it, without any I/O.

use std::collections::HashMap;

use hexdesk_catalogue::{Catalogue, VendorOffer, VendorPrice, WfcdItem};
use serde::Serialize;

use crate::holdings::{offer_status, Holdings, OfferStatus};

/// The sidebar group of the traders that come and go.
pub const ROTATING: &str = "Rotating";

/// A vendor with its offers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VendorStore {
    pub id: String,
    pub name: String,
    /// Where the vendor is, such as `Hubs` or `Cetus`, or [`ROTATING`].
    pub group: String,
    pub items: Vec<VendorItem>,
    /// Items with [`OfferStatus::Complete`].
    pub complete: u32,
    pub total: u32,
    /// For a rotating trader: its visit and where its offers come from.
    pub visit: Option<VendorVisit>,
}

/// When a rotating trader is around, and which visit its offers are from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VendorVisit {
    /// The current or next visit, in Unix milliseconds.
    pub activation_ms: i64,
    pub expiry_ms: i64,
    /// The relay's name.
    pub location: String,
    /// When the offers were first seen, in Unix seconds.
    pub offers_seen: i64,
    /// Whether the offers are those of the visit above; otherwise they are
    /// from an earlier visit.
    pub offers_current: bool,
}

/// One offer with what the player owns of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VendorItem {
    pub unique_name: String,
    pub name: String,
    pub category: String,
    /// Quantity of the item or blueprint itself.
    pub owned: u32,
    /// For a blueprint: the unique name of what it builds.
    pub result_unique: Option<String>,
    /// For a blueprint: the quantity of `result_unique`.
    pub result_owned: u32,
    pub status: OfferStatus,
    /// How many one purchase gives.
    pub quantity: u32,
    /// What one purchase costs, all parts together; empty when the price is
    /// random or not known.
    pub prices: Vec<VendorCost>,
    /// The vendor picks the price from a pool each time.
    pub random_price: bool,
    /// The item is offered only in some rotations.
    pub rotates: bool,
    pub purchase_limit: Option<u32>,
    /// Whether the player holds enough of every currency for the highest
    /// price; `None` when that is not known: no scan yet, no price, or a
    /// currency the scan does not count.
    pub can_afford: Option<bool>,
}

/// One part of a price, with how much of it the player holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VendorCost {
    /// The item path of the currency or one of its `/_currency/` and
    /// `/_focus/` keys.
    pub currency: String,
    pub name: Option<String>,
    pub min: u32,
    pub max: u32,
    /// How much the player holds; `None` before the first scan and for a
    /// currency the scan does not count.
    pub held: Option<i64>,
}

/// A rotating trader's offers as the app remembers them, before they are
/// joined with the catalogue.
#[derive(Debug, Clone, PartialEq)]
pub struct RotatingStock {
    pub id: String,
    pub name: String,
    pub visit: VendorVisit,
    pub offers: Vec<RotatingOffer>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotatingOffer {
    pub unique_name: String,
    /// (currency, amount) for each part of the price.
    pub prices: Vec<(String, u32)>,
}

/// Currencies the scan counts that have no catalogue item.
const COUNTED: &[(&str, &str)] = &[
    ("/_currency/Credits", "Credits"),
    ("/_currency/Platinum", "Platinum"),
];

/// Currencies that have no catalogue item and that the scan does not count.
const UNCOUNTED: &[(&str, &str)] = &[("/_currency/RegalAya", "Regal Aya")];

/// The vendors from the catalogue, then the rotating traders. Rotating offers
/// the catalogue has no name for are left out, as the catalogue does with its
/// own vendors.
pub fn vendor_stores(
    catalogue: &Catalogue,
    holdings: &Holdings,
    rotating: Vec<RotatingStock>,
) -> Vec<VendorStore> {
    let items: HashMap<&str, &WfcdItem> = catalogue
        .items
        .iter()
        .map(|item| (item.unique_name.as_str(), item))
        .collect();
    let scanned = !holdings.quantities.is_empty();
    let held = |currency: &str| -> Option<i64> {
        let counted =
            !currency.starts_with("/_") || COUNTED.iter().any(|(key, _)| *key == currency);
        (scanned && counted).then(|| holdings.quantity(currency))
    };
    let currency_name = |currency: &str| -> Option<String> {
        if let Some(school) = currency.strip_prefix("/_focus/") {
            return Some(format!("{school} Focus"));
        }
        COUNTED
            .iter()
            .chain(UNCOUNTED)
            .find(|(key, _)| *key == currency)
            .map(|(_, name)| name.to_string())
            .or_else(|| items.get(currency).map(|item| item.name.clone()))
    };

    let mut stores: Vec<VendorStore> = catalogue
        .vendors
        .iter()
        .map(|vendor| VendorStore {
            id: vendor.id.clone(),
            name: vendor.name.clone(),
            group: vendor.group.clone(),
            items: vendor
                .offers
                .iter()
                .map(|offer| vendor_item(offer, holdings, &held))
                .collect(),
            complete: 0,
            total: 0,
            visit: None,
        })
        .collect();

    for stock in rotating {
        let offers: Vec<VendorItem> = stock
            .offers
            .iter()
            .filter_map(|offer| {
                let named = rotating_offer(offer, &items, catalogue, &currency_name)?;
                Some(vendor_item(&named, holdings, &held))
            })
            .collect();
        if offers.is_empty() {
            continue;
        }
        stores.push(VendorStore {
            id: stock.id,
            name: stock.name,
            group: ROTATING.to_string(),
            items: offers,
            complete: 0,
            total: 0,
            visit: Some(stock.visit),
        });
    }

    for store in &mut stores {
        store.total = store.items.len() as u32;
        store.complete = store
            .items
            .iter()
            .filter(|item| item.status == OfferStatus::Complete)
            .count() as u32;
    }
    stores
}

/// A rotating offer in the catalogue's terms; `None` when the catalogue has
/// no name for it.
fn rotating_offer(
    offer: &RotatingOffer,
    items: &HashMap<&str, &WfcdItem>,
    catalogue: &Catalogue,
    currency_name: &dyn Fn(&str) -> Option<String>,
) -> Option<VendorOffer> {
    let unique = offer.unique_name.as_str();
    let (name, category) = match items.get(unique) {
        Some(item) => (item.name.clone(), item.category.clone()),
        None => {
            let (name, _) = catalogue.blueprint_names.get(unique)?;
            (name.clone(), "Blueprints".to_string())
        }
    };
    Some(VendorOffer {
        unique_name: unique.to_string(),
        name,
        category,
        image_name: None,
        result_unique: catalogue.blueprint_results.get(unique).cloned(),
        quantity: 1,
        prices: offer
            .prices
            .iter()
            .map(|(currency, amount)| VendorPrice {
                currency: currency.clone(),
                name: currency_name(currency),
                min: *amount,
                max: *amount,
            })
            .collect(),
        random_price: false,
        rotates: false,
        purchase_limit: None,
    })
}

fn vendor_item(
    offer: &VendorOffer,
    holdings: &Holdings,
    held: &dyn Fn(&str) -> Option<i64>,
) -> VendorItem {
    let owned = holdings.quantity(&offer.unique_name);
    let result_owned = offer
        .result_unique
        .as_deref()
        .map_or(0, |result| holdings.quantity(result));
    let prices: Vec<VendorCost> = offer
        .prices
        .iter()
        .map(|price| VendorCost {
            currency: price.currency.clone(),
            name: price.name.clone(),
            min: price.min,
            max: price.max,
            held: held(&price.currency),
        })
        .collect();
    let can_afford = if prices.is_empty() {
        None
    } else {
        prices
            .iter()
            .map(|cost| cost.held.map(|held| held >= i64::from(cost.max)))
            .collect::<Option<Vec<bool>>>()
            .map(|parts| parts.into_iter().all(|enough| enough))
    };
    VendorItem {
        unique_name: offer.unique_name.clone(),
        name: offer.name.clone(),
        category: offer.category.clone(),
        owned: owned.max(0) as u32,
        result_unique: offer.result_unique.clone(),
        result_owned: result_owned.max(0) as u32,
        status: offer_status(
            holdings,
            &offer.unique_name,
            offer.result_unique.as_deref(),
            result_owned,
        ),
        quantity: offer.quantity,
        prices,
        random_price: offer.random_price,
        rotates: offer.rotates,
        purchase_limit: offer.purchase_limit,
        can_afford,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use hexdesk_catalogue::{FetchResult, Vendor};

    use super::*;

    const ESSENCE: &str = "/Lotus/Types/Items/MiscItems/SteelEssence";
    const ARMS_BP: &str = "/Lotus/Types/Recipes/TeshinArmsBlueprint";
    const ARMS: &str = "/Lotus/Types/Game/TeshinArms";
    const CHAMBER: &str = "/Lotus/Upgrades/Mods/Rifle/Expert/WeaponDamageAmountModExpert";
    const DUCATS: &str = "/Lotus/Types/Items/MiscItems/PrimeBucks";

    fn item(unique_name: &str, name: &str, category: &str) -> WfcdItem {
        WfcdItem {
            name: name.into(),
            unique_name: unique_name.into(),
            category: category.into(),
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

    fn price(currency: &str, name: &str, min: u32, max: u32) -> VendorPrice {
        VendorPrice {
            currency: currency.into(),
            name: Some(name.into()),
            min,
            max,
        }
    }

    fn offer(unique_name: &str, prices: Vec<VendorPrice>) -> VendorOffer {
        VendorOffer {
            unique_name: unique_name.into(),
            name: unique_name.rsplit('/').next().unwrap_or_default().into(),
            category: "Misc".into(),
            image_name: None,
            result_unique: None,
            quantity: 1,
            prices,
            random_price: false,
            rotates: false,
            purchase_limit: None,
        }
    }

    fn catalogue(offers: Vec<VendorOffer>) -> Catalogue {
        Catalogue::from_parts(
            FetchResult {
                items: vec![
                    item(ESSENCE, "Steel Essence", "Resources"),
                    item(CHAMBER, "Primed Chamber", "Mods"),
                    item(DUCATS, "Orokin Ducats", "Resources"),
                ],
                recipes: HashMap::new(),
                relic_drops: HashMap::new(),
                relic_rewards: HashMap::new(),
                blueprint_names: HashMap::from([(
                    ARMS_BP.to_string(),
                    ("Teshin Arms Blueprint".to_string(), None),
                )]),
                blueprint_results: HashMap::from([(ARMS_BP.to_string(), ARMS.to_string())]),
                wiki_reward_names: Default::default(),
                syndicate_catalog: HashMap::new(),
                vendors: vec![Vendor {
                    id: "teshin".into(),
                    name: "Teshin".into(),
                    group: "Hubs".into(),
                    offers,
                }],
                weapon_dispositions: HashMap::new(),
            },
            Default::default(),
            HashMap::new(),
        )
    }

    fn holdings(quantities: &[(&str, i64)]) -> Holdings {
        Holdings {
            quantities: quantities
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .collect(),
            ..Holdings::default()
        }
    }

    fn stock(offers: Vec<RotatingOffer>) -> RotatingStock {
        RotatingStock {
            id: "baro".into(),
            name: "Baro Ki'Teer".into(),
            visit: VendorVisit {
                activation_ms: 1_000,
                expiry_ms: 2_000,
                location: "Mercury Relay".into(),
                offers_seen: 7,
                offers_current: true,
            },
            offers,
        }
    }

    #[test]
    fn an_offer_shows_what_is_owned_and_whether_it_is_affordable() {
        let mut arms = offer(ARMS_BP, vec![price(ESSENCE, "Steel Essence", 15, 15)]);
        arms.result_unique = Some(ARMS.into());
        let stores = vendor_stores(
            &catalogue(vec![arms]),
            &holdings(&[(ESSENCE, 20), (ARMS, 1)]),
            Vec::new(),
        );
        let store = &stores[0];
        assert_eq!(
            (store.complete, store.total, store.visit.as_ref()),
            (1, 1, None)
        );
        let item = &store.items[0];
        assert_eq!(item.status, OfferStatus::Complete);
        assert_eq!(item.result_owned, 1);
        assert_eq!(item.prices[0].held, Some(20));
        assert_eq!(item.can_afford, Some(true));
    }

    #[test]
    fn affording_needs_every_part_at_its_highest_price() {
        let offers = vec![
            offer("/a", vec![price("/_currency/Platinum", "Platinum", 5, 10)]),
            offer(
                "/b",
                vec![
                    price(ESSENCE, "Steel Essence", 15, 15),
                    price("/_currency/Credits", "Credits", 1000, 1000),
                ],
            ),
        ];
        let stores = vendor_stores(
            &catalogue(offers),
            &holdings(&[
                ("/_currency/Platinum", 8),
                (ESSENCE, 20),
                ("/_currency/Credits", 999),
            ]),
            Vec::new(),
        );
        let afford: Vec<Option<bool>> = stores[0].items.iter().map(|i| i.can_afford).collect();
        assert_eq!(afford, [Some(false), Some(false)]);
    }

    #[test]
    fn affording_is_unknown_without_a_scan_a_price_or_a_counted_currency() {
        let mut random = offer("/random", Vec::new());
        random.random_price = true;
        let offers = vec![
            offer("/essence", vec![price(ESSENCE, "Steel Essence", 15, 15)]),
            offer(
                "/focus",
                vec![price("/_focus/Zenurik", "Zenurik Focus", 10, 10)],
            ),
            random,
        ];
        let scanned = vendor_stores(
            &catalogue(offers.clone()),
            &holdings(&[(ESSENCE, 1)]),
            Vec::new(),
        );
        let afford: Vec<Option<bool>> = scanned[0].items.iter().map(|i| i.can_afford).collect();
        assert_eq!(afford, [Some(false), None, None]);
        assert_eq!(scanned[0].items[1].prices[0].held, None);

        let unscanned = vendor_stores(&catalogue(offers), &Holdings::default(), Vec::new());
        assert!(unscanned[0].items.iter().all(|i| i.can_afford.is_none()));
        assert_eq!(unscanned[0].items[0].prices[0].held, None);
    }

    #[test]
    fn rotating_offers_are_named_from_the_catalogue_and_grouped_last() {
        let offers = vec![
            RotatingOffer {
                unique_name: CHAMBER.into(),
                prices: vec![(DUCATS.into(), 350), ("/_currency/Credits".into(), 110_000)],
            },
            RotatingOffer {
                unique_name: ARMS_BP.into(),
                prices: vec![("/_currency/RegalAya".into(), 2)],
            },
            RotatingOffer {
                unique_name: "/Lotus/Types/StoreItems/Packages/Unknown".into(),
                prices: vec![(DUCATS.into(), 100)],
            },
        ];
        let stores = vendor_stores(
            &catalogue(Vec::new()),
            &holdings(&[(DUCATS, 400), ("/_currency/Credits", 200_000), (CHAMBER, 1)]),
            vec![stock(offers)],
        );
        let baro = stores.last().expect("Baro's store");
        assert_eq!(
            (baro.group.as_str(), baro.total, baro.complete),
            (ROTATING, 2, 1)
        );
        assert_eq!(baro.visit.as_ref().map(|v| v.offers_seen), Some(7));

        let chamber = &baro.items[0];
        assert_eq!(chamber.name, "Primed Chamber");
        let names: Vec<Option<&str>> = chamber.prices.iter().map(|p| p.name.as_deref()).collect();
        assert_eq!(names, [Some("Orokin Ducats"), Some("Credits")]);
        assert_eq!(chamber.can_afford, Some(true));

        let arms = &baro.items[1];
        assert_eq!(
            (
                arms.name.as_str(),
                arms.category.as_str(),
                arms.result_unique.as_deref()
            ),
            ("Teshin Arms Blueprint", "Blueprints", Some(ARMS))
        );
        assert_eq!(arms.prices[0].name.as_deref(), Some("Regal Aya"));
        assert_eq!(arms.can_afford, None, "Regal Aya is not counted");
    }

    #[test]
    fn a_rotating_trader_without_known_offers_is_left_out() {
        let offers = vec![RotatingOffer {
            unique_name: "/Lotus/Types/StoreItems/Packages/Unknown".into(),
            prices: vec![(DUCATS.into(), 100)],
        }];
        let stores = vendor_stores(
            &catalogue(Vec::new()),
            &Holdings::default(),
            vec![stock(offers)],
        );
        assert!(stores.iter().all(|s| s.group != ROTATING));
    }
}
