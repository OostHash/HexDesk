//! How HexDesk sets the player's warframe.market status, by the rules in
//! "How to properly set user status" of the warframe.market WebSocket
//! documentation (<https://42bytes.notion.site/Websockets-1d8515beb0be806a87e9e0fc71aad9aa>):
//! the server is the source of truth, a status is never set blindly, and a
//! status without a duration lasts while a client of the player is
//! connected.

use crate::socket::{ChosenStatus, Keep, Status, StatusReport};

/// The shortest and longest `duration` warframe.market accepts, in seconds.
pub const MIN_DURATION_S: u32 = 60;
pub const MAX_DURATION_S: u32 = 6 * 60 * 60;

impl ChosenStatus {
    /// The status a command names: "online", "ingame" or "invisible".
    pub fn parse(text: &str) -> Option<ChosenStatus> {
        match text {
            "online" => Some(ChosenStatus::Online),
            "ingame" => Some(ChosenStatus::InGame),
            "invisible" => Some(ChosenStatus::Invisible),
            _ => None,
        }
    }
}

impl Status {
    /// Whether other players see the player: online or in game.
    pub fn is_visible(self) -> bool {
        matches!(self, Status::Online | Status::InGame)
    }
}

/// How long a chosen status lasts. A visible status lasts the minutes the
/// player chose for going invisible; then warframe.market ends it itself
/// (invisible while a client of theirs is connected, else offline). Without
/// that choice, and for invisible, it lasts while HexDesk is connected.
pub fn keep_for(status: ChosenStatus, invisible_after_minutes: Option<u32>) -> Keep {
    match invisible_after_minutes {
        Some(minutes) if status != ChosenStatus::Invisible => Keep::Seconds(
            minutes
                .saturating_mul(60)
                .clamp(MIN_DURATION_S, MAX_DURATION_S),
        ),
        _ => Keep::WhileConnected,
    }
}

/// Whether HexDesk may set the player invisible on its own, from the status
/// warframe.market reported: only when they are visible. An invisible or
/// offline player, perhaps set so from another client, is left alone.
pub fn may_go_invisible(reported: Status) -> bool {
    reported.is_visible()
}

/// What HexDesk knows about the player's status on the open connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusLink {
    /// The last status warframe.market reported on this connection; `None`
    /// until it has.
    reported: Option<StatusReport>,
    /// "Go invisible on start" is still to be decided, on the first report.
    start_pending: bool,
}

impl StatusLink {
    /// A link for a connection opened at start, where the first report
    /// decides "Go invisible on start", or later, such as after a login.
    pub fn new(at_start: bool) -> StatusLink {
        StatusLink {
            reported: None,
            start_pending: at_start,
        }
    }

    /// Takes a report warframe.market sent on its own, after sign-in or when
    /// the status changed elsewhere. Returns whether HexDesk now goes
    /// invisible: only on the first report after start, with "Go invisible
    /// on start" on and the player visible.
    pub fn reported(&mut self, report: StatusReport, invisible_on_start: bool) -> bool {
        self.reported = Some(report);
        std::mem::take(&mut self.start_pending)
            && invisible_on_start
            && may_go_invisible(report.status)
    }

    /// Takes warframe.market's answer to a status HexDesk set.
    pub fn set(&mut self, report: StatusReport) {
        self.reported = Some(report);
    }

    /// The connection is gone, so what it reported no longer holds. A start
    /// that was not decided stays pending for the next connection.
    pub fn lost(&mut self) {
        self.reported = None;
    }

    /// Whether HexDesk may set a status: only after warframe.market reported
    /// the current one on this connection, never blindly.
    pub fn may_set(&self) -> bool {
        self.reported.is_some()
    }

    /// The status last reported on this connection.
    pub fn status(&self) -> Option<StatusReport> {
        self.reported
    }

    /// Whether "Go invisible on close" sets the player invisible: only when
    /// warframe.market reported them visible on this connection.
    pub fn invisible_on_close(&self, invisible_on_close: bool) -> bool {
        invisible_on_close && self.reported.is_some_and(|r| may_go_invisible(r.status))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visible_status_lasts_the_chosen_minutes_within_the_limits() {
        assert_eq!(
            keep_for(ChosenStatus::Online, Some(30)),
            Keep::Seconds(1_800)
        );
        assert_eq!(
            keep_for(ChosenStatus::InGame, Some(0)),
            Keep::Seconds(MIN_DURATION_S)
        );
        assert_eq!(
            keep_for(ChosenStatus::InGame, Some(480)),
            Keep::Seconds(MAX_DURATION_S)
        );
    }

    #[test]
    fn without_a_choice_and_for_invisible_a_status_lasts_while_connected() {
        assert_eq!(keep_for(ChosenStatus::Online, None), Keep::WhileConnected);
        assert_eq!(
            keep_for(ChosenStatus::Invisible, Some(30)),
            Keep::WhileConnected
        );
    }

    #[test]
    fn only_a_visible_player_is_set_invisible() {
        assert!(may_go_invisible(Status::Online));
        assert!(may_go_invisible(Status::InGame));
        assert!(!may_go_invisible(Status::Invisible));
        assert!(!may_go_invisible(Status::Offline));
    }

    fn report(status: Status) -> StatusReport {
        StatusReport {
            status,
            set_at_ms: None,
            until_ms: None,
        }
    }

    #[test]
    fn no_status_is_set_before_warframe_market_reported_one_on_the_connection() {
        let mut link = StatusLink::new(false);
        assert!(!link.may_set());
        link.reported(report(Status::Offline), false);
        assert!(link.may_set());
        link.lost();
        assert!(!link.may_set());
        assert_eq!(link.status(), None);
    }

    #[test]
    fn going_invisible_on_start_is_decided_once_on_the_first_report() {
        let mut link = StatusLink::new(true);
        assert!(link.reported(report(Status::Online), true));
        assert!(!link.reported(report(Status::Online), true));

        let mut link = StatusLink::new(true);
        assert!(!link.reported(report(Status::Invisible), true));
        assert!(!link.reported(report(Status::Online), true));
    }

    #[test]
    fn going_invisible_on_start_needs_the_setting_and_a_start() {
        assert!(!StatusLink::new(true).reported(report(Status::InGame), false));
        assert!(!StatusLink::new(false).reported(report(Status::InGame), true));
    }

    #[test]
    fn a_start_not_yet_decided_waits_for_the_next_connection() {
        let mut link = StatusLink::new(true);
        link.lost();
        assert!(link.reported(report(Status::InGame), true));
    }

    #[test]
    fn going_invisible_on_close_needs_a_visible_report_on_the_connection() {
        let mut link = StatusLink::new(false);
        assert!(!link.invisible_on_close(true));
        link.reported(report(Status::Online), false);
        assert!(link.invisible_on_close(true));
        assert!(!link.invisible_on_close(false));
        link.set(report(Status::Invisible));
        assert!(!link.invisible_on_close(true));
    }

    #[test]
    fn a_command_names_only_a_status_the_player_can_choose() {
        assert_eq!(ChosenStatus::parse("ingame"), Some(ChosenStatus::InGame));
        assert_eq!(ChosenStatus::parse("offline"), None);
        assert_eq!(ChosenStatus::parse("Online"), None);
    }
}
