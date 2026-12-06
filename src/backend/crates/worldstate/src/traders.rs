//! What Baro Ki'Teer and Varzia sell, read from the worldstate and remembered
//! between visits.
//!
//! Baro's offers are in the worldstate only while he is at a relay, and either
//! trader's list can arrive broken. [`TraderMemory`] keeps the last valid,
//! non-empty offers of each, so they can be shown while the trader is away
//! and after a restart.

use hexdesk_model::{Bounds, ItemId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::check::AnswerError;

/// Orokin Ducats, as the inventory holds them.
pub const DUCATS: &str = "/Lotus/Types/Items/MiscItems/PrimeBucks";
/// Aya, as the inventory holds them.
pub const AYA: &str = "/Lotus/Types/Items/MiscItems/SchismKey";
pub const CREDITS: &str = "/_currency/Credits";
/// Regal Aya is bought, not found, and has no inventory path.
pub const REGAL_AYA: &str = "/_currency/RegalAya";

/// How many offers one visit may plausibly list.
const OFFERS: Bounds = Bounds::new(1, 500);
/// The most ducats or Aya one item can plausibly cost.
const MAX_PRIME_PRICE: u64 = 10_000;
/// The most credits one item can plausibly cost.
const MAX_CREDITS: u64 = 100_000_000;

/// A trader that visits for a while and sells from a list in the worldstate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Trader {
    /// Baro Ki'Teer, the Void Trader.
    Baro,
    /// Varzia, of Prime Resurgence.
    Varzia,
}

/// One visit of a trader and what was on sale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraderVisit {
    pub trader: Trader,
    /// Unix milliseconds.
    pub activation_ms: i64,
    pub expiry_ms: i64,
    /// The worldstate node id of the relay.
    pub node: String,
    pub offers: Vec<TraderOffer>,
    /// Unix seconds of the first worldstate these offers were read from.
    pub seen: i64,
}

/// One item on sale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraderOffer {
    pub unique_name: String,
    /// What one purchase costs, all parts together.
    pub prices: Vec<TraderPrice>,
}

/// One part of a price.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraderPrice {
    /// The item path of the currency, or one of the `/_currency/` keys.
    pub currency: String,
    pub amount: u32,
}

/// The last valid offers of each trader.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TraderMemory {
    pub baro: Option<TraderVisit>,
    pub varzia: Option<TraderVisit>,
}

impl TraderMemory {
    /// The memory a stored file holds; empty when it does not parse or holds
    /// a visit that would not pass the worldstate checks.
    pub fn from_stored(bytes: &[u8]) -> TraderMemory {
        let Ok(memory) = serde_json::from_slice::<TraderMemory>(bytes) else {
            return TraderMemory::default();
        };
        let plausible = |visit: &Option<TraderVisit>, trader| {
            visit.as_ref().is_none_or(|v| {
                v.trader == trader && OFFERS.check("offers", v.offers.len()).is_ok()
            })
        };
        if plausible(&memory.baro, Trader::Baro) && plausible(&memory.varzia, Trader::Varzia) {
            memory
        } else {
            TraderMemory::default()
        }
    }

    pub fn get(&self, trader: Trader) -> Option<&TraderVisit> {
        match trader {
            Trader::Baro => self.baro.as_ref(),
            Trader::Varzia => self.varzia.as_ref(),
        }
    }

    /// The memory after reading `raw`, a checked worldstate, or `None` when
    /// it adds nothing new. A visit replaces the remembered one only when its
    /// offers pass the checks and are not empty; a refused list is returned
    /// with its reason and leaves the remembered visit in place.
    pub fn remember(&self, raw: &Value) -> (Option<TraderMemory>, Vec<(Trader, AnswerError)>) {
        let seen = raw["Time"].as_i64().unwrap_or(0);
        let mut next = self.clone();
        let mut refused = Vec::new();
        for trader in [Trader::Baro, Trader::Varzia] {
            match read_visit(raw, trader, seen) {
                Ok(Some(visit)) => {
                    let slot = match trader {
                        Trader::Baro => &mut next.baro,
                        Trader::Varzia => &mut next.varzia,
                    };
                    // The same offers seen again are not news.
                    if slot.as_ref().is_none_or(|old| {
                        old.offers != visit.offers || old.activation_ms != visit.activation_ms
                    }) {
                        *slot = Some(visit);
                    }
                }
                Ok(None) => {}
                Err(error) => refused.push((trader, error)),
            }
        }
        let changed = next != *self;
        (changed.then_some(next), refused)
    }
}

