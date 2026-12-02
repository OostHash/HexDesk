//! The requests for the Riven database sheet.

use hexdesk_model::{Request, SourcePolicy, MIB};

const SHEET_ID: &str = "1zbaeJBuBn44cbVKzJins_E3hTDpnmvOk8heYN-G8yy8";

/// Where the sheet may come from. Google answers a CSV export with a redirect
/// to a host under `googleusercontent.com`. A tab is well under a megabyte.
pub fn source_policy() -> SourcePolicy {
    SourcePolicy::new(
        "Riven sheet",
        "docs.google.com",
        Some("/spreadsheets/d/"),
        4 * MIB,
    )
    .redirecting_to(&[".googleusercontent.com"])
}

/// The tabs that hold weapons: primary, secondary, melee, archwing and other.
/// The sheet's legend tab (1687910063) holds none.
pub const TABS: &[u64] = &[0, 1505239276, 1413904270, 289737427, 965095749];

/// One tab as CSV.
pub fn tab(gid: u64) -> Request {
    Request::get(format!(
        "https://docs.google.com/spreadsheets/d/{SHEET_ID}/export?format=csv&gid={gid}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tab_has_a_source_policy() {
        let policy = source_policy();
        for &gid in TABS {
            assert!(policy.covers(&tab(gid).url));
        }
        // Where Google answers a CSV export.
        assert!(policy.allows_redirect("https://doc-0g-as-sheets.googleusercontent.com/export"));
    }
}
