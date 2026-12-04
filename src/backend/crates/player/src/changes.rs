//! Changes between two observed inventories.

use std::collections::{HashMap, HashSet};

use hexdesk_blob::ModCount;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryChange {
    pub unique_name: String,
    pub item_name: String,
    pub old_qty: i64,
    pub new_qty: i64,
    pub rank: Option<u8>,
}

/// Finds stack and ownership changes. An empty previous observation is a
/// baseline rather than evidence that every current item was newly acquired.
pub fn quantity_changes(
    previous: &HashMap<String, i64>,
    current: &HashMap<String, i64>,
    ignored_paths: &HashSet<String>,
    path_to_name: &HashMap<String, String>,
) -> Vec<InventoryChange> {
    if previous.is_empty() {
        return Vec::new();
    }

    previous
        .keys()
        .chain(current.keys())
        .collect::<HashSet<_>>()
        .into_iter()
        .filter(|path| !ignored_paths.contains(path.as_str()))
        .filter_map(|path| {
            let old_qty = *previous.get(path).unwrap_or(&0);
            let new_qty = *current.get(path).unwrap_or(&0);
            (old_qty != new_qty).then(|| InventoryChange {
                unique_name: path.clone(),
                item_name: display_name(path, path_to_name),
                old_qty,
                new_qty,
                rank: None,
            })
        })
        .collect()
}

/// Finds per-rank changes for mods and arcanes. Total-count changes are
/// reported separately by [`quantity_changes`].
pub fn mod_rank_changes(
    previous: &HashMap<String, ModCount>,
    current: &HashMap<String, ModCount>,
    ignored_paths: &HashSet<String>,
    path_to_name: &HashMap<String, String>,
) -> Vec<InventoryChange> {
    if previous.is_empty() {
        return Vec::new();
    }

    let mut changes = Vec::new();
    for path in previous
        .keys()
        .chain(current.keys())
        .collect::<HashSet<_>>()
    {
        if ignored_paths.contains(path.as_str()) {
            continue;
        }
        let previous_count = previous.get(path);
        let current_count = current.get(path);
        for rank in previous_count
            .into_iter()
            .flat_map(|count| count.by_rank.keys())
            .chain(
                current_count
                    .into_iter()
                    .flat_map(|count| count.by_rank.keys()),
            )
            .copied()
            .collect::<HashSet<_>>()
        {
            let old_qty = previous_count
                .and_then(|count| count.by_rank.get(&rank))
                .copied()
                .unwrap_or(0);
            let new_qty = current_count
                .and_then(|count| count.by_rank.get(&rank))
                .copied()
                .unwrap_or(0);
            if old_qty != new_qty {
                changes.push(InventoryChange {
                    unique_name: path.clone(),
                    item_name: display_name(path, path_to_name),
                    old_qty,
                    new_qty,
                    rank: Some(rank),
                });
            }
        }
    }
    changes
}

fn display_name(path: &str, path_to_name: &HashMap<String, String>) -> String {
    path_to_name
        .get(path)
        .cloned()
        .unwrap_or_else(|| path.split('/').next_back().unwrap_or("?").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantity_changes_include_new_removed_and_renamed_items() {
        let previous = HashMap::from([("/Gone".into(), 2), ("/Changed".into(), 1)]);
        let current = HashMap::from([("/New".into(), 3), ("/Changed".into(), 4)]);
        let names = HashMap::from([("/Changed".into(), "Changed Item".into())]);

        let mut changes = quantity_changes(&previous, &current, &HashSet::new(), &names);
        changes.sort_by(|left, right| left.unique_name.cmp(&right.unique_name));

        assert_eq!(changes.len(), 3);
        assert_eq!(changes[0].item_name, "Changed Item");
        assert_eq!((changes[0].old_qty, changes[0].new_qty), (1, 4));
        assert_eq!((changes[1].old_qty, changes[1].new_qty), (2, 0));
        assert_eq!((changes[2].old_qty, changes[2].new_qty), (0, 3));
    }

    #[test]
    fn an_empty_previous_inventory_and_ignored_paths_do_not_create_changes() {
        assert!(quantity_changes(
            &HashMap::new(),
            &HashMap::from([("/New".into(), 1)]),
            &HashSet::new(),
            &HashMap::new()
        )
        .is_empty());

        assert!(quantity_changes(
            &HashMap::from([("/Ignored".into(), 1)]),
            &HashMap::from([("/Ignored".into(), 2)]),
            &HashSet::from(["/Ignored".into()]),
            &HashMap::new()
        )
        .is_empty());
    }

    #[test]
    fn mod_changes_are_reported_per_rank() {
        let previous = HashMap::from([(
            "/Mod".into(),
            ModCount {
                total: 3,
                by_rank: HashMap::from([(0, 2), (5, 1)]),
            },
        )]);
        let current = HashMap::from([(
            "/Mod".into(),
            ModCount {
                total: 4,
                by_rank: HashMap::from([(0, 1), (5, 3)]),
            },
        )]);

        let mut changes = mod_rank_changes(
            &previous,
            &current,
            &HashSet::new(),
            &HashMap::from([("/Mod".into(), "The Mod".into())]),
        );
        changes.sort_by_key(|change| change.rank);

        assert_eq!(changes.len(), 2);
        assert_eq!(
            (changes[0].rank, changes[0].old_qty, changes[0].new_qty),
            (Some(0), 2, 1)
        );
        assert_eq!(
            (changes[1].rank, changes[1].old_qty, changes[1].new_qty),
            (Some(5), 1, 3)
        );
    }
}

/// Which recent changes the Inventory marks, as the `recentWindow` setting
/// names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecentWindow {
    /// Since HexDesk started.
    Session,
    Hour,
    Day,
    Week,
    /// Everything in the change log.
    All,
}

