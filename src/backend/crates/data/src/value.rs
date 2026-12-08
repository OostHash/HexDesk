//! What prime parts and sets fetch: the market price against the ducats
//! Baro Ki'Teer pays, and a set sold whole against its parts sold one by
//! one.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Deserializer, Serialize};

use crate::SetSummary;

/// The ducat values prime parts have: common 15 and 25, uncommon 45 and
/// 65, rare 100.
pub const DUCAT_TIERS: [u32; 5] = [15, 25, 45, 65, 100];

/// Ten ducats per platinum, rounded up: a common rule of thumb among
/// traders for when Baro Ki'Teer beats warframe.market.
const DEFAULT_SELL_FROM: [u32; 5] = [2, 3, 5, 7, 10];

/// The lowest and highest sell-from price the player can set.
pub const SELL_FROM_RANGE: (u32, u32) = (1, 999);

/// Per ducat value, the price from which a part is better sold than traded
/// for ducats. Serialized as ducat value → platinum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SellFrom([u32; 5]);

impl Default for SellFrom {
    fn default() -> SellFrom {
        SellFrom(DEFAULT_SELL_FROM)
    }
}

impl Serialize for SellFrom {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let map: BTreeMap<u32, u32> = DUCAT_TIERS.into_iter().zip(self.0).collect();
        map.serialize(serializer)
    }
}

/// One stored price as the settings file may hold it.
#[derive(Deserialize)]
#[serde(untagged)]
enum Stored {
    Number(f64),
    Text(String),
    Other(serde::de::IgnoredAny),
}

impl Stored {
    fn price(&self) -> Option<u32> {
        let n = match self {
            Stored::Number(n) => *n,
            Stored::Text(t) if !t.trim().is_empty() => t.trim().parse().ok()?,
            _ => return None,
        };
        n.is_finite().then(|| clamp_price(n))
    }
}

/// A price rounded to whole platinum and kept within [`SELL_FROM_RANGE`].
fn clamp_price(n: f64) -> u32 {
    let (min, max) = SELL_FROM_RANGE;
    n.round().clamp(f64::from(min), f64::from(max)) as u32
}

impl SellFrom {
    /// The stored `sellFrom` setting, ducat value → platinum, with the
    /// default for every value that is missing or not a number, and for all
    /// of them when the setting is not an object. A number is
    /// rounded and kept within [`SELL_FROM_RANGE`].
    pub fn from_setting<'de, D: Deserializer<'de>>(setting: D) -> SellFrom {
        let stored = HashMap::<String, Stored>::deserialize(setting).unwrap_or_default();
        SellFrom::from_stored(stored)
    }

    fn from_stored(stored: HashMap<String, Stored>) -> SellFrom {
        let mut table = DEFAULT_SELL_FROM;
        for (slot, tier) in table.iter_mut().zip(DUCAT_TIERS) {
            if let Some(price) = stored.get(&tier.to_string()).and_then(Stored::price) {
                *slot = price;
            }
        }
        SellFrom(table)
    }

    /// The price from which a part of `ducats` is better sold; the nearest
    /// ducat value counts for other values, the lower one on a tie.
    pub fn for_ducats(&self, ducats: u32) -> u32 {
        let mut best = 0;
        for (i, tier) in DUCAT_TIERS.iter().enumerate() {
            if tier.abs_diff(ducats) < DUCAT_TIERS[best].abs_diff(ducats) {
                best = i;
            }
        }
        self.0[best]
    }
}

/// The better way to get rid of a copy of a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Deal {
    /// Sell it on the market: it fetches at least the sell-from price.
    Plat,
    /// Trade it for ducats: it fetches less.
    Ducats,
}

/// The better way to sell a complete set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Best {
    Set,
    Parts,
}

/// What one part of a set fetches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartValue {
    pub unique_name: String,
    /// The market price; `None` when not known yet.
    pub price: Option<u32>,
    /// The price from which the part is better sold; `None` without ducats.
    pub sell_from: Option<u32>,
    /// `None` when the price or the ducats are unknown.
    pub better: Option<Deal>,
}

/// What one set's worth of owned parts fetches. Copies above what one set
/// needs are left out, so a complete set compares like for like with the
/// set price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetValue {
    /// The market price of the whole set.
    pub set: Option<u32>,
    /// The owned parts sold one by one; `None` when an owned part has no
    /// price.
    pub parts: Option<u64>,
    /// Ducats of the same parts.
    pub ducats: u64,
    /// The better way to sell; only for a complete set with both prices
    /// known.
    pub best: Option<Best>,
    /// The most platinum the owned parts fetch; `None` when unknown.
    pub top: Option<u64>,
    /// A copy above what one set needs is better traded for ducats.
    pub ducat_spares: bool,
    pub part_values: Vec<PartValue>,
}

