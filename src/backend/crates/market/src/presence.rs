//! When HexDesk changes the player's warframe.market status on its own.

/// How often the status is checked while logged in, in milliseconds.
pub const STATUS_POLL_MS: i64 = 2 * 60_000;

/// The statuses a player can choose; warframe.market sets "offline" itself.
pub const SETTABLE_STATUSES: [&str; 3] = ["online", "ingame", "invisible"];

pub fn is_settable(status: &str) -> bool {
    SETTABLE_STATUSES.contains(&status)
}

/// What a status check does with the status warframe.market reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusCheck {
    /// Take the reported status.
    Take(String),
    /// warframe.market dropped the player to offline: set the status they
    /// had again.
    SetAgain(String),
}

/// The step after warframe.market reported `fetched` while HexDesk last knew
/// `known`.
pub fn status_check(known: &str, fetched: &str) -> StatusCheck {
    if fetched == "offline" && is_settable(known) {
        StatusCheck::SetAgain(known.to_string())
    } else {
        StatusCheck::Take(fetched.to_string())
    }
}

/// Whether going invisible after `minutes` is due at `now_ms` for a timer
/// started at `armed_at_ms`.
pub fn auto_invisible_due(armed_at_ms: i64, minutes: u32, now_ms: i64) -> bool {
    now_ms - armed_at_ms >= i64::from(minutes) * 60_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_status_is_set_again_and_any_other_report_is_taken() {
        assert_eq!(
            status_check("ingame", "offline"),
            StatusCheck::SetAgain("ingame".to_string())
        );
        assert_eq!(
            status_check("online", "invisible"),
            StatusCheck::Take("invisible".to_string())
        );
        assert_eq!(
            status_check("offline", "offline"),
            StatusCheck::Take("offline".to_string()),
            "offline is not a status to set again"
        );
    }

    #[test]
    fn going_invisible_is_due_once_the_minutes_have_passed() {
        assert!(!auto_invisible_due(1_000, 30, 1_000 + 30 * 60_000 - 1));
        assert!(auto_invisible_due(1_000, 30, 1_000 + 30 * 60_000));
    }
}
