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

impl ChosenStatus {
    /// Whether the status can be kept for a chosen time: only a visible one.
    pub fn takes_duration(self) -> bool {
        self != ChosenStatus::Invisible
    }
}

impl Status {
    /// Whether other players see the player: online or in game.
    pub fn is_visible(self) -> bool {
        matches!(self, Status::Online | Status::InGame)
    }
}

/// How long a chosen status lasts: the minutes the player chose to keep a
/// visible status, after which warframe.market ends it itself (invisible
/// while a client of theirs is connected, else offline), or without a choice
/// while a client is connected. Invisible has no duration.
pub fn keep_for(status: ChosenStatus, minutes: Option<u32>) -> Keep {
    match minutes {
        Some(minutes) if status.takes_duration() => Keep::Seconds(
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

/// Where the connection to warframe.market is, as the UI shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    /// No connection: logged out, or closed for good until the next login.
    Closed,
    /// Signed in and intentionally disconnected while not visible.
    Idle,
    /// Connecting, or connected but without a status report yet.
    Connecting,
    /// The connection was lost or could not be made, and HexDesk tries again.
    Reconnecting,
    /// Connected, with the current status reported.
    Connected,
}

impl Connection {
    pub fn as_str(self) -> &'static str {
        match self {
            Connection::Closed => "closed",
            Connection::Idle => "idle",
            Connection::Connecting => "connecting",
            Connection::Reconnecting => "reconnecting",
            Connection::Connected => "connected",
        }
    }
}

/// What HexDesk knows about the player's status on the open connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusLink {
    /// The last status warframe.market reported on this connection; `None`
    /// until it has.
    reported: Option<StatusReport>,
    /// "Go invisible on start" is still to be decided, on the first report.
    start_pending: bool,
    connection: Connection,
}

impl StatusLink {
    /// A link for a connection opened at start, where the first report
    /// decides "Go invisible on start", or later, such as after a login.
    pub fn new(at_start: bool) -> StatusLink {
        StatusLink {
            reported: None,
            start_pending: at_start,
            connection: Connection::Connecting,
        }
    }

    /// A link without a connection, as when logged out.
    pub fn closed() -> StatusLink {
        StatusLink {
            connection: Connection::Closed,
            ..StatusLink::new(false)
        }
    }

    /// Takes a report warframe.market sent on its own, after sign-in or when
    /// the status changed elsewhere. Returns whether HexDesk now goes
    /// invisible: only on the first report after start, with "Go invisible
    /// on start" on and the player visible.
    pub fn reported(&mut self, report: StatusReport, invisible_on_start: bool) -> bool {
        self.set(report);
        std::mem::take(&mut self.start_pending)
            && invisible_on_start
            && may_go_invisible(report.status)
    }

    /// Takes warframe.market's answer to a status HexDesk set.
    pub fn set(&mut self, report: StatusReport) {
        self.reported = Some(report);
        self.connection = Connection::Connected;
    }

    /// The connection is being made again, or for the first time.
    pub fn connecting(&mut self) {
        self.reported = None;
        if self.connection != Connection::Reconnecting {
            self.connection = Connection::Connecting;
        }
    }

    /// The connection is gone and HexDesk tries again, so what it reported
    /// no longer holds. A start that was not decided stays pending for the
    /// next connection.
    pub fn lost(&mut self) {
        self.reported = None;
        self.connection = Connection::Reconnecting;
    }

    /// The connection is closed for good.
    pub fn close(&mut self) {
        self.reported = None;
        self.connection = Connection::Closed;
    }

    /// Drops the socket's report while keeping the session available on demand.
    pub fn idle(&mut self) {
        self.reported = None;
        self.connection = Connection::Idle;
    }

    pub fn connection(&self) -> Connection {
        self.connection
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
    fn a_status_lasts_the_chosen_minutes_within_the_limits() {
        assert_eq!(
            keep_for(ChosenStatus::Online, Some(30)),
            Keep::Seconds(1_800)
        );
        assert_eq!(
            keep_for(ChosenStatus::InGame, Some(0)),
            Keep::Seconds(MIN_DURATION_S)
        );
        assert_eq!(
            keep_for(ChosenStatus::Online, Some(480)),
            Keep::Seconds(MAX_DURATION_S)
        );
    }

    #[test]
    fn without_a_choice_a_status_lasts_while_connected() {
        assert_eq!(keep_for(ChosenStatus::Online, None), Keep::WhileConnected);
    }

    #[test]
    fn invisible_clears_the_duration_whatever_the_choice() {
        assert!(!ChosenStatus::Invisible.takes_duration());
        assert_eq!(
            keep_for(ChosenStatus::Invisible, Some(60)),
            Keep::WhileConnected
        );
        assert_eq!(
            keep_for(ChosenStatus::Invisible, None),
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
    fn the_connection_is_connected_once_the_status_is_reported() {
        let mut link = StatusLink::new(false);
        assert_eq!(link.connection(), Connection::Connecting);
        link.reported(report(Status::Online), false);
        assert_eq!(link.connection(), Connection::Connected);
    }

    #[test]
    fn a_lost_connection_reconnects_until_a_status_is_reported_again() {
        let mut link = StatusLink::new(false);
        link.reported(report(Status::Online), false);
        link.lost();
        assert_eq!(link.connection(), Connection::Reconnecting);
        link.connecting();
        assert_eq!(link.connection(), Connection::Reconnecting);
        link.reported(report(Status::Online), false);
        assert_eq!(link.connection(), Connection::Connected);
    }

    #[test]
    fn a_closed_link_sets_no_status() {
        let mut link = StatusLink::new(false);
        link.reported(report(Status::Online), false);
        link.close();
        assert_eq!(link.connection(), Connection::Closed);
        assert!(!link.may_set());
        assert_eq!(StatusLink::closed().connection(), Connection::Closed);
    }

    #[test]
    fn reopening_an_idle_link_needs_a_fresh_status_report() {
        let mut link = StatusLink::new(false);
        link.reported(report(Status::Invisible), false);
        link.idle();
        assert_eq!(link.connection(), Connection::Idle);
        assert!(!link.may_set());

        link.connecting();
        assert_eq!(link.connection(), Connection::Connecting);
        assert!(!link.may_set());
        link.reported(report(Status::Online), false);
        assert!(link.may_set());
    }

    #[test]
    fn a_command_names_only_a_status_the_player_can_choose() {
        assert_eq!(ChosenStatus::parse("ingame"), Some(ChosenStatus::InGame));
        assert_eq!(ChosenStatus::parse("offline"), None);
        assert_eq!(ChosenStatus::parse("Online"), None);
    }
}