/// Whether a copy is better sold or traded for ducats, and the price that
/// decides it.
pub fn better_deal(
    ducats: Option<u32>,
    price: Option<u32>,
    sell_from: &SellFrom,
) -> (Option<u32>, Option<Deal>) {
    let from = ducats.filter(|d| *d > 0).map(|d| sell_from.for_ducats(d));
    let better = match (price, from) {
        (Some(price), Some(from)) if price >= from => Some(Deal::Plat),
        (Some(_), Some(_)) => Some(Deal::Ducats),
        _ => None,
    };
    (from, better)
}

/// The market slugs to look up prices for, in order: sets with a part
/// owned first, each set before its parts, every slug once.
pub fn price_queue_order(sets: &[SetSummary]) -> Vec<String> {
    let mut owned = Vec::new();
    let mut rest = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for set in sets {
        let target = if set.owned_parts > 0 {
            &mut owned
        } else {
            &mut rest
        };
        let slugs = std::iter::once(set.set_market_slug.as_ref())
            .chain(set.parts.iter().map(|p| p.summary.market_slug.as_ref()));
        for slug in slugs.flatten() {
            if seen.insert(slug.clone()) {
                target.push(slug.clone());
            }
        }
    }
    owned.extend(rest);
    owned
}

/// What every set fetches, by set name. `prices` holds the current price
/// of each market slug; a `None` price is not known.
pub fn set_values(
    sets: &[SetSummary],
    prices: &HashMap<String, Option<u32>>,
    sell_from: &SellFrom,
) -> HashMap<String, SetValue> {
    let price_of = |slug: Option<&String>| slug.and_then(|s| prices.get(s).copied().flatten());
    sets.iter()
        .map(|set| {
            let mut parts: Option<u64> = Some(0);
            let mut ducats: u64 = 0;
            let mut ducat_spares = false;
            let mut part_values = Vec::with_capacity(set.parts.len());
            for part in &set.parts {
                let item_ducats = part.summary.item.ducats;
                let price = price_of(part.summary.market_slug.as_ref());
                let (from, better) = better_deal(item_ducats, price, sell_from);
                ducat_spares |= part.spare > 0 && better == Some(Deal::Ducats);
                part_values.push(PartValue {
                    unique_name: part.summary.item.unique_name.clone(),
                    price,
                    sell_from: from,
                    better,
                });
                let copies = u64::try_from(part.in_set).unwrap_or(0);
                if copies == 0 {
                    continue;
                }
                ducats += u64::from(item_ducats.unwrap_or(0)) * copies;
                parts = parts
                    .zip(price)
                    .map(|(total, p)| total + u64::from(p) * copies);
            }
            let whole = price_of(set.set_market_slug.as_ref());
            let best = match (set.complete, whole, parts) {
                (true, Some(whole), Some(parts)) => Some(if u64::from(whole) >= parts {
                    Best::Set
                } else {
                    Best::Parts
                }),
                _ => None,
            };
            let top = if set.complete {
                match best {
                    Some(Best::Set) => whole.map(u64::from),
                    Some(Best::Parts) => parts,
                    None => whole.map(u64::from).or(parts),
                }
            } else {
                parts
            };
            let value = SetValue {
                set: whole,
                parts,
                ducats,
                best,
                top,
                ducat_spares,
                part_values,
            };
            (set.name.clone(), value)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde::de::value::{Error, MapDeserializer, UnitDeserializer};

    use super::*;
    use crate::{ItemSummary, SetPart};
    use hexdesk_catalogue::CatalogItem;

    fn read(entries: Vec<(&str, Stored)>) -> [u32; 5] {
        let map: HashMap<String, Stored> = entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        SellFrom::from_stored(map).0
    }

    #[test]
    fn sell_from_reads_numbers_and_text_and_keeps_defaults() {
        assert_eq!(read(vec![]), DEFAULT_SELL_FROM);
        let table = read(vec![
            ("15", Stored::Number(4.4)),
            ("25", Stored::Text(" 6 ".into())),
            ("45", Stored::Text("abc".into())),
            ("65", Stored::Number(5000.0)),
            ("100", Stored::Other(serde::de::IgnoredAny)),
        ]);
        assert_eq!(table, [4, 6, 5, 999, 10]);
        assert_eq!(read(vec![("15", Stored::Number(0.0))])[0], 1);
    }

    #[test]
    fn sell_from_deserializes_a_stored_object_or_nothing() {
        let object = MapDeserializer::<_, Error>::new(vec![("45", 8.0_f64)].into_iter());
        assert_eq!(SellFrom::from_setting(object).0, [2, 3, 8, 7, 10]);
        assert_eq!(
            SellFrom::from_setting(UnitDeserializer::<Error>::new()),
            SellFrom::default()
        );
    }

    #[test]
    fn sell_from_takes_the_nearest_ducat_value() {
        let table = SellFrom::default();
        assert_eq!(table.for_ducats(45), 5);
        assert_eq!(table.for_ducats(50), 5);
        assert_eq!(table.for_ducats(20), 2);
        assert_eq!(table.for_ducats(90), 10);
    }

    #[test]
    fn better_deal_compares_the_price_with_sell_from() {
        let table = SellFrom::default();
        assert_eq!(
            better_deal(Some(45), Some(5), &table),
            (Some(5), Some(Deal::Plat))
        );
        assert_eq!(
            better_deal(Some(45), Some(4), &table),
            (Some(5), Some(Deal::Ducats))
        );
        assert_eq!(better_deal(Some(45), None, &table), (Some(5), None));
        assert_eq!(better_deal(None, Some(4), &table), (None, None));
    }

    fn item(id: &str, ducats: Option<u32>, slug: Option<&str>, owned: i64) -> ItemSummary {
        ItemSummary {
            item: CatalogItem {
                unique_name: id.to_string(),
                name: id.to_string(),
                category: "Misc".to_string(),
                image_name: None,
                vaulted: None,
                ducats,
                mastery_req: None,
                max_level_cap: None,
                masterable: None,
                tradeable_wfm: None,
                source_type: None,
            },
            owned,
            mastery: 0,
            subsumed: false,
            copies: None,
            market_slug: slug.map(str::to_string),
            prime: false,
            tradeable: true,
            mastered: false,
            collected: owned > 0,
            syndicates: Vec::new(),
            relics: Vec::new(),
            mod_info: None,
            plat: None,
            ducats_per_plat: None,
        }
    }

    fn part(id: &str, ducats: u32, owned: i64, required: i64) -> SetPart {
        SetPart {
            summary: item(id, Some(ducats), Some(id), owned),
            required,
            in_set: owned.min(required),
            spare: (owned - required).max(0),
            relics: Vec::new(),
            owned_relics: Vec::new(),
        }
    }

    fn aksomati(barrels: i64, blueprints: i64) -> SetSummary {
        let parts = vec![
            part("barrel", 45, barrels, 2),
            part("bp", 15, blueprints, 1),
        ];
        let owned_parts = parts.iter().filter(|p| p.summary.owned > 0).count();
        SetSummary {
            name: "Aksomati Prime".into(),
            parent: item("aks", None, None, 0),
            complete: owned_parts == parts.len(),
            owned_parts,
            has_spares: parts.iter().any(|p| p.spare > 0),
            ducats: 0,
            spare_ducats: 0,
            parts,
            set_market_slug: Some("set".into()),
            group: "Secondary",
        }
    }

    fn value(set: SetSummary, prices: &[(&str, u32)]) -> SetValue {
        let prices = prices
            .iter()
            .map(|(s, p)| (s.to_string(), Some(*p)))
            .collect();
        set_values(&[set], &prices, &SellFrom::default())
            .remove("Aksomati Prime")
            .unwrap()
    }

    #[test]
    fn prices_queue_for_owned_sets_first() {
        let mut ash = aksomati(0, 0);
        ash.name = "Ash Prime".into();
        ash.set_market_slug = Some("ash_set".into());
        ash.parts[0].summary.market_slug = Some("ash_barrel".into());
        ash.parts[1].summary.market_slug = Some("bp".into());
        let owned = aksomati(1, 0);
        // A slug counts where it first appears: the shared blueprint stays with Ash.
        assert_eq!(
            price_queue_order(&[ash, owned]),
            vec!["set", "barrel", "ash_set", "ash_barrel", "bp"]
        );
    }

    #[test]
    fn a_complete_set_compares_whole_with_parts() {
        let v = value(aksomati(3, 1), &[("set", 120), ("barrel", 40), ("bp", 50)]);
        assert_eq!(
            (v.set, v.parts, v.ducats, v.best, v.top),
            (
                Some(120),
                Some(130),
                2 * 45 + 15,
                Some(Best::Parts),
                Some(130)
            )
        );
        let v = value(aksomati(2, 1), &[("set", 200), ("barrel", 40), ("bp", 50)]);
        assert_eq!((v.best, v.top), (Some(Best::Set), Some(200)));
    }

    #[test]
    fn an_incomplete_set_counts_its_parts() {
        let v = value(aksomati(2, 0), &[("set", 120), ("barrel", 40)]);
        assert_eq!(
            (v.set, v.parts, v.ducats, v.best, v.top),
            (Some(120), Some(80), 90, None, Some(80))
        );
        let v = value(aksomati(2, 0), &[("set", 120)]);
        assert_eq!((v.parts, v.top), (None, None));
    }

    #[test]
    fn ducat_spares_need_a_spare_that_fetches_too_little() {
        assert!(value(aksomati(3, 0), &[("barrel", 4)]).ducat_spares);
        assert!(!value(aksomati(2, 0), &[("barrel", 4)]).ducat_spares);
        assert!(!value(aksomati(3, 0), &[("barrel", 9)]).ducat_spares);
        let v = value(aksomati(3, 0), &[("barrel", 4)]);
        assert_eq!(v.part_values[0].better, Some(Deal::Ducats));
        assert_eq!(v.part_values[0].sell_from, Some(5));
    }
}
