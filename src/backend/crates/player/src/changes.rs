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
