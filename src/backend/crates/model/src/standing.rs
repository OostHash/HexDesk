use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The player's standing with the syndicates, as the scans last read it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    /// Standing and rank per syndicate tag, such as `CetusSyndicate`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub syndicates: BTreeMap<String, SyndicateStanding>,
    /// When the scan that read `syndicates` was taken, in milliseconds since
    /// the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<i64>,
    /// Standing that could still be earned that day, per daily pool such as
    /// `DailyAffiliationCetus`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub daily_left: BTreeMap<String, i64>,
    /// When the scan that read `daily_left` was taken, in milliseconds since
    /// the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_read_at: Option<i64>,
}

impl Standing {
    /// Whether no scan has read any standing.
    pub fn is_empty(&self) -> bool {
        self.syndicates.is_empty() && self.daily_left.is_empty()
    }
}

/// The player's standing and rank with one syndicate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyndicateStanding {
    /// Negative with a syndicate that opposes the player.
    pub standing: i64,
    /// Negative below neutral.
    pub rank: i32,
}