impl RecentWindow {
    /// The stored setting; since HexDesk started when it is missing or
    /// unknown.
    pub fn from_setting(value: Option<&str>) -> RecentWindow {
        match value {
            Some("hour") => RecentWindow::Hour,
            Some("day") => RecentWindow::Day,
            Some("week") => RecentWindow::Week,
            Some("all") => RecentWindow::All,
            _ => RecentWindow::Session,
        }
    }

    /// The start of the window in Unix seconds: changes at or after it are
    /// recent.
    pub fn since(self, now: i64, started: i64) -> i64 {
        match self {
            RecentWindow::Session => started,
            RecentWindow::Hour => now - 3_600,
            RecentWindow::Day => now - 86_400,
            RecentWindow::Week => now - 604_800,
            RecentWindow::All => 0,
        }
    }
}

/// One stored quantity change, as far as recent changes need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedChange {
    pub unique_name: String,
    pub delta: i64,
    /// Unix seconds.
    pub timestamp: i64,
    /// Set for a change of one rank of a mod.
    pub rank: Option<u8>,
}

/// How an item changed within the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct RecentChange {
    /// The net change. A mod's change is logged for the item and per rank;
    /// the item's entries count when there are any, else the rank entries.
    pub delta: i64,
    /// The latest change, in Unix seconds.
    pub last_changed: i64,
}

/// The recent change of every item that changed at or after `since`.
pub fn recent_changes(changes: &[LoggedChange], since: i64) -> HashMap<String, RecentChange> {
    #[derive(Default)]
    struct Sums {
        whole: Option<i64>,
        ranks: i64,
        last: i64,
    }
    let mut sums: HashMap<&str, Sums> = HashMap::new();
    for change in changes.iter().filter(|c| c.timestamp >= since) {
        let sum = sums.entry(change.unique_name.as_str()).or_default();
        match change.rank {
            None => *sum.whole.get_or_insert(0) += change.delta,
            Some(_) => sum.ranks += change.delta,
        }
        sum.last = sum.last.max(change.timestamp);
    }
    sums.into_iter()
        .map(|(name, sum)| {
            let change = RecentChange {
                delta: sum.whole.unwrap_or(sum.ranks),
                last_changed: sum.last,
            };
            (name.to_string(), change)
        })
        .collect()
}

#[cfg(test)]
mod recent_tests {
    use super::*;

    fn logged(name: &str, delta: i64, timestamp: i64, rank: Option<u8>) -> LoggedChange {
        LoggedChange {
            unique_name: name.into(),
            delta,
            timestamp,
            rank,
        }
    }

    #[test]
    fn windows_start_where_the_setting_says() {
        assert_eq!(
            RecentWindow::from_setting(Some("week")).since(1_000_000, 5),
            1_000_000 - 604_800
        );
        assert_eq!(
            RecentWindow::from_setting(Some("month")).since(1_000_000, 5),
            5
        );
        assert_eq!(RecentWindow::from_setting(None), RecentWindow::Session);
        assert_eq!(RecentWindow::All.since(1_000_000, 5), 0);
    }

    #[test]
    fn whole_item_changes_win_over_rank_changes() {
        let changes = [
            logged("/serration", 1, 100, None),
            logged("/serration", 1, 100, Some(0)),
            logged("/serration", 2, 150, None),
            logged("/vitality", 1, 120, Some(3)),
            logged("/vitality", -1, 130, Some(0)),
            logged("/ferrite", 50, 10, None),
        ];
        let recent = recent_changes(&changes, 50);
        assert_eq!(
            recent["/serration"],
            RecentChange {
                delta: 3,
                last_changed: 150
            }
        );
        assert_eq!(
            recent["/vitality"],
            RecentChange {
                delta: 0,
                last_changed: 130
            }
        );
        assert!(!recent.contains_key("/ferrite"));
    }
}
