//! The challenges of Nightwave and of mission bounties.

use serde::{Deserialize, Serialize};

/// What a Nightwave challenge is called, asks for and gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightwaveChallenge {
    pub name: String,
    /// "Kill 30 Eximus."
    pub task: String,
    pub standing: u32,
    /// How often the task has to be done; `None` when the export does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<u32>,
}

/// What the challenge of a mission bounty is called and asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BountyChallenge {
    pub name: String,
    /// "Kill 200 Enemies".
    pub task: String,
}
