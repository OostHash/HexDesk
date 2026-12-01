//! Relics with what the player owns of them and of their rewards.

use hexdesk_catalogue::{Catalogue, Relic, Reward};
use serde::Serialize;

use crate::Holdings;

/// The mastery rank at which a prime counts as done for its relic rewards.
const DONE_RANK: u32 = 30;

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
    pub image_name: Option<String>,
    /// The unique name of each refinement, Intact first; `None` where the
    /// catalogue lacks one.
    pub refinements: [Option<String>; 4],
    pub rewards: Vec<RewardView>,
    /// Relics owned per refinement.
    pub owned: RelicOwned,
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
                reward,
                owned,
                parent_complete,
            }
        })
        .collect();
    RelicView {
        unique_name: relic.unique_name,
        tier: relic.tier,
        relic_name: relic.relic_name,
        full_name: relic.full_name,
        vaulted: relic.vaulted,
        image_name: relic.image_name,
        refinements: relic.refinements,
        rewards,
        owned: RelicOwned {
            intact,
            exceptional,
            flawless,
            radiant,
            total: intact + exceptional + flawless + radiant,
        },
    }
}
