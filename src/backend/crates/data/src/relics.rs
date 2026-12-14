//! Relics with what the player owns of them and of their rewards.

use hexdesk_catalogue::rules::is_forma_or_kuva;
use hexdesk_catalogue::{Catalogue, Relic, Reward};
use serde::Serialize;

use crate::Holdings;

/// The mastery rank at which an item counts as done for the rewards it needs.
pub(crate) const DONE_RANK: u32 = 30;

/// One relic with the refinements the player owns and what they own of
/// each reward.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelicView {
    /// The Intact relic's unique name.
    pub unique_name: String,
    pub tier: String,
    pub relic_name: String,
    pub full_name: String,
    pub vaulted: Option<bool>,
    /// The unique name of each refinement, Intact first; `None` where the
    /// catalogue lacks one.
    pub refinements: [Option<String>; 4],
    pub rewards: Vec<RewardView>,
    /// Relics owned per refinement.
    pub owned: RelicOwned,
    /// The relic has rewards and every one is owned or its prime is done.
    pub complete: bool,
    /// The same, with Forma and Kuva counted as done.
    pub complete_ignoring_forma_kuva: bool,
}

/// One reward of a relic with what the player owns of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RewardView {
    #[serde(flatten)]
    pub reward: Reward,
    /// The reward, or what it builds, is owned.
    pub owned: bool,
    /// The prime it is a part of is owned or mastered.
    pub parent_complete: bool,
    /// The prime is done, or the reward is Forma or Kuva, which a player
    /// may choose to count as done.
    pub complete_ignoring_forma_kuva: bool,
}

/// Relics owned per refinement.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RelicOwned {
    pub intact: i64,
    pub exceptional: i64,
    pub flawless: i64,
    pub radiant: i64,
    pub total: i64,
}

/// How many relics the catalogue has and how many of them the player owns,
/// in any refinement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct RelicCounts {
    pub owned: u32,
    pub total: u32,
}

/// The owned and total relics among `views`.
pub fn relic_counts(views: &[RelicView]) -> RelicCounts {
    RelicCounts {
        owned: views.iter().filter(|v| v.owned.total > 0).count() as u32,
        total: views.len() as u32,
    }
}

/// Every relic with what the player owns of it and of its rewards.
pub fn relic_views(catalogue: &Catalogue, holdings: &Holdings) -> Vec<RelicView> {
    catalogue
        .relics()
        .into_iter()
        .map(|relic| relic_view(relic, holdings))
        .collect()
}

fn relic_view(relic: Relic, holdings: &Holdings) -> RelicView {
    let count = |i: usize| {
        relic.refinements[i]
            .as_deref()
            .map_or(0, |path| holdings.quantity(path))
    };
    let (intact, exceptional, flawless, radiant) = (count(0), count(1), count(2), count(3));
    let has = |id: &Option<String>| id.as_deref().is_some_and(|id| holdings.quantity(id) > 0);
    let rewards = relic
        .rewards
        .into_iter()
        .map(|reward| {
            let owned = holdings.quantity(&reward.unique_name) > 0 || has(&reward.builds);
            let parent_complete = reward.parent.as_deref().is_some_and(|parent| {
                holdings.quantity(parent) > 0
                    || holdings.mastery.get(parent).copied().unwrap_or(0) >= DONE_RANK
            });
            RewardView {
                complete_ignoring_forma_kuva: parent_complete
                    || is_forma_or_kuva(&reward.item_name),
                reward,
                owned,
                parent_complete,
            }
        })
        .collect::<Vec<_>>();
    let all = |done: fn(&RewardView) -> bool| {
        !rewards.is_empty() && rewards.iter().all(|r| r.owned || done(r))
    };
    let complete = all(|r| r.parent_complete);
    let complete_ignoring_forma_kuva = all(|r| r.complete_ignoring_forma_kuva);
    RelicView {
        unique_name: relic.unique_name,
        tier: relic.tier,
        relic_name: relic.relic_name,
        full_name: relic.full_name,
        vaulted: relic.vaulted,
        refinements: relic.refinements,
        rewards,
        owned: RelicOwned {
            intact,
            exceptional,
            flawless,
            radiant,
            total: intact + exceptional + flawless + radiant,
        },
        complete,
        complete_ignoring_forma_kuva,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn reward(id: &str, name: &str, parent: Option<&str>) -> Reward {
        Reward {
            unique_name: id.to_string(),
            item_name: name.to_string(),
            rarity: "Common",
            ducats: None,
            builds: None,
            parent: parent.map(str::to_string),
        }
    }

    fn relic(rewards: Vec<Reward>) -> Relic {
        Relic {
            unique_name: "/lith".to_string(),
            tier: "Lith".to_string(),
            relic_name: "A1".to_string(),
            full_name: "Lith A1".to_string(),
            vaulted: None,
            refinements: [None, None, None, None],
            rewards,
        }
    }

    fn owning(quantities: &[(&str, i64)], mastery: &[(&str, u32)]) -> Holdings {
        Holdings {
            quantities: quantities
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .collect(),
            mastery: mastery
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .collect::<HashMap<_, _>>(),
            ..Holdings::default()
        }
    }

    #[test]
    fn a_relic_is_complete_when_every_reward_is_owned_or_its_prime_done() {
        let rewards = vec![
            reward("/bp", "Braton Prime Blueprint", Some("/braton")),
            reward("/forma", "Forma Blueprint", None),
        ];
        let view = relic_view(relic(rewards.clone()), &owning(&[("/braton", 1)], &[]));
        assert!(!view.complete);
        assert!(view.complete_ignoring_forma_kuva);
        assert!(view.rewards[0].parent_complete);
        assert!(view.rewards[1].complete_ignoring_forma_kuva);

        let mastered = relic_view(
            relic(rewards.clone()),
            &owning(&[("/forma", 1)], &[("/braton", 30)]),
        );
        assert!(mastered.complete);

        let none = relic_view(relic(rewards), &Holdings::default());
        assert!(!none.complete && !none.complete_ignoring_forma_kuva);
        assert!(!relic_view(relic(vec![]), &Holdings::default()).complete_ignoring_forma_kuva);
    }

    #[test]
    fn relic_counts_hold_relics_owned_in_any_refinement() {
        let mut radiant = relic(Vec::new());
        radiant.refinements[3] = Some("/lith/radiant".to_string());
        let holdings = owning(&[("/lith/radiant", 2)], &[]);
        let views = [
            relic_view(radiant, &holdings),
            relic_view(relic(Vec::new()), &holdings),
        ];

        assert_eq!(relic_counts(&views), RelicCounts { owned: 1, total: 2 });
    }
}
