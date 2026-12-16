use serde::{Deserialize, Serialize};

use crate::ItemId;

/// A track of The Circuit the player made a choice for, as a scan last read
/// it. It can be of a week that has ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CircuitRun {
    /// Whether it is the Steel Path track, or else the Normal one.
    pub steel_path: bool,
    /// The chosen warframe or weapons, by the game's internal names: "Frost".
    pub choices: Vec<String>,
    /// The progress made.
    pub earned: u32,
    /// When the week of the track ends, in milliseconds since the Unix epoch.
    pub expiry_ms: i64,
    pub tiers: Vec<CircuitRunTier>,
}

/// What the player gets at a tier of The Circuit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CircuitRunTier {
    /// The progress the tier takes in all.
    pub progress: u32,
    /// Item and amount per reward.
    pub rewards: Vec<(ItemId, u32)>,
}