/// The trader's visit in `raw` with its offers; `None` when the trader is
/// not listed or lists nothing on sale.
fn read_visit(raw: &Value, trader: Trader, seen: i64) -> Result<Option<TraderVisit>, AnswerError> {
    let Some(entry) = entry_of(raw, trader) else {
        return Ok(None);
    };
    let mut items: Vec<&Value> = Vec::new();
    for field in ["Manifest", "EvergreenManifest"] {
        match &entry[field] {
            Value::Null => {}
            Value::Array(list) => items.extend(list),
            _ => return Err(AnswerError::Shape("a trader manifest")),
        }
    }
    if items.is_empty() {
        return Ok(None);
    }
    let activation_ms = date_ms(&entry["Activation"]);
    let expiry_ms = date_ms(&entry["Expiry"]);
    let (Some(activation_ms), Some(expiry_ms)) = (activation_ms, expiry_ms) else {
        return Err(AnswerError::Shape("a trader visit with its dates"));
    };
    if activation_ms >= expiry_ms {
        return Err(AnswerError::Shape(
            "a trader visit that ends after it starts",
        ));
    }
    let mut offers: Vec<TraderOffer> = Vec::with_capacity(items.len());
    let mut invalid = 0;
    for item in &items {
        match read_offer(item, trader) {
            Some(offer) => {
                if !offers.iter().any(|o| o.unique_name == offer.unique_name) {
                    offers.push(offer);
                }
            }
            None => invalid += 1,
        }
    }
    if invalid * 100 > items.len() {
        return Err(AnswerError::Records {
            what: "trader offers",
            invalid,
            total: items.len(),
        });
    }
    OFFERS
        .check("trader offers", offers.len())
        .map_err(AnswerError::Count)?;
    Ok(Some(TraderVisit {
        trader,
        activation_ms,
        expiry_ms,
        node: entry["Node"].as_str().unwrap_or_default().to_string(),
        offers,
        seen,
    }))
}

/// The trader's entry in `raw`: the first of its list.
fn entry_of(raw: &Value, trader: Trader) -> Option<&Value> {
    let list = match trader {
        Trader::Baro => "VoidTraders",
        Trader::Varzia => "PrimeVaultTraders",
    };
    raw[list].as_array().and_then(|a| a.first())
}

/// When a trader is around, whether or not the worldstate lists its offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraderSchedule {
    /// The current or next visit, in Unix milliseconds.
    pub activation_ms: i64,
    pub expiry_ms: i64,
    /// The worldstate node id of the relay.
    pub node: String,
}

/// The trader's current or next visit in `raw`; `None` when the trader is
/// not listed or its dates are not valid.
pub fn schedule(raw: &Value, trader: Trader) -> Option<TraderSchedule> {
    let entry = entry_of(raw, trader)?;
    let activation_ms = date_ms(&entry["Activation"])?;
    let expiry_ms = date_ms(&entry["Expiry"])?;
    (activation_ms < expiry_ms).then(|| TraderSchedule {
        activation_ms,
        expiry_ms,
        node: entry["Node"].as_str().unwrap_or_default().to_string(),
    })
}

/// A MongoDB extended JSON date, `{"$date":{"$numberLong":"..."}}`, in Unix
/// milliseconds.
fn date_ms(value: &Value) -> Option<i64> {
    value["$date"]["$numberLong"]
        .as_str()?
        .parse::<i64>()
        .ok()
        .filter(|ms| *ms > 0)
}

fn price(value: &Value, min: u64, max: u64) -> Option<u32> {
    value
        .as_u64()
        .filter(|n| (min..=max).contains(n))
        .and_then(|n| u32::try_from(n).ok())
}

