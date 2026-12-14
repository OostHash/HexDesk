//! The relics the player can open in the fissures of each tier.

use hexdesk_model::{fissure_accepts, FISSURE_TIERS};
use serde::Serialize;

use crate::{Holdings, RelicView};

/// The player's relics for the fissures of one tier.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FissureRelics {
    pub tier: &'static str,
    /// How many relics the player can open there, every copy and refinement
    /// counted.
    pub owned: i64,
}

/// The player's relics per fissure tier, Lith first; `None` without inventory
/// data, when nothing is known about the player's relics.
pub fn fissure_relics(views: &[RelicView], holdings: &Holdings) -> Option<Vec<FissureRelics>> {
    if holdings.quantities.is_empty() {
        return None;
    }
    let relics = FISSURE_TIERS
        .into_iter()
        .map(|tier| FissureRelics {
            tier,
            owned: views
                .iter()
                .filter(|relic| fissure_accepts(tier, &relic.tier))
                .map(|relic| relic.owned.total)
                .sum(),
        })
        .collect();
    Some(relics)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RelicOwned;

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
        let owned: Vec<_> = fissure_relics(&views, &holdings)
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

    #[test]
    fn without_inventory_data_nothing_is_said_about_relics() {
        assert_eq!(
            fissure_relics(&[relic("Lith", 0)], &Holdings::default()),
            None
        );
    }
}
