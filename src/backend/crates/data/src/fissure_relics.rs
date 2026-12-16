//! The relics the player can open in the fissures of each tier.

use std::collections::HashMap;

use hexdesk_model::{fissure_accepts, FISSURE_TIERS};
use serde::Serialize;

use crate::relic_value::REFINEMENTS;
use crate::{Holdings, RelicValue, RelicView};

/// How many relics are recommended for a fissure.
const BEST_RELICS: usize = 5;

/// The player's relics for the fissures of one tier.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FissureRelics {
    pub tier: &'static str,
    /// How many relics the player can open there, every copy and refinement
    /// counted.
    pub owned: i64,
    /// The ones worth most, the best first. A relic without a price is left
    /// out.
    pub best: Vec<BestRelic>,
}

/// A relic the player owns, in one refinement.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BestRelic {
    /// The Intact relic's unique name.
    pub unique_name: String,
    pub name: String,
    pub refinement: &'static str,
    pub owned: i64,
    /// Expected platinum of one run alone.
    pub value: f64,
}

/// The player's relics per fissure tier, Lith first; `None` without inventory
/// data, when nothing is known about the player's relics. `values` holds what
/// each relic is worth, by the Intact relic's unique name.
pub fn fissure_relics(
    views: &[RelicView],
    values: &HashMap<String, RelicValue>,
    holdings: &Holdings,
) -> Option<Vec<FissureRelics>> {
    if holdings.quantities.is_empty() {
        return None;
    }
    let relics = FISSURE_TIERS
        .into_iter()
        .map(|tier| {
            let accepted = || views.iter().filter(|v| fissure_accepts(tier, &v.tier));
            let mut best: Vec<BestRelic> = accepted()
                .flat_map(|relic| owned_refinements(relic, values))
                .collect();
            best.sort_by(|a, b| {
                b.value
                    .total_cmp(&a.value)
                    .then_with(|| a.name.cmp(&b.name))
            });
            best.truncate(BEST_RELICS);
            FissureRelics {
                tier,
                owned: accepted().map(|relic| relic.owned.total).sum(),
                best,
            }
        })
        .collect();
    Some(relics)
}