/// One offer, or `None` when it lacks a path or a plausible price.
fn read_offer(item: &Value, trader: Trader) -> Option<TraderOffer> {
    let path = item["ItemType"].as_str().filter(|p| p.starts_with('/'))?;
    // Both traders price in a premium and a regular currency: Baro in ducats
    // and credits, Varzia in Regal Aya and Aya. An item can carry either or
    // both; Varzia's relics have only a regular price.
    let (premium, regular, regular_max) = match trader {
        Trader::Baro => (DUCATS, CREDITS, MAX_CREDITS),
        Trader::Varzia => (REGAL_AYA, AYA, MAX_PRIME_PRICE),
    };
    let mut prices = Vec::new();
    for (field, currency, max) in [
        ("PrimePrice", premium, MAX_PRIME_PRICE),
        ("RegularPrice", regular, regular_max),
    ] {
        let value = &item[field];
        if value.is_null() {
            continue;
        }
        let amount = price(value, 0, max)?;
        if amount > 0 {
            prices.push(TraderPrice {
                currency: currency.to_string(),
                amount,
            });
        }
    }
    if prices.is_empty() {
        return None;
    }
    Some(TraderOffer {
        unique_name: ItemId::from_path(path).as_str().to_string(),
        prices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn date(ms: i64) -> Value {
        json!({ "$date": { "$numberLong": ms.to_string() } })
    }

    fn baro(manifest: Value) -> Value {
        json!({
            "Time": 1_800_000_000,
            "VoidTraders": [{
                "Activation": date(1_000), "Expiry": date(2_000),
                "Node": "MercuryHUB", "Manifest": manifest,
            }],
        })
    }

    fn sale(path: &str, ducats: Value, credits: Value) -> Value {
        json!({ "ItemType": path, "PrimePrice": ducats, "RegularPrice": credits })
    }

    fn primed_chamber() -> Value {
        sale(
            "/Lotus/StoreItems/Upgrades/Mods/Rifle/Expert/WeaponDamageAmountModExpert",
            json!(350),
            json!(110_000),
        )
    }

    #[test]
    fn a_visit_keeps_its_offers_prices_and_node() {
        let (memory, refused) = TraderMemory::default().remember(&baro(json!([primed_chamber()])));
        assert!(refused.is_empty());
        let visit = memory.expect("a new visit").baro.expect("Baro's visit");
        assert_eq!(
            visit,
            TraderVisit {
                trader: Trader::Baro,
                activation_ms: 1_000,
                expiry_ms: 2_000,
                node: "MercuryHUB".into(),
                offers: vec![TraderOffer {
                    unique_name: "/Lotus/Upgrades/Mods/Rifle/Expert/WeaponDamageAmountModExpert"
                        .into(),
                    prices: vec![
                        TraderPrice {
                            currency: DUCATS.into(),
                            amount: 350
                        },
                        TraderPrice {
                            currency: CREDITS.into(),
                            amount: 110_000
                        },
                    ],
                }],
                seen: 1_800_000_000,
            }
        );
    }

    #[test]
    fn varzia_prices_in_regal_aya_and_aya_from_both_lists() {
        let raw = json!({
            "Time": 1,
            "PrimeVaultTraders": [{
                "Activation": date(1_000), "Expiry": date(2_000), "Node": "TradeHUB1",
                "Manifest": [
                    { "ItemType": "/Lotus/Types/StoreItems/Packages/MegaPrimeVault/MPVHydroidPrimeSinglePack", "PrimePrice": 6 },
                    { "ItemType": "/Lotus/StoreItems/Types/Game/Projections/T1VoidProjectionA", "RegularPrice": 1 },
                ],
                "EvergreenManifest": [{ "ItemType": "/Lotus/StoreItems/Weapons/Tenno/Rifle/BratonPrime", "PrimePrice": 1 }],
            }],
        });
        let visit = TraderMemory::default()
            .remember(&raw)
            .0
            .and_then(|m| m.varzia)
            .expect("Varzia's visit");
        let prices: Vec<(&str, u32)> = visit
            .offers
            .iter()
            .map(|o| (o.prices[0].currency.as_str(), o.prices[0].amount))
            .collect();
        assert_eq!(prices, [(REGAL_AYA, 6), (AYA, 1), (REGAL_AYA, 1)]);
    }

    #[test]
    fn a_recorded_worldstate_gives_every_offer_of_varzia() {
        let raw: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/baseline/worldstate/worldState.json"
        ))
        .unwrap();
        let (memory, refused) = TraderMemory::default().remember(&raw);
        assert!(refused.is_empty(), "{refused:?}");
        let memory = memory.expect("Varzia is listed");
        assert_eq!(memory.varzia.expect("Varzia's visit").offers.len(), 104);
        assert!(memory.baro.is_none(), "Baro is away in the recording");
    }

    #[test]
    fn an_offer_needs_a_price_above_zero() {
        let item = |ducats: Value, credits: Value| sale("/Lotus/StoreItems/A", ducats, credits);
        let credits_only = TraderMemory::default()
            .remember(&baro(json!([item(json!(null), json!(5000))])))
            .0
            .and_then(|m| m.baro)
            .expect("a visit");
        assert_eq!(
            credits_only.offers[0].prices,
            [TraderPrice {
                currency: CREDITS.into(),
                amount: 5000
            }]
        );
        let (next, refused) =
            TraderMemory::default().remember(&baro(json!([item(json!(0), json!(0))])));
        assert!(next.is_none());
        assert_eq!(refused.len(), 1);
    }

    #[test]
    fn an_away_trader_leaves_the_remembered_offers() {
        let memory = TraderMemory::default()
            .remember(&baro(json!([primed_chamber()])))
            .0
            .expect("a visit");
        let mut away = baro(json!(null));
        away["VoidTraders"][0]
            .as_object_mut()
            .unwrap()
            .remove("Manifest");
        for raw in [
            away,
            baro(json!([])),
            json!({ "Time": 1, "VoidTraders": [] }),
        ] {
            let (next, refused) = memory.remember(&raw);
            assert!(next.is_none(), "{raw}");
            assert!(refused.is_empty());
        }
    }

    #[test]
    fn a_broken_list_is_refused_and_the_remembered_offers_stay() {
        let memory = TraderMemory::default()
            .remember(&baro(json!([primed_chamber()])))
            .0
            .expect("a visit");
        let item = |ducats: Value, credits: Value| sale("/Lotus/StoreItems/A", ducats, credits);
        for manifest in [
            json!([item(json!("350"), json!(0))]),
            json!([item(json!(-5), json!(0))]),
            json!([item(json!(99_999), json!(0))]),
            json!([item(json!(5), json!("lots"))]),
            json!([{ "ItemType": 5, "PrimePrice": 5 }]),
            json!([sale("A", json!(5), json!(0))]),
            json!({ "ItemType": "/A" }),
            json!(vec![primed_chamber(); 600]
                .into_iter()
                .enumerate()
                .map(|(i, _)| sale(&format!("/Lotus/StoreItems/{i}"), json!(5), json!(0)))
                .collect::<Vec<_>>()),
        ] {
            let (next, refused) = memory.remember(&baro(manifest.clone()));
            assert!(next.is_none(), "{manifest}");
            assert_eq!(refused.len(), 1, "{manifest}");
        }
    }

    #[test]
    fn an_away_trader_still_has_a_schedule() {
        let raw = baro(json!(null));
        assert_eq!(
            schedule(&raw, Trader::Baro),
            Some(TraderSchedule {
                activation_ms: 1_000,
                expiry_ms: 2_000,
                node: "MercuryHUB".into()
            })
        );
        assert_eq!(schedule(&raw, Trader::Varzia), None);
        let mut broken = raw.clone();
        broken["VoidTraders"][0]["Expiry"] = date(500);
        assert_eq!(schedule(&broken, Trader::Baro), None);
    }

    #[test]
    fn a_visit_without_valid_dates_is_refused() {
        for (activation, expiry) in [(json!(null), date(2_000)), (date(3_000), date(2_000))] {
            let mut raw = baro(json!([primed_chamber()]));
            raw["VoidTraders"][0]["Activation"] = activation;
            raw["VoidTraders"][0]["Expiry"] = expiry;
            let (next, refused) = TraderMemory::default().remember(&raw);
            assert!(next.is_none());
            assert_eq!(refused.len(), 1);
        }
    }

    #[test]
    fn the_same_offers_again_change_nothing() {
        let raw = baro(json!([primed_chamber(), primed_chamber()]));
        let memory = TraderMemory::default().remember(&raw).0.expect("a visit");
        assert_eq!(memory.baro.as_ref().unwrap().offers.len(), 1);
        let mut later = raw.clone();
        later["Time"] = json!(1_800_000_055);
        assert!(memory.remember(&later).0.is_none());
    }

    #[test]
    fn the_memory_survives_a_round_trip_and_refuses_a_bad_file() {
        let memory = TraderMemory::default()
            .remember(&baro(json!([primed_chamber()])))
            .0
            .expect("a visit");
        let bytes = serde_json::to_vec(&memory).unwrap();
        assert_eq!(TraderMemory::from_stored(&bytes), memory);

        let mut swapped = memory.clone();
        swapped.varzia = swapped.baro.take();
        let mut emptied = memory.clone();
        emptied.baro.as_mut().unwrap().offers.clear();
        for bad in [
            b"{ not json".to_vec(),
            serde_json::to_vec(&swapped).unwrap(),
            serde_json::to_vec(&emptied).unwrap(),
        ] {
            assert_eq!(TraderMemory::from_stored(&bad), TraderMemory::default());
        }
    }
}
