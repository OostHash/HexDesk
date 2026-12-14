//! The Nightwave challenges.

use serde::{Deserialize, Serialize};

/// What a Nightwave challenge is called, asks for and gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightwaveChallenge {
    pub name: String,
    /// "Kill 30 Eximus."
    pub task: String,
    pub standing: u32,
}
