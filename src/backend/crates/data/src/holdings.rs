//! What the player owns, as the views read it.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

/// Copies of a mod, arcane or riven.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Copies {
    pub total: i64,
    /// Copies by rank.
    pub by_rank: BTreeMap<u8, i64>,
}

/// The counts of every owned item, by unique name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Holdings {
    /// Owned counts of items, unique items and mods together.
    pub quantities: HashMap<String, i64>,
    /// Mods, arcanes and rivens with their copies by rank.
    pub mods: HashMap<String, Copies>,
    /// Item rank reached for mastery, for items above rank 0.
    pub mastery: HashMap<String, u32>,
    /// Warframes fed to the Helminth.
    pub subsumed: HashSet<String>,
}

impl Holdings {
    /// The count of `unique_name`; 0 when not owned.
    pub fn quantity(&self, unique_name: &str) -> i64 {
        self.quantities.get(unique_name).copied().unwrap_or(0)
    }

    /// The count of `unique_name` as a part or an item to build with: 0 for
    /// a subsumed warframe.
    pub fn usable(&self, unique_name: &str) -> i64 {
        if self.subsumed.contains(unique_name) {
            0
        } else {
            self.quantity(unique_name)
        }
    }

    /// Copies owned of `unique_name`: its count, or the copies of a mod
    /// when the scan counted more of them.
    pub fn owned(&self, unique_name: &str) -> i64 {
        let copies = self.mods.get(unique_name).map_or(0, |c| c.total);
        self.quantity(unique_name).max(copies)
    }
}
