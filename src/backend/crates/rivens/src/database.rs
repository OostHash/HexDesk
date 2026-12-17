//! The whole Riven database.

use std::collections::HashMap;

use hexdesk_model::{Bounds, Implausible};

use crate::parse::{is_known_stat, Wanted};
use crate::{api, parse_tab, RivenEntry};

/// The recommendations for every weapon in the sheet, by lower-case name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Database {
    entries: HashMap<String, RivenEntry>,
}

/// Why the tabs of a fetch are refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabsError {
    Missing(u64),
    Count { gid: u64, error: Implausible },
}

impl std::fmt::Display for TabsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TabsError::Missing(gid) => write!(f, "riven database tab {gid} is missing"),
            TabsError::Count { gid, error } => write!(f, "riven database tab {gid}: {error}"),
        }
    }
}

/// How many weapons a tab may list.
fn tab_bounds(gid: u64) -> Bounds {
    match gid {
        0 => Bounds::around(114),
        1505239276 => Bounds::around(99),
        1413904270 => Bounds::around(174),
        _ => Bounds::around(17),
    }
}

/// Fails unless every tab lists about as many weapons as it has. A weapon
/// listed twice in a tab counts once.
pub fn check_tabs(tabs: &HashMap<u64, String>) -> Result<(), TabsError> {
    for &gid in api::TABS {
        let csv = tabs.get(&gid).ok_or(TabsError::Missing(gid))?;
        tab_bounds(gid)
            .check("weapons", parse_tab(csv).len())
            .map_err(|error| TabsError::Count { gid, error })?;
    }
    Ok(())
}

impl Database {
    /// The database of the CSV of each tab in [`api::TABS`]. Fails when a tab
    /// is missing or lists no weapon, so a partial fetch never replaces a
    /// whole database.
    pub fn from_tabs(tabs: &HashMap<u64, String>) -> Result<Database, String> {
        let mut entries = HashMap::new();
        for gid in api::TABS {
            let csv = tabs
                .get(gid)
                .ok_or_else(|| format!("riven database tab {gid} is missing"))?;
            let weapons = parse_tab(csv);
            if weapons.is_empty() {
                return Err(format!("riven database tab {gid} lists no weapon"));
            }
            entries.extend(weapons);
        }
        Ok(Database { entries })
    }

    /// The entry of a weapon, by name in any case.
    pub fn get(&self, weapon: &str) -> Option<&RivenEntry> {
        self.entries.get(&weapon.to_lowercase())
    }

    /// The stat names of the sheet that HexDesk does not know, sorted. No roll
    /// can ever have one.
    pub fn unknown_stats(&self) -> Vec<String> {
        let mut unknown: Vec<String> = self
            .entries
            .values()
            .flat_map(|entry| {
                let wanted = entry.rolls.iter().flatten().flat_map(Wanted::options);
                wanted.chain(&entry.harmless_negatives)
            })
            .filter(|stat| !is_known_stat(stat))
            .cloned()
            .collect();
        unknown.sort();
        unknown.dedup();
        unknown
    }

    /// Every weapon name, sorted.
    pub fn weapons(&self) -> Vec<String> {
        let mut weapons: Vec<String> = self.entries.keys().cloned().collect();
        weapons.sort();
        weapons
    }

    pub fn entries(&self) -> &HashMap<String, RivenEntry> {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
