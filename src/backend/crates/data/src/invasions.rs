//! What the nodes of the invasions give.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{BountyRewards, PossibleReward};

/// What fighting for each side of a node gives, with what the player misses
/// marked. Empty for a side nobody can fight for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InvasionRewards {
    pub attacker: Vec<PossibleReward>,
    pub defender: Vec<PossibleReward>,
}

/// The path and amount of everything one side gives.
type GivenItems = Vec<(String, u32)>;

/// The rewards of `nodes` by their id. Each node comes with the path and amount
/// of everything the attacker and the defender give.
pub fn invasion_rewards(
    rewards: &BountyRewards<'_>,
    nodes: &[(String, GivenItems, GivenItems)],
) -> BTreeMap<String, InvasionRewards> {
    nodes
        .iter()
        .map(|(id, attacker, defender)| {
            let sides = InvasionRewards {
                attacker: rewards.given_all(attacker),
                defender: rewards.given_all(defender),
            };
            (id.clone(), sides)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use hexdesk_catalogue::Catalogue;

    use super::*;
    use crate::bounty_rewards::tests::{component, item, result};
    use crate::Holdings;

    #[test]
    fn a_weapon_part_is_missing_until_it_is_owned() {
        let mut result = result(vec![
            item("/Lotus/KarakWraith", "Primary", Some(true)),
            item("/Lotus/KarakWraithStock", "Parts", None),
            item("/Lotus/Fieldron", "Resources", None),
        ]);
        result.recipes = HashMap::from([(
            "/Lotus/KarakWraith".to_string(),
            vec![component("/Lotus/KarakWraithStock")],
        )]);
        let catalogue = Catalogue::from_parts(result, Default::default(), HashMap::new());
        let nodes = [(
            "node".to_string(),
            vec![("/Lotus/KarakWraithStock".to_string(), 1)],
            vec![("/Lotus/Fieldron".to_string(), 3)],
        )];
        let node = |owned: &str| {
            let holdings = Holdings {
                quantities: HashMap::from([(owned.to_string(), 1)]),
                ..Holdings::default()
            };
            invasion_rewards(&BountyRewards::new(&catalogue, &holdings), &nodes)["node"].clone()
        };
        let without = node("/Credits");
        assert!(without.attacker[0].missing);
        assert_eq!(
            (without.defender[0].count, without.defender[0].missing),
            (3, false)
        );
        assert!(!node("/Lotus/KarakWraithStock").attacker[0].missing);
    }
}
