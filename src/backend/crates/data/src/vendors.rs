//! The vendors with what the player owns of each offer and whether the
//! player holds the currency for it, without any I/O.

use std::collections::HashMap;

use hexdesk_catalogue::{
    Catalogue, ShopAvailability, Vendor, VendorOffer, VendorPrice, WfcdItem,
    UNIDENTIFIED_ITEM_PREFIX, UNIDENTIFIED_SHOP_PREFIX,
};
use hexdesk_model::Standing;
use serde::Serialize;

use crate::holdings::{offer_status, Holdings, OfferStatus};
use crate::stores::{
    npc_syndicate_stores, rank_title, standing_for, store_for_tag, Store, StoreItem, StoreStanding,
};

/// The sidebar group of the traders that come and go.
pub const ROTATING: &str = "Rotating";

/// One NPC of a syndicate: its merchant name in the syndicate data, its
/// vendor id and the name shown.
type Npc = (&'static str, &'static str, &'static str);

/// The syndicates whose store is sold by NPCs in one hub, as the game shows
/// it, with the hub and its NPCs. Their offers are shown under those NPCs, so
/// the Syndicates tab leaves these syndicates out.
const NPC_STORES: &[(&str, &str, &[Npc])] = &[
    (
        "Ostron",
        "Cetus",
        &[
            ("Hok", "hok", "Hok"),
            ("Old Man Suumbaat", "old-man-suumbaat", "Old Man Suumbaat"),
            ("Fisher Hai-Luk", "hai-luk", "Fisher Hai-Luk"),
            ("Master Teasonai", "master-teasonai", "Master Teasonai"),
        ],
    ),
    (
        "Solaris United",
        "Fortuna",
        &[
            ("Rude Zuud", "rude-zuud", "Rude Zuud"),
            ("Legs", "legs", "Legs"),
            ("The Business", "the-business", "The Business"),
            ("Smokefinger", "smokefinger", "Smokefinger"),
        ],
    ),
    (
        "Entrati",
        "Necralisk",
        &[
            ("Father", "father", "Father"),
            ("Daughter", "daughter", "Daughter"),
            ("Son", "son", "Son"),
            ("Otak", "otak", "Otak"),
        ],
    ),
    ("Necraloid", "Necralisk", &[("Loid", "loid", "Loid")]),
    (
        "The Holdfasts",
        "Chrysalith",
        &[
            ("Hombask", "hombask", "Hombask"),
            ("Cavalero", "cavalero", "Cavalero"),
        ],
    ),
];

/// Whether `store` is a syndicate whose offers are shown under its NPCs.
pub(crate) fn is_npc_store(store: &str) -> bool {
    NPC_STORES.iter().any(|(name, ..)| *name == store)
}

/// A vendor with its offers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VendorStore {
    pub id: String,
    pub name: String,
    /// Sidebar group.
    pub group: String,
    pub npc: Option<String>,
    pub location: Option<String>,
    pub availability: ShopAvailability,
    pub stock_unverified: bool,
    pub items: Vec<VendorItem>,
    /// Items with [`OfferStatus::Complete`].
    pub complete: u32,
    pub total: u32,
    /// For a rotating trader: its visit and where its offers come from.
    pub visit: Option<VendorVisit>,
    /// For an NPC that sells for a syndicate's standing: that syndicate.
    pub syndicate: Option<String>,
    /// The player's standing with [`Self::syndicate`]; `None` without a
    /// syndicate and while no scan has read it.
    pub standing: Option<StoreStanding>,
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
    pub offers_seen: Option<i64>,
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
    /// The standing rank a standing offer needs, by name; `None` for other
    /// offers.
    pub rank: Option<String>,
    /// The in-game number of [`Self::rank`]; `None` for other offers and
    /// for a rank the store's list does not have.
    pub rank_number: Option<u32>,
    /// Whether the player holds enough of every currency for the highest
    /// price and, for a standing offer, has the rank; `None` when that is
    /// not known: no scan yet, no price, or a currency the scan does not
    /// count.
    pub can_afford: Option<bool>,
}

/// One part of a price, with how much of it the player holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VendorCost {
    /// The item path of the currency or one of its `/_currency/`,
    /// `/_focus/` and `/_standing/` keys.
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