/// Each refinement of `relic` the player owns and that has a price.
fn owned_refinements(relic: &RelicView, values: &HashMap<String, RelicValue>) -> Vec<BestRelic> {
    let Some(value) = values.get(&relic.unique_name) else {
        return Vec::new();
    };
    let alone = value.plat.squads[0].ev.as_array();
    let counts = [
        relic.owned.intact,
        relic.owned.exceptional,
        relic.owned.flawless,
        relic.owned.radiant,
    ];
    REFINEMENTS
        .into_iter()
        .zip(counts)
        .zip(alone)
        .filter(|((_, owned), value)| *owned > 0 && *value > 0.0)
        .map(|((refinement, owned), value)| BestRelic {
            unique_name: relic.unique_name.clone(),
            name: relic.full_name.clone(),
            refinement,
            owned,
            value,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use hexdesk_catalogue::{Relic, Reward};

    use super::*;
    use crate::{relic_values, RelicOwned};

    fn relic(tier: &str, total: i64) -> RelicView {
        RelicView {
            unique_name: format!("/{tier}"),
            tier: tier.to_string(),
            relic_name: "A1".to_string(),
            full_name: format!("{tier} A1"),
            vaulted: None,
            refinements: [None, None, None, None],
            rewards: Vec::new(),
            owned: RelicOwned {
                total,
                ..RelicOwned::default()
            },
            complete: false,
            complete_ignoring_forma_kuva: false,
        }
    }

    #[test]
    fn omnia_counts_the_relics_of_the_tiers_it_accepts() {
        let holdings = Holdings {
            quantities: [("/Credits".to_string(), 1)].into(),
            ..Holdings::default()
        };
        let views = [
            relic("Lith", 2),
            relic("Lith", 3),
            relic("Axi", 4),
            relic("Requiem", 10),
        ];
        let owned: Vec<_> = fissure_relics(&views, &HashMap::new(), &holdings)
            .expect("there is inventory data")
            .into_iter()
            .map(|r| (r.tier, r.owned))
            .collect();
        assert_eq!(
            owned,
            [
                ("Lith", 5),
                ("Meso", 0),
                ("Neo", 0),
                ("Axi", 4),
                ("Requiem", 10),
                ("Omnia", 9)
            ]
        );
    }

    /// A relic whose only reward is worth `price`, with copies per refinement.
    fn priced(name: &str, tier: &str, price: u32, copies: [i64; 4]) -> (RelicView, Relic, u32) {
        let mut view = relic(tier, copies.iter().sum());
        view.unique_name = format!("/{name}");
        view.full_name = name.to_string();
        [
            view.owned.intact,
            view.owned.exceptional,
            view.owned.flawless,
            view.owned.radiant,
        ] = copies;
        let source = Relic {
            unique_name: view.unique_name.clone(),
            tier: tier.to_string(),
            relic_name: name.to_string(),
            full_name: name.to_string(),
            vaulted: None,
            refinements: [None, None, None, None],
            rewards: vec![Reward {
                unique_name: format!("/{name}/reward"),
                item_name: "Reward".to_string(),
                rarity: "Rare",
                ducats: None,
                builds: None,
                parent: None,
            }],
        };
        (view, source, price)
    }

    #[test]
    fn the_best_relics_are_the_owned_ones_worth_most_as_they_are_refined() {
        let relics = [
            priced("Lith A", "Lith", 100, [3, 0, 0, 1]),
            priced("Lith B", "Lith", 150, [2, 0, 0, 0]),
            priced("Lith NotOwned", "Lith", 900, [0, 0, 0, 0]),
            priced("Lith NoPrice", "Lith", 0, [5, 0, 0, 0]),
            priced("Axi A", "Axi", 1000, [1, 0, 0, 0]),
            priced("Requiem A", "Requiem", 2000, [1, 0, 0, 0]),
        ];
        let views: Vec<_> = relics.iter().map(|(view, ..)| view.clone()).collect();
        let sources: Vec<_> = relics.iter().map(|(_, source, _)| source.clone()).collect();
        let prices = relics
            .iter()
            .map(|(view, _, price)| (format!("{}/reward", view.unique_name), *price))
            .collect();
        let holdings = Holdings {
            quantities: [("/Credits".to_string(), 1)].into(),
            ..Holdings::default()
        };
        let all = fissure_relics(&views, &relic_values(&sources, &prices), &holdings)
            .expect("there is inventory data");
        let best = |tier: &str| -> Vec<(&str, &str, i64)> {
            all.iter()
                .find(|r| r.tier == tier)
                .expect("every tier is listed")
                .best
                .iter()
                .map(|b| (b.name.as_str(), b.refinement, b.owned))
                .collect()
        };
        // A Rare reward is five times as likely from a Radiant relic.
        assert_eq!(
            best("Lith"),
            [
                ("Lith A", "radiant", 1),
                ("Lith B", "intact", 2),
                ("Lith A", "intact", 3)
            ]
        );
        assert_eq!(best("Omnia")[0], ("Axi A", "intact", 1));
        assert_eq!(best("Omnia").len(), 4);
        assert_eq!(best("Requiem"), [("Requiem A", "intact", 1)]);
        assert!(best("Meso").is_empty());
    }

    #[test]
    fn at_most_five_relics_are_recommended() {
        let relics: Vec<_> = (1..=7)
            .map(|i| priced(&format!("Neo {i}"), "Neo", i * 10, [1, 0, 0, 0]))
            .collect();
        let views: Vec<_> = relics.iter().map(|(view, ..)| view.clone()).collect();
        let sources: Vec<_> = relics.iter().map(|(_, source, _)| source.clone()).collect();
        let prices = relics
            .iter()
            .map(|(view, _, price)| (format!("{}/reward", view.unique_name), *price))
            .collect();
        let holdings = Holdings {
            quantities: [("/Credits".to_string(), 1)].into(),
            ..Holdings::default()
        };
        let all = fissure_relics(&views, &relic_values(&sources, &prices), &holdings)
            .expect("there is inventory data");
        let neo = &all[2];
        assert_eq!((neo.tier, neo.owned, neo.best.len()), ("Neo", 7, 5));
        assert_eq!(neo.best[0].name, "Neo 7");
    }

    #[test]
    fn without_inventory_data_nothing_is_said_about_relics() {
        assert_eq!(
            fissure_relics(&[relic("Lith", 0)], &HashMap::new(), &Holdings::default()),
            None
        );
    }
}
