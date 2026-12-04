//! How HexDesk sets the player's warframe.market status, by the rules in
//! "How to properly set user status" of the warframe.market WebSocket
//! documentation (<https://42bytes.notion.site/Websockets-1d8515beb0be806a87e9e0fc71aad9aa>):
//! the server is the source of truth, a status is never set blindly, and a
//! status lasts as long as its `duration`.

/// How often the status is read while logged in, in milliseconds.
pub const STATUS_POLL_MS: i64 = 2 * 60_000;

/// The statuses a player can choose; warframe.market sets "offline" itself.
pub const SETTABLE_STATUSES: [&str; 3] = ["online", "ingame", "invisible"];

/// The shortest and longest `duration` warframe.market accepts, in seconds.
pub const MIN_DURATION_S: u32 = 60;
pub const MAX_DURATION_S: u32 = 6 * 60 * 60;

pub fn is_settable(status: &str) -> bool {
    SETTABLE_STATUSES.contains(&status)
}

/// Whether other players see the player: online or in game.
pub fn is_visible(status: &str) -> bool {
    matches!(status, "online" | "ingame")
}

/// How long `status` lasts, in seconds. HexDesk does not stay connected, so
/// every status needs one. A visible status lasts the minutes the player
/// chose for going invisible; then warframe.market ends it itself (invisible
/// while another client of theirs is connected, else offline). Without that
/// choice, and for invisible, it lasts as long as warframe.market allows.
pub fn status_duration(status: &str, invisible_after_minutes: Option<u32>) -> u32 {
    match invisible_after_minutes {
        Some(minutes) if is_visible(status) => minutes
            .saturating_mul(60)
            .clamp(MIN_DURATION_S, MAX_DURATION_S),
        _ => MAX_DURATION_S,
    }
}

/// Whether HexDesk may set the player invisible on its own, from the status
/// warframe.market reported: only when they are visible. An invisible or
/// offline player, perhaps set so from another client, is left alone.
pub fn may_go_invisible(reported: &str) -> bool {
    is_visible(reported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visible_status_lasts_the_chosen_minutes_within_the_limits() {
        assert_eq!(status_duration("online", Some(30)), 1_800);
        assert_eq!(status_duration("ingame", Some(0)), MIN_DURATION_S);
        assert_eq!(status_duration("ingame", Some(480)), MAX_DURATION_S);
        assert_eq!(status_duration("online", None), MAX_DURATION_S);
        assert_eq!(status_duration("invisible", Some(30)), MAX_DURATION_S);
    }

    #[test]
    fn only_a_visible_player_is_set_invisible() {
        assert!(may_go_invisible("online"));
        assert!(may_go_invisible("ingame"));
        assert!(!may_go_invisible("invisible"));
        assert!(!may_go_invisible("offline"));
    }
}
