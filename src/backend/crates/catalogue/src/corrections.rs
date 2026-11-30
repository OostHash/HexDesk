//! Curated corrections: per-path overrides of the catalogue's name, category
//! and tradeability.

use std::collections::HashMap;

/// One hand-curated override for a specific Lotus path. Every field but the
/// path is optional, so a minimal entry can leave out what it does not change.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct CorrectionEntry {
    pub path: String,
    /// Display name override. Required unless category is "Ignored".
    pub name: Option<String>,
    /// Display category override, or "Ignored" to suppress the path everywhere.
    pub category: Option<String>,
    /// Explicit WFM tradeability flag. `false` means skip all WFM price lookups.
    /// When absent the app auto-detects from ducat_price / category.
    pub tradeable_wfm: Option<bool>,
    /// True when this item is stackable (quantity shown rather than binary owned).
    pub is_stackable: Option<bool>,
}

/// The corrections by path: the bundled list, then the user's list, whose
/// entries replace bundled ones for the same path. A list that does not
/// parse adds nothing.
pub fn merge_corrections(bundled: &str, user: Option<&str>) -> HashMap<String, CorrectionEntry> {
    let parse = |text: &str| serde_json::from_str::<Vec<CorrectionEntry>>(text).unwrap_or_default();
    parse(bundled)
        .into_iter()
        .chain(user.map(parse).unwrap_or_default())
        .map(|e| (e.path.clone(), e))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_entries_replace_bundled_ones_per_path() {
        let bundled = r#"[{"path":"/A","name":"Bundled A"},{"path":"/B","name":"B"}]"#;
        let user = r#"[{"path":"/A","name":"User A"}]"#;
        let merged = merge_corrections(bundled, Some(user));
        assert_eq!(merged["/A"].name.as_deref(), Some("User A"));
        assert_eq!(merged["/B"].name.as_deref(), Some("B"));
        assert_eq!(merge_corrections(bundled, Some("not json")).len(), 2);
    }
}
