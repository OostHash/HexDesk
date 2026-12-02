//! Logging the game paths a scan found that the catalogue does not know.

use std::collections::HashMap;

use hexdesk_diag::debug;

/// How many example paths an unmatched-paths entry lists per reason.
const UNMATCHED_EXAMPLES: usize = 10;

/// Logs which inventory paths the catalogue could not place. Paths are game
/// data, not personal data.
pub(super) fn log_unmatched_paths(
    blob: &hexdesk_blob::BlobInventory,
    path_to_name: &HashMap<String, String>,
    path_to_category: &HashMap<String, String>,
    ignored_paths: &std::collections::HashSet<String>,
) {
    let mut no_match: Vec<&str> = Vec::new();
    let mut misc: Vec<&str> = Vec::new();
    let paths = blob
        .stackable_items
        .iter()
        .map(|entry| entry.item_type.as_str())
        .chain(
            blob.unique_items
                .iter()
                .map(|entry| entry.item_type.as_str()),
        )
        .chain(blob.mods.keys().map(String::as_str));
    for path in paths {
        if path.starts_with("/_currency/") || ignored_paths.contains(path) {
            continue;
        }
        if !path_to_name.contains_key(path) {
            let inferred = hexdesk_catalogue::rules::fix_category("", "", "", "", path);
            let blueprint = path.contains("/Recipes/") && path.ends_with("Blueprint");
            if (inferred == "Miscellaneous" || inferred == "Excluded") && !blueprint {
                no_match.push(path);
            }
        } else if path_to_category
            .get(path)
            .map_or("Miscellaneous", String::as_str)
            == "Miscellaneous"
        {
            misc.push(path);
        }
    }
    if no_match.is_empty() && misc.is_empty() {
        return;
    }
    no_match.sort_unstable();
    no_match.dedup();
    misc.sort_unstable();
    misc.dedup();
    let examples = |list: &[&str]| {
        list.iter()
            .take(UNMATCHED_EXAMPLES)
            .copied()
            .collect::<Vec<_>>()
            .join(",")
    };
    debug!(
        catalogue,
        no_catalogue_entry = no_match.len(),
        misc_fallback = misc.len(),
        no_catalogue_entry_examples = %examples(&no_match),
        misc_fallback_examples = %examples(&misc),
        "Inventory items the catalogue could not place"
    );
}

#[cfg(test)]
mod unmatched_paths_tests {
    use super::log_unmatched_paths;
    use hexdesk_blob::{BlobInventory, BlobStackableEntry};
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;
    use tracing_subscriber::layer::SubscriberExt;

    fn item(path: &str) -> BlobStackableEntry {
        BlobStackableEntry {
            item_type: path.to_string(),
            item_count: 1,
            sockets: None,
        }
    }

    fn logged(f: impl FnOnce()) -> Vec<hexdesk_diag::Entry> {
        let collector = Arc::new(hexdesk_diag::Collector::new(hexdesk_diag::Config::default()));
        let subscriber =
            tracing_subscriber::registry().with(hexdesk_diag::DiagLayer::new(collector.clone()));
        tracing::subscriber::with_default(subscriber, f);
        collector.recent(10)
    }

    #[test]
    fn paths_the_catalogue_cannot_place_are_logged_with_examples() {
        let blob = BlobInventory {
            stackable_items: vec![
                item("/Lotus/Types/Items/MiscItems/Known"),
                item("/Lotus/Types/Items/MiscItems/InMisc"),
                item("/Lotus/Types/Unheard/Thing"),
                item("/_currency/Credits"),
            ],
            ..Default::default()
        };
        let names: HashMap<String, String> = [
            ("/Lotus/Types/Items/MiscItems/Known", "Known"),
            ("/Lotus/Types/Items/MiscItems/InMisc", "In Misc"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
        let categories: HashMap<String, String> = [
            ("/Lotus/Types/Items/MiscItems/Known", "Resources"),
            ("/Lotus/Types/Items/MiscItems/InMisc", "Miscellaneous"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();

        let entries = logged(|| log_unmatched_paths(&blob, &names, &categories, &HashSet::new()));
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert_eq!(entry.source, "catalogue");
        let field = |key: &str| {
            entry
                .fields
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(field("no_catalogue_entry"), Some("1"));
        assert_eq!(field("misc_fallback"), Some("1"));
        assert_eq!(
            field("no_catalogue_entry_examples"),
            Some("/Lotus/Types/Unheard/Thing")
        );
        assert_eq!(
            field("misc_fallback_examples"),
            Some("/Lotus/Types/Items/MiscItems/InMisc")
        );
    }

    #[test]
    fn nothing_is_logged_when_everything_is_placed() {
        let blob = BlobInventory {
            stackable_items: vec![item("/_currency/Credits")],
            ..Default::default()
        };
        let entries = logged(|| {
            log_unmatched_paths(&blob, &HashMap::new(), &HashMap::new(), &HashSet::new())
        });
        assert!(entries.is_empty());
    }
}
