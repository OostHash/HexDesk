//! What running a relic is worth, in platinum or in ducats, per refinement
//! and squad size.

use std::collections::HashMap;

use hexdesk_catalogue::{drop_rate, Relic};
use serde::Serialize;

/// Refinements in the game's order, as the frontend names them.
pub(crate) const REFINEMENTS: [&str; 4] = ["intact", "exceptional", "flawless", "radiant"];

/// A value per refinement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Refined {
    pub intact: f64,
    pub exceptional: f64,
    pub flawless: f64,
    pub radiant: f64,
}

impl Refined {
    fn from_fn(f: impl Fn(usize) -> f64) -> Refined {
        Refined {
            intact: f(0),
            exceptional: f(1),
            flawless: f(2),
            radiant: f(3),
        }
    }

    pub(crate) fn as_array(&self) -> [f64; 4] {
        [self.intact, self.exceptional, self.flawless, self.radiant]
    }
}

/// What one run is worth with a squad of a given size.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadValue {
    /// Expected value of one run per refinement.
    pub ev: Refined,
    /// The refinement worth most; the lower one on a tie.
    pub best: &'static str,
    /// Radiant minus Intact.
    pub gain: f64,
}

/// A relic's value in one currency.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MetricValue {
    /// What each reward is worth, in the relic's reward order.
    pub rewards: Vec<f64>,
    /// Expected value of one Intact run alone, for sorting relics.
    pub intact_average: f64,
    /// Per squad size, 1 to 4.
    pub squads: [SquadValue; 4],
}

/// A relic's value in platinum and in ducats.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RelicValue {
    pub plat: MetricValue,
    pub ducat: MetricValue,
}

/// The chance of each rarity per refinement, for showing.
pub fn drop_rates() -> HashMap<&'static str, HashMap<&'static str, f64>> {
    REFINEMENTS
        .iter()
        .enumerate()
        .map(|(i, refinement)| {
            let rates = ["Common", "Uncommon", "Rare"]
                .into_iter()
                .map(|rarity| (rarity, drop_rate(rarity, i)))
                .collect();
            (*refinement, rates)
        })
        .collect()
}

/// What every relic is worth, by the Intact relic's unique name. `prices`
/// holds the market price of each item by unique name; an item without a
/// price is worth nothing in platinum.
pub fn relic_values(
    relics: &[Relic],
    prices: &HashMap<String, u32>,
) -> HashMap<String, RelicValue> {
    relics
        .iter()
        .map(|relic| {
            let chances: Vec<[f64; 4]> = relic
                .rewards
                .iter()
                .map(|r| std::array::from_fn(|i| drop_rate(r.rarity, i)))
                .collect();
            let plat: Vec<f64> = relic
                .rewards
                .iter()
                .map(|r| prices.get(&r.unique_name).copied().map_or(0.0, f64::from))
                .collect();
            let ducat: Vec<f64> = relic
                .rewards
                .iter()
                .map(|r| r.ducats.map_or(0.0, f64::from))
                .collect();
            let value = RelicValue {
                plat: metric_value(plat, &chances),
                ducat: metric_value(ducat, &chances),
            };
            (relic.unique_name.clone(), value)
        })
        .collect()
}

fn metric_value(values: Vec<f64>, chances: &[[f64; 4]]) -> MetricValue {
    let squads = std::array::from_fn(|i| {
        let squad = i as i32 + 1;
        let ev = Refined::from_fn(|r| {
            let probs: Vec<f64> = chances.iter().map(|c| c[r]).collect();
            expected_best(&values, &probs, squad)
        });
        let evs = ev.as_array();
        let mut best = 0;
        for (r, value) in evs.iter().enumerate() {
            if *value > evs[best] {
                best = r;
            }
        }
        SquadValue {
            best: REFINEMENTS[best],
            gain: ev.radiant - ev.intact,
            ev,
        }
    });
    let intact_average = values.iter().zip(chances).map(|(v, c)| v * c[0]).sum();
    MetricValue {
        rewards: values,
        intact_average,
        squads,
    }
}

/// Expected value of one run with `squad` players: each player draws one
/// reward with the chances `probs`, and the player takes the best of them.
/// Alone that is Σ chance × value; for a squad, the chance that the best
/// reward is worth at most `v` is (Σ chances of rewards worth at most `v`)
/// to the power of the squad size.
fn expected_best(values: &[f64], probs: &[f64], squad: i32) -> f64 {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|a, b| values[*a].total_cmp(&values[*b]));
    let mut below = 0.0_f64;
    let mut ev = 0.0;
    let mut i = 0;
    while i < order.len() {
        let value = values[order[i]];
        let mut mass = 0.0;
        while i < order.len() && values[order[i]] == value {
            mass += probs[order[i]];
            i += 1;
        }
        let at_most = below + mass;
        ev += value.max(0.0) * (at_most.powi(squad) - below.powi(squad));
        below = at_most;
    }
    ev
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every combination of draws, as a check on the closed form.
    fn brute(values: &[f64], probs: &[f64], squad: i32) -> f64 {
        fn walk(values: &[f64], probs: &[f64], left: i32, prob: f64, best: f64) -> f64 {
            if left == 0 {
                return prob * best;
            }
            (0..values.len())
                .map(|i| {
                    walk(
                        values,
                        probs,
                        left - 1,
                        prob * probs[i],
                        best.max(values[i]),
                    )
                })
                .sum()
        }
        walk(values, probs, squad, 1.0, 0.0)
    }

    #[test]
    fn expected_best_matches_every_combination() {
        let values = [10.0, 0.0, 5.0, 5.0, 40.0, 100.0];
        let probs: Vec<f64> = ["Common", "Common", "Common", "Uncommon", "Uncommon", "Rare"]
            .iter()
            .map(|r| drop_rate(r, 2))
            .collect();
        for squad in 1..=4 {
            let closed = expected_best(&values, &probs, squad);
            assert!(
                (closed - brute(&values, &probs, squad)).abs() < 1e-9,
                "squad {squad}"
            );
        }
        assert!(
            (expected_best(&values, &probs, 1)
                - values.iter().zip(&probs).map(|(v, p)| v * p).sum::<f64>())
            .abs()
                < 1e-9
        );
        assert_eq!(expected_best(&[], &[], 4), 0.0);
    }

    #[test]
    fn best_refinement_prefers_the_lower_on_a_tie() {
        let flat = metric_value(
            vec![0.0, 0.0],
            &[[0.25, 0.23, 0.2, 0.17], [0.02, 0.04, 0.06, 0.1]],
        );
        assert_eq!(flat.squads[0].best, "intact");
        let rare = metric_value(
            vec![0.0, 100.0],
            &[[0.25, 0.23, 0.2, 0.17], [0.02, 0.04, 0.06, 0.1]],
        );
        assert_eq!(rare.squads[0].best, "radiant");
        assert!((rare.squads[0].gain - 8.0).abs() < 1e-9);
        assert!((rare.intact_average - 2.0).abs() < 1e-9);
    }

    #[test]
    fn drop_rates_cover_every_refinement_and_rarity() {
        let rates = drop_rates();
        assert_eq!(rates["intact"]["Rare"], 0.02);
        assert_eq!(rates["radiant"]["Uncommon"], 0.2);
    }
}
