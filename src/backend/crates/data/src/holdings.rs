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

/// Whether the player has a store offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OfferStatus {
    /// The item, or what its blueprint builds, is owned.
    Complete,
    /// Only the blueprint is owned.
    Blueprint,
    /// The warframe was fed to the Helminth.
    Subsumed,
    None,
}

/// The status of an offer of `unique_name`. A blueprint offer
/// (`result_unique` set) is complete once what it builds is owned or
/// subsumed; `result_owned` is a count of the result the store already
/// knows.
pub fn offer_status(
    holdings: &Holdings,
    unique_name: &str,
    result_unique: Option<&str>,
    result_owned: i64,
) -> OfferStatus {
    let owned = holdings.quantity(unique_name);
    if let Some(result) = result_unique {
        if holdings.subsumed.contains(result) {
            return OfferStatus::Subsumed;
        }
        if holdings.quantity(result).max(result_owned) > 0 {
            return OfferStatus::Complete;
        }
        return if owned > 0 {
            OfferStatus::Blueprint
        } else {
            OfferStatus::None
        };
    }
    if holdings.subsumed.contains(unique_name) {
        OfferStatus::Subsumed
    } else if owned > 0 {
        OfferStatus::Complete
    } else {
        OfferStatus::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holdings(quantities: &[(&str, i64)], subsumed: &[&str]) -> Holdings {
        Holdings {
            quantities: quantities
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .collect(),
            subsumed: subsumed.iter().map(|s| s.to_string()).collect(),
            ..Holdings::default()
        }
    }

    #[test]
    fn an_item_offer_is_complete_when_owned() {
        assert_eq!(
            offer_status(&holdings(&[], &[]), "/x", None, 0),
            OfferStatus::None
        );
        assert_eq!(
            offer_status(&holdings(&[("/x", 1)], &[]), "/x", None, 0),
            OfferStatus::Complete
        );
        assert_eq!(
            offer_status(&holdings(&[], &["/x"]), "/x", None, 0),
            OfferStatus::Subsumed
        );
    }

    #[test]
    fn a_blueprint_offer_is_complete_when_what_it_builds_is_owned() {
        let status = |h: &Holdings| offer_status(h, "/bp", Some("/frame"), 0);
        assert_eq!(
            status(&holdings(&[("/frame", 1)], &[])),
            OfferStatus::Complete
        );
        assert_eq!(
            status(&holdings(&[("/bp", 1)], &[])),
            OfferStatus::Blueprint
        );
        assert_eq!(status(&holdings(&[], &["/frame"])), OfferStatus::Subsumed);
        assert_eq!(status(&holdings(&[], &[])), OfferStatus::None);
        assert_eq!(
            offer_status(&holdings(&[], &[]), "/bp", Some("/frame"), 1),
            OfferStatus::Complete
        );
    }
}
