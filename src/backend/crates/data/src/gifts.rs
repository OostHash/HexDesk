//! What the alerts of Gift From The Lotus give.

use std::collections::BTreeMap;

use hexdesk_model::ItemId;
use serde::Serialize;

use crate::{BountyRewards, PossibleReward};

/// The rewards of the gift alerts that run now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GiftAlerts {
    /// The weapon, warframe or other item every reward is for. `None` when the
    /// rewards have no such item in common.
    pub item: Option<PossibleReward>,
    /// Alert id → what it gives, with what the player misses marked.
    pub rewards: BTreeMap<String, Vec<PossibleReward>>,
}

/// The rewards of `alerts`, given as the id of each alert with the path and
/// amount of everything it gives.
pub fn gift_alerts(
    rewards: &BountyRewards<'_>,
    alerts: &[(String, Vec<(String, u32)>)],
) -> GiftAlerts {
    let given: BTreeMap<String, Vec<PossibleReward>> = alerts
        .iter()
        .map(|(id, items)| {
            let items = items
                .iter()
                .map(|(path, count)| rewards.given(ItemId::from_path(path).as_str(), *count))
                .collect();
            (id.clone(), items)
        })
        .collect();
    let mut goals = given
        .values()
        .flatten()
        .map(|reward| rewards.goal(&reward.unique_name));
    let item = goals
        .next()
        .flatten()
        .filter(|first| goals.all(|goal| goal == Some(*first)))
        .map(|path| rewards.given(path, 1));
    GiftAlerts {
        item,
        rewards: given,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use hexdesk_catalogue::Catalogue;

    use super::*;
    use crate::bounty_rewards::tests::{component, item, result};
    use crate::Holdings;

    fn gifts(alerts: &[(&str, &str, u32)]) -> GiftAlerts {
        let mut result = result(vec![
            item("/Lotus/Caliban", "Warframes", Some(true)),
            item("/Lotus/CalibanSystems", "Parts", None),
            item("/Lotus/CalibanBlueprint", "Blueprints", None),
            item("/Lotus/Forma", "Resources", None),
        ]);
        result.recipes = HashMap::from([(
            "/Lotus/Caliban".to_string(),
            vec![component("/Lotus/CalibanSystems")],
        )]);
        result.blueprint_results = HashMap::from([(
            "/Lotus/CalibanBlueprint".to_string(),
            "/Lotus/Caliban".to_string(),
        )]);
        let catalogue = Catalogue::from_parts(result, Default::default(), HashMap::new());
        let holdings = Holdings {
            quantities: HashMap::from([("/Credits".to_string(), 1)]),
            ..Holdings::default()
        };
        let alerts: Vec<_> = alerts
            .iter()
            .map(|&(id, path, count)| (id.to_string(), vec![(path.to_string(), count)]))
            .collect();
        gift_alerts(&BountyRewards::new(&catalogue, &holdings), &alerts)
    }

    #[test]
    fn gifts_for_one_warframe_name_it() {
        let gifts = gifts(&[
            ("a", "/Lotus/CalibanSystems", 1),
            // As the worldstate writes a single item.
            ("b", "/Lotus/StoreItems/CalibanBlueprint", 1),
        ]);
        assert_eq!(gifts.item.unwrap().unique_name, "/Lotus/Caliban");
        assert!(gifts.rewards["a"][0].missing && gifts.rewards["b"][0].missing);
        assert_eq!(gifts.rewards["b"][0].unique_name, "/Lotus/CalibanBlueprint");
    }

    #[test]
    fn gifts_without_an_item_in_common_have_none() {
        let mixed = gifts(&[("a", "/Lotus/CalibanSystems", 1), ("b", "/Lotus/Forma", 3)]);
        assert_eq!(mixed.item, None);
        assert_eq!(mixed.rewards["b"][0].count, 3);
        assert!(!mixed.rewards["b"][0].missing);
        assert_eq!(gifts(&[("a", "/Lotus/Forma", 1)]).item, None);
        assert_eq!(gifts(&[]).item, None);
    }
}
