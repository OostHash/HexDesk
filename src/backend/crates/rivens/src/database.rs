//! The whole Riven database.

use std::collections::HashMap;

use crate::{api, parse_tab, RivenEntry};

/// The recommendations for every weapon in the sheet, by lower-case name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Database {
    entries: HashMap<String, RivenEntry>,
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
