//! The requests for the Riven database sheet.

use hexdesk_model::Request;

const SHEET_ID: &str = "1zbaeJBuBn44cbVKzJins_E3hTDpnmvOk8heYN-G8yy8";

/// The tabs that hold weapons: primary, secondary, melee, archwing and other.
/// The sheet's legend tab (1687910063) holds none.
pub const TABS: &[u64] = &[0, 1505239276, 1413904270, 289737427, 965095749];

/// One tab as CSV.
pub fn tab(gid: u64) -> Request {
    Request::get(format!(
        "https://docs.google.com/spreadsheets/d/{SHEET_ID}/export?format=csv&gid={gid}"
    ))
}