/// The vendors from the catalogue with the standing offers of the NPCs in
/// [`NPC_STORES`] added, then the rotating traders. The standing and each
/// offer's rank are as of `now`, in Unix milliseconds.
pub fn vendor_stores(
    catalogue: &Catalogue,
    holdings: &Holdings,
    standing: &Standing,
    now: i64,
    rotating: Vec<RotatingStock>,
    active_nightwave: Option<&str>,
) -> Vec<VendorStore> {
    let items: HashMap<&str, &WfcdItem> = catalogue
        .items
        .iter()
        .map(|item| (item.unique_name.as_str(), item))
        .collect();
    let scanned = !holdings.quantities.is_empty();
    let held = |currency: &str| -> Option<i64> {
        if let Some(tag) = currency.strip_prefix("/_standing/") {
            return standing_for(store_for_tag(tag)?, standing, now)
                .map(|standing| standing.standing);
        }
        let counted = (currency.starts_with('/') && !currency.starts_with("/_"))
            || COUNTED.iter().any(|(key, _)| *key == currency);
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
        .filter(|vendor| vendor.id != "nightwave")
        .map(|vendor| from_catalogue(vendor, holdings, standing, now, &held))
        .collect();
    let mut nightwave = catalogue
        .vendors
        .iter()
        .filter(|vendor| vendor.id == "nightwave");
    let active = active_nightwave.and_then(|season| {
        nightwave
            .clone()
            .find(|shop| shop.season.as_deref() == Some(season))
    });
    if let Some(vendor) = active.or_else(|| nightwave.next()) {
        let mut store = from_catalogue(vendor, holdings, standing, now, &held);
        if active.is_none() {
            store.items.clear();
            store.stock_unverified = true;
        }
        stores.push(store);
    }

    for store in npc_syndicate_stores(catalogue, holdings, standing, now) {
        add_npc_offers(&mut stores, store);
    }

    for stock in rotating {
        let offers: Vec<VendorItem> = stock
            .offers
            .iter()
            .map(|offer| {
                vendor_item(
                    &rotating_offer(offer, &items, catalogue, &currency_name),
                    holdings,
                    &held,
                )
            })
            .collect();
        let is_varzia = stock.id == "varzia";
        stores.push(VendorStore {
            npc: Some(stock.name.clone()),
            id: stock.id,
            name: stock.name,
            group: ROTATING.to_string(),
            location: Some(stock.visit.location.clone()),
            availability: if is_varzia {
                ShopAvailability::Permanent
            } else {
                ShopAvailability::Rotating
            },
            stock_unverified: offers.is_empty(),
            items: offers,
            complete: 0,
            total: 0,
            visit: Some(stock.visit),
            syndicate: None,
            standing: None,
        });
    }
    for (id, name, location, availability) in [
        ("baro", "Baro Ki'Teer", None, ShopAvailability::Rotating),
        (
            "varzia",
            "Varzia",
            Some("Maroo's Bazaar (Mars)"),
            ShopAvailability::Permanent,
        ),
    ] {
        if !stores.iter().any(|store| store.id == id) {
            stores.push(VendorStore {
                id: id.into(),
                name: name.into(),
                npc: Some(name.into()),
                group: ROTATING.into(),
                location: location.map(str::to_string),
                availability,
                stock_unverified: true,
                items: Vec::new(),
                complete: 0,
                total: 0,
                visit: None,
                syndicate: None,
                standing: None,
            });
        }
    }

    stores.retain_mut(|store| {
        if store.availability == ShopAvailability::Unavailable
            || store.name.starts_with(UNIDENTIFIED_SHOP_PREFIX)
        {
            return false;
        }
        store
            .items
            .retain(|item| !item.name.starts_with(UNIDENTIFIED_ITEM_PREFIX));
        if store.items.is_empty() {
            store.stock_unverified = true;
            return store.group == ROTATING || store.id == "nightwave";
        }
        store.total = store.items.len() as u32;
        store.complete = store
            .items
            .iter()
            .filter(|item| item.status == OfferStatus::Complete)
            .count() as u32;
        true
    });
    stores
}

fn from_catalogue(
    vendor: &Vendor,
    holdings: &Holdings,
    standing: &Standing,
    now: i64,
    held: &dyn Fn(&str) -> Option<i64>,
) -> VendorStore {
    let own = vendor
        .syndicate
        .as_deref()
        .and_then(|store| standing_for(store, standing, now));
    let items = vendor
        .offers
        .iter()
        .map(|offer| {
            let mut item = vendor_item(offer, holdings, held);
            for price in &mut item.prices {
                if let Some(tag) = price.currency.strip_prefix("/_standing/") {
                    price.name = Some(store_for_tag(tag).map_or_else(
                        || format!("Standing · {tag}"),
                        |name| format!("{name} standing"),
                    ));
                }
            }
            if let (Some(tag), Some(rank)) = (offer.syndicate_tag.as_deref(), offer.rank_number) {
                let syndicate = store_for_tag(tag);
                item.rank = Some(
                    syndicate
                        .and_then(|name| rank_title(name, rank as i32))
                        .unwrap_or_else(|| "Required rank".into()),
                );
                let current = syndicate.and_then(|name| standing_for(name, standing, now));
                item.can_afford = match (item.can_afford, current) {
                    (Some(false), _) => Some(false),
                    (_, Some(current)) if current.rank < rank as i32 => Some(false),
                    (Some(true), Some(_)) => Some(true),
                    _ => None,
                };
            }
            item
        })
        .collect();
    VendorStore {
        id: vendor.id.clone(),
        name: vendor.name.clone(),
        group: vendor.group.clone(),
        npc: vendor.npc.clone(),
        location: vendor.location.clone(),
        syndicate: vendor.syndicate.clone(),
        availability: vendor.availability,
        stock_unverified: vendor.offers.is_empty(),
        items,
        complete: 0,
        total: 0,
        visit: None,
        standing: own,
    }
}

/// Adds a syndicate store's offers to the vendors of its NPCs: to the
/// vendor with the same id when the catalogue has one, else to a new vendor
/// in the hub's group. A merchant the table does not know becomes a vendor of
/// its own name.
fn add_npc_offers(stores: &mut Vec<VendorStore>, store: Store) {
    let Some((syndicate, group, npcs)) = NPC_STORES.iter().find(|(name, ..)| *name == store.name)
    else {
        return;
    };
    let currency = format!("/_standing/{syndicate}");
    let price_name = format!("{syndicate} standing");
    for item in store.items {
        let merchant = item.merchant.as_deref().or(match npcs {
            [(merchant, ..)] => Some(*merchant),
            _ => None,
        });
        let npc = npcs.iter().find(|(label, ..)| Some(*label) == merchant);
        let (id, name) = npc
            .map(|(_, id, name)| (id.to_string(), name.to_string()))
            .unwrap_or_else(|| {
                let name = merchant.unwrap_or("Unassigned merchant");
                (
                    format!("{}:{}", slug(syndicate), name),
                    format!("{syndicate} · {name}"),
                )
            });
        let index = match stores.iter().position(|s| s.id == id) {
            Some(index) => index,
            None => {
                stores.push(VendorStore {
                    id,
                    name,
                    npc: npc.map(|(_, _, name)| (*name).to_string()),
                    group: group.to_string(),
                    location: npc.map(|_| {
                        match *group {
                            "Cetus" => "Cetus, Earth",
                            "Fortuna" => "Fortuna, Venus",
                            "Necralisk" if *syndicate == "Necraloid" => {
                                "Necralisk, Deimos · Necraloid room"
                            }
                            "Necralisk" => "Necralisk, Deimos",
                            "Chrysalith" => "Chrysalith, Zariman",
                            _ => group,
                        }
                        .into()
                    }),
                    availability: npc
                        .map_or(ShopAvailability::Unknown, |_| ShopAvailability::Permanent),
                    stock_unverified: false,
                    items: Vec::new(),
                    complete: 0,
                    total: 0,
                    visit: None,
                    syndicate: None,
                    standing: None,
                });
                stores.len() - 1
            }
        };
        let vendor = &mut stores[index];
        vendor.syndicate = Some(syndicate.to_string());
        vendor.standing = store.standing.clone();
        vendor.items.push(standing_item(
            item,
            &currency,
            &price_name,
            store.standing.as_ref(),
        ));
    }
}

/// "Fisher Hai-Luk" → "fisher-hai-luk".
fn slug(name: &str) -> String {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// A syndicate offer as a vendor offer priced in the syndicate's standing.
fn standing_item(
    item: StoreItem,
    currency: &str,
    price_name: &str,
    standing: Option<&StoreStanding>,
) -> VendorItem {
    let mut prices: Vec<_> = item
        .standing
        .map(|price| VendorCost {
            currency: currency.to_string(),
            name: Some(price_name.to_string()),
            min: price,
            max: price,
            held: standing.map(|s| s.standing),
        })
        .into_iter()
        .collect();
    if let Some(credits) = item.credits {
        prices.push(VendorCost {
            currency: "/_currency/Credits".into(),
            name: Some("Credits".into()),
            min: credits,
            max: credits,
            held: None,
        });
    }
    VendorItem {
        unique_name: item.unique_name,
        name: item.name,
        category: item.category,
        owned: item.owned,
        result_unique: item.result_unique,
        result_owned: item.result_owned,
        status: item.status,
        quantity: item.quantity,
        prices,
        random_price: false,
        rotates: false,
        purchase_limit: None,
        rank: Some(item.rank),
        rank_number: item.rank_number,
        can_afford: item.can_buy,
    }
}

/// A rotating offer with its inventory path, including unnamed items.
fn rotating_offer(
    offer: &RotatingOffer,
    items: &HashMap<&str, &WfcdItem>,
    catalogue: &Catalogue,
    currency_name: &dyn Fn(&str) -> Option<String>,
) -> VendorOffer {
    let unique = offer.unique_name.as_str();
    let (name, category) = match items.get(unique) {
        Some(item) => (item.name.clone(), item.category.clone()),
        None => catalogue.blueprint_names.get(unique).map_or_else(
            || {
                (
                    format!("{UNIDENTIFIED_ITEM_PREFIX}{unique}"),
                    "Unknown".into(),
                )
            },
            |(name, _)| (name.clone(), "Blueprints".into()),
        ),
    };
    VendorOffer {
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
        syndicate_tag: None,
        rank_number: None,
    }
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
    let can_afford = if prices.is_empty() || offer.random_price {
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
        rank: None,
        rank_number: offer.rank_number,
        can_afford,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use hexdesk_catalogue::{FetchResult, Vendor};

    use super::*;

    /// The vendors without any standing read.
    fn join(
        catalogue: &Catalogue,
        holdings: &Holdings,
        rotating: Vec<RotatingStock>,
    ) -> Vec<VendorStore> {
        vendor_stores(catalogue, holdings, &Standing::default(), 0, rotating, None)
    }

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
            syndicate_tag: None,
            rank_number: None,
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
                    group: "Relays".into(),
                    npc: Some("Teshin".into()),
                    location: Some("Relays · Conclave enclave".into()),
                    syndicate: None,
                    availability: ShopAvailability::Permanent,
                    season: None,
                    offers,
                }],
                weapon_dispositions: HashMap::new(),
                nightwave_challenges: HashMap::new(),
                reward_tables: HashMap::new(),
                currency_bundles: HashMap::new(),
                bounty_challenges: HashMap::new(),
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
                offers_seen: Some(7),
                offers_current: true,
            },
            offers,
        }
    }

    #[test]
    fn an_offer_shows_what_is_owned_and_whether_it_is_affordable() {
        let mut arms = offer(ARMS_BP, vec![price(ESSENCE, "Steel Essence", 15, 15)]);
        arms.result_unique = Some(ARMS.into());
        let stores = join(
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
        let stores = join(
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
        let scanned = join(
            &catalogue(offers.clone()),
            &holdings(&[(ESSENCE, 1)]),
            Vec::new(),
        );
        let afford: Vec<Option<bool>> = scanned[0].items.iter().map(|i| i.can_afford).collect();
        assert_eq!(afford, [Some(false), None, None]);
        assert_eq!(scanned[0].items[1].prices[0].held, None);

        let unscanned = join(&catalogue(offers), &Holdings::default(), Vec::new());
        assert!(unscanned[0].items.iter().all(|i| i.can_afford.is_none()));
        assert_eq!(unscanned[0].items[0].prices[0].held, None);
    }

    #[test]
    fn unidentified_offers_and_archived_or_empty_shops_stay_out_of_inventory() {
        let known = offer(ARMS_BP, vec![price(ESSENCE, "Steel Essence", 15, 15)]);
        let mut unknown = offer("/Lotus/Test", Vec::new());
        unknown.name = format!("{UNIDENTIFIED_ITEM_PREFIX}{}", unknown.unique_name);
        let mut catalogue = catalogue(vec![known.clone(), unknown.clone()]);
        let mut maroo = catalogue.vendors[0].clone();
        maroo.id = "maroo".into();
        maroo.offers = vec![unknown];
        let mut archived = catalogue.vendors[0].clone();
        archived.id = "scarlet-spear".into();
        archived.availability = ShopAvailability::Unavailable;
        let mut unidentified = catalogue.vendors[0].clone();
        unidentified.id = "manifest:test".into();
        unidentified.name = format!("{UNIDENTIFIED_SHOP_PREFIX}Test");
        unidentified.availability = ShopAvailability::EventOnly;
        catalogue.vendors.extend([maroo, archived, unidentified]);

        let stores = join(&catalogue, &holdings(&[(ESSENCE, 1)]), Vec::new());
        let visible_ids: Vec<_> = stores.iter().map(|store| store.id.as_str()).collect();
        assert_eq!(visible_ids, ["teshin", "baro", "varzia"]);
        assert_eq!(stores[0].total, 1);
        assert_eq!(stores[0].items[0].unique_name, known.unique_name);
        assert_eq!(stores[0].items[0].can_afford, Some(false));
        assert_eq!(catalogue.vendors[0].offers.len(), 2);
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
        let stores = join(
            &catalogue(Vec::new()),
            &holdings(&[(DUCATS, 400), ("/_currency/Credits", 200_000), (CHAMBER, 1)]),
            vec![stock(offers)],
        );
        let baro = stores
            .iter()
            .find(|store| store.id == "baro")
            .expect("Baro's store");
        assert_eq!(
            (baro.group.as_str(), baro.total, baro.complete),
            (ROTATING, 2, 1)
        );
        assert_eq!(baro.visit.as_ref().and_then(|v| v.offers_seen), Some(7));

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
    fn nightwave_shows_only_the_confirmed_affiliations_stock() {
        let mut catalogue = catalogue(Vec::new());
        for (tag, item) in [
            ("RadioLegionIntermission16Syndicate", ARMS_BP),
            ("RadioLegionIntermission17Syndicate", CHAMBER),
        ] {
            catalogue.vendors.push(Vendor {
                id: "nightwave".into(),
                name: "Nightwave".into(),
                group: "Menus".into(),
                npc: None,
                location: Some("Nightwave menu".into()),
                syndicate: Some("Nightwave".into()),
                availability: ShopAvailability::Rotating,
                season: Some(tag.into()),
                offers: vec![offer(item, Vec::new())],
            });
        }
        let stock = |tag| {
            vendor_stores(
                &catalogue,
                &Holdings::default(),
                &Standing::default(),
                0,
                Vec::new(),
                tag,
            )
            .into_iter()
            .find(|shop| shop.id == "nightwave")
            .unwrap()
        };
        let active = stock(Some("RadioLegionIntermission16Syndicate"));
        assert_eq!(active.items[0].unique_name, ARMS_BP);
        assert!(!active.stock_unverified);
        let unknown = stock(Some("RadioLegionIntermission18Syndicate"));
        assert!(unknown.items.is_empty());
        assert!(unknown.stock_unverified);
    }

    #[test]
    fn an_unnamed_rotating_offer_is_hidden_but_its_visit_remains() {
        let offers = vec![RotatingOffer {
            unique_name: "/Lotus/Types/StoreItems/Packages/Unknown".into(),
            prices: vec![(DUCATS.into(), 100)],
        }];
        let stores = join(
            &catalogue(Vec::new()),
            &Holdings::default(),
            vec![stock(offers)],
        );
        let baro = stores.iter().find(|shop| shop.id == "baro").unwrap();
        assert!(baro.items.is_empty());
        assert!(baro.stock_unverified);
        assert!(baro.visit.is_some());
    }

    fn syndicate_offer(
        unique_name: &str,
        tier: &str,
        standing: u32,
    ) -> hexdesk_catalogue::SyndicateOffer {
        hexdesk_catalogue::SyndicateOffer {
            unique_name: unique_name.into(),
            name: unique_name.trim_start_matches('/').into(),
            category: "Misc".into(),
            image_name: None,
            tier: tier.into(),
            ducats: None,
            result_unique: None,
            standing: Some(standing),
            credits: None,
            rank_number: None,
            quantity: 1,
        }
    }

    /// Ostron with offers of Hai-Luk, Hok and a merchant the table does not
    /// know, Steel Meridian, and Hai-Luk's own platinum offer.
    fn with_ostron() -> Catalogue {
        let mut catalogue = catalogue(Vec::new());
        catalogue.syndicate_catalog = HashMap::from([
            (
                "Ostron".to_string(),
                vec![
                    syndicate_offer("/Spear", "(Fisher Hai-Luk), Neutral", 500),
                    syndicate_offer("/Bait", "(Fisher Hai-Luk), Kin", 5_000),
                    syndicate_offer("/Zaw", "(Hok), Offworlder", 1_000),
                    syndicate_offer("/New", "(Someone New), Neutral", 100),
                ],
            ),
            (
                "Steel Meridian".to_string(),
                vec![syndicate_offer("/Steel", "Brave", 1_000)],
            ),
        ]);
        catalogue.vendors.push(Vendor {
            id: "hai-luk".into(),
            name: "Fisher Hai-Luk".into(),
            group: "Cetus".into(),
            npc: Some("Fisher Hai-Luk".into()),
            location: Some("Cetus, Earth".into()),
            syndicate: Some("Ostron".into()),
            availability: ShopAvailability::Permanent,
            season: None,
            offers: vec![offer(
                "/Fish",
                vec![price("/_currency/Platinum", "Platinum", 5, 10)],
            )],
        });
        catalogue
    }

    fn ostron_standing(standing: i64, rank: i32) -> Standing {
        Standing {
            syndicates: [(
                "CetusSyndicate".to_string(),
                hexdesk_model::SyndicateStanding { standing, rank },
            )]
            .into(),
            read_at: Some(1),
            ..Standing::default()
        }
    }

    #[test]
    fn an_npc_sells_its_standing_offers_next_to_its_own() {
        let stores = vendor_stores(
            &with_ostron(),
            &Holdings::default(),
            &ostron_standing(2_000, 3),
            2,
            Vec::new(),
            None,
        );
        let hai_luk = stores.iter().find(|s| s.id == "hai-luk").expect("Hai-Luk");
        let names: Vec<&str> = hai_luk
            .items
            .iter()
            .map(|i| i.unique_name.as_str())
            .collect();
        assert_eq!(names, ["/Fish", "/Spear", "/Bait"]);
        assert_eq!(hai_luk.syndicate.as_deref(), Some("Ostron"));
        assert_eq!(
            hai_luk.standing.as_ref().map(|s| (s.standing, s.rank)),
            Some((2_000, 3))
        );

        let spear = &hai_luk.items[1];
        assert_eq!(
            spear.prices,
            [VendorCost {
                currency: "/_standing/Ostron".into(),
                name: Some("Ostron standing".into()),
                min: 500,
                max: 500,
                held: Some(2_000),
            }]
        );
        assert_eq!(
            (spear.rank.as_deref(), spear.rank_number),
            (Some("Neutral"), Some(0))
        );
        assert_eq!(spear.can_afford, Some(true));
        // Rank 5 is above the player's rank 3, so it cannot be bought yet.
        assert_eq!(hai_luk.items[2].can_afford, Some(false));
    }

    #[test]
    fn npcs_without_a_catalogue_vendor_join_their_hub() {
        let stores = join(&with_ostron(), &Holdings::default(), Vec::new());
        let hok = stores.iter().find(|s| s.id == "hok").expect("Hok");
        assert_eq!(
            (hok.name.as_str(), hok.group.as_str(), hok.total),
            ("Hok", "Cetus", 1)
        );
        assert_eq!(hok.standing, None, "no scan read the standing");
        assert_eq!(hok.location.as_deref(), Some("Cetus, Earth"));
        let new = stores
            .iter()
            .find(|s| s.id == "ostron:Someone New")
            .expect("a merchant the table lacks");
        assert_eq!(
            (new.name.as_str(), new.group.as_str()),
            ("Ostron · Someone New", "Cetus")
        );
        assert_eq!(new.availability, ShopAvailability::Unknown);
        assert!(new.location.is_none());
        assert!(stores
            .iter()
            .all(|s| s.syndicate.as_deref() != Some("Steel Meridian")));
    }

    #[test]
    fn the_syndicates_tab_leaves_the_npc_syndicates_out() {
        let names: Vec<String> = crate::syndicate_stores(
            &with_ostron(),
            &Holdings::default(),
            &Standing::default(),
            0,
        )
        .into_iter()
        .map(|s| s.name)
        .collect();
        assert_eq!(names, ["Steel Meridian"]);
    }

    #[test]
    fn every_npc_has_a_unique_vendor_id() {
        let mut ids = std::collections::HashSet::new();
        for (_, _, npcs) in NPC_STORES {
            for (_, id, _) in *npcs {
                assert!(ids.insert(*id), "{id} is listed twice");
            }
        }
    }
}
