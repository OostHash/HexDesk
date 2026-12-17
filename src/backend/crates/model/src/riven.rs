//! What the game data says about the stats rivens roll.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// One stat a riven type can roll.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RivenStat {
    /// The game's name of the stat, such as `WeaponCritChanceMod`.
    pub tag: String,
    /// The text on the card, with `|val|` for the value: "|val|% Critical
    /// Chance".
    pub text: String,
    /// What the value is worked out from; a fraction for a % stat.
    pub value: f64,
    /// The card shows the value with the other sign.
    #[serde(default)]
    pub reversed: bool,
    /// The parts of a riven's name the stat stands for, in lower case. Empty
    /// for a stat that is only ever negative.
    pub prefix: String,
    pub suffix: String,
}

/// The stats each riven type can roll, by the type's unique name.
pub type RivenStats = HashMap<String, Vec<RivenStat>>;
