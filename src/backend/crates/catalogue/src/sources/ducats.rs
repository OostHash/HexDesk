//! Ducat values: the drop-rarity formula and the curated exceptions to it.

use std::collections::{HashMap, HashSet};

use tracing::warn;

/// Hand-curated exceptions where a prime part's ducat value doesn't follow the
/// standard drop-rarity formula (`ducat_value_from_rarities`). Mirrors the Warframe
/// Wiki's `Module:Void/data` `DUCAT_EXCEPTIONS` table. The authoritative copy lives
/// in the `HexDeskPricing` mirror (`DUCAT_EXCEPTIONS_URL`) — not the wiki
/// directly, so no per-user runtime dependency on it is added — and gets fetched
/// through the same catalogue source pipeline as Relics/ExportRecipes/etc, which
/// means a new exception can ship without a HexDesk release. This bundled copy
/// is only the offline/first-run fallback for when that fetch fails.
/// Keys are lowercased full item+part display names.
const DUCAT_EXCEPTIONS_JSON: &str = include_str!("../../data/ducat_exceptions.json");

fn parse_ducat_exceptions_value(v: &serde_json::Value) -> Option<HashMap<String, u32>> {
    let obj = v.get("exceptions")?.as_object()?;
    Some(
        obj.iter()
            .filter_map(|(k, v)| v.as_u64().map(|n| (k.to_lowercase(), n as u32)))
            .collect(),
    )
}

pub(crate) fn load_ducat_exceptions(fetched: Option<&serde_json::Value>) -> HashMap<String, u32> {
    if let Some(map) = fetched.and_then(parse_ducat_exceptions_value) {
        if !map.is_empty() {
            return map;
        }
    }
    let bundled: serde_json::Value = match serde_json::from_str(DUCAT_EXCEPTIONS_JSON) {
        Ok(v) => v,
        Err(e) => {
            warn!(error = %e, "failed to parse bundled ducat_exceptions.json");
            return HashMap::new();
        }
    };
    parse_ducat_exceptions_value(&bundled).unwrap_or_default()
}

/// Derive a prime part/blueprint's ducat value from the set of rarities it drops as
/// across all relics that carry it. WFCD's `components[]` sub-objects carry no
/// `ducats` field and WFCD stores the value nowhere else. The Warframe Wiki
/// computes it the same way: it is a pure function of drop rarity.
/// "Bronze"/"Silver"/"Gold" = Common/Uncommon/Rare, as in `RelicReward::rarity`.
pub(crate) fn ducat_value_from_rarities(rarities: &HashSet<&str>) -> Option<u32> {
    let bronze = rarities.contains("Bronze");
    let silver = rarities.contains("Silver");
    let gold = rarities.contains("Gold");
    if bronze && gold {
        return Some(25);
    }
    if bronze && silver {
        return Some(25);
    }
    if silver && gold {
        return Some(65);
    }
    if gold {
        return Some(100);
    }
    if silver {
        return Some(45);
    }
    if bronze {
        return Some(15);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── ducat_value_from_rarities / load_ducat_exceptions ──────────────────
    // Ducat value is derived from drop rarity, matching the Warframe Wiki's own
    // Module:Void/data formula, plus a small exceptions table for parts that
    // don't follow it.

    #[test]
    fn ducat_formula_matches_single_rarity_tiers() {
        assert_eq!(
            ducat_value_from_rarities(&["Bronze"].into_iter().collect()),
            Some(15)
        );
        assert_eq!(
            ducat_value_from_rarities(&["Silver"].into_iter().collect()),
            Some(45)
        );
        assert_eq!(
            ducat_value_from_rarities(&["Gold"].into_iter().collect()),
            Some(100)
        );
    }

    #[test]
    fn ducat_formula_matches_mixed_rarity_tiers() {
        assert_eq!(
            ducat_value_from_rarities(&["Bronze", "Gold"].into_iter().collect()),
            Some(25)
        );
        assert_eq!(
            ducat_value_from_rarities(&["Bronze", "Silver"].into_iter().collect()),
            Some(25)
        );
        assert_eq!(
            ducat_value_from_rarities(&["Silver", "Gold"].into_iter().collect()),
            Some(65)
        );
    }

    #[test]
    fn ducat_formula_none_for_empty_rarities() {
        assert_eq!(ducat_value_from_rarities(&HashSet::new()), None);
    }

    #[test]
    fn ducat_exceptions_fall_back_to_bundled_copy_when_nothing_was_fetched() {
        let exceptions = load_ducat_exceptions(None);
        assert!(
            !exceptions.is_empty(),
            "bundled ducat_exceptions.json should parse to a non-empty map"
        );
        // Sanity-check a couple of entries against the wiki's DUCAT_EXCEPTIONS table.
        assert_eq!(exceptions.get("akstiletto prime receiver"), Some(&45));
        assert_eq!(exceptions.get("forma blueprint"), Some(&0));
        // The "_comment" key must never leak in as a fake exception entry.
        assert!(!exceptions.contains_key("_comment"));
    }

    #[test]
    fn ducat_exceptions_prefer_the_fetched_mirror_over_the_bundled_copy() {
        let fetched = serde_json::json!({ "exceptions": { "soma prime blueprint": 999 } });
        let exceptions = load_ducat_exceptions(Some(&fetched));
        assert_eq!(exceptions.get("soma prime blueprint"), Some(&999));
        // Only the fetched map is used — it does not merge with the bundled one.
        assert!(!exceptions.contains_key("akstiletto prime receiver"));
    }

    #[test]
    fn ducat_exceptions_fall_back_when_the_fetched_body_is_empty_or_malformed() {
        assert_eq!(
            load_ducat_exceptions(Some(&serde_json::json!({ "exceptions": {} })))
                .get("forma blueprint"),
            Some(&0)
        );
        assert_eq!(
            load_ducat_exceptions(Some(&serde_json::json!({ "not_exceptions": {} })))
                .get("forma blueprint"),
            Some(&0)
        );
    }
}
