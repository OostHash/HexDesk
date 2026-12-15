//! HexDesk worldstate: what runs in the game now, without any I/O.
//!
//! The crate describes the requests and reads the answers; the app sends them
//! through `hexdesk-net`, stores the names and publishes the results.
//!
//! - [`api`]: the requests for the worldstate, its names and the news.
//! - [`Names`]: the English text of language paths and the solar nodes.
//! - [`parse`]: the worldstate in the shape the frontend reads.
//! - [`duviri_cycle`], [`duviri_upcoming`], [`next_daily_reset`] and [`next_weekly_reset`]: the
//!   timers that follow the clock.
//! - [`circuit_week`]: what The Circuit offers this week.
//! - [`archon_of_week`] and [`calendar_rewards`]: the archon of the Archon
//!   Hunt and the rewards of the 1999 calendar of this week.
//! - [`TraderMemory`]: what Baro Ki'Teer and Varzia sell, remembered between
//!   visits.
//! - [`current_bounties`]: the bounties with their reward tables.
//! - [`BountyCycle`]: the bounties of the Zariman, Cavia and the Hex, which the
//!   worldstate does not list.
//! - [`Arbitrations`]: the arbitration of every hour, which the worldstate does
//!   not list.
//! - [`Incursions`]: the Steel Path Incursions of each day, which the
//!   worldstate does not list.
//! - [`gift_rewards`]: what the alerts of Gift From The Lotus give.
//! - [`invasion_rewards`]: what the nodes of the invasions give.
//! - [`parse_news`]: the official announcements from Steam.
//! - [`is_news`]: whether an answer lists news.
//! - [`FissureWatch`] and [`FissureAlerts`]: the fissures the player watches
//!   and which of them to announce.
//! - [`check_worldstate`], [`check_news`] and [`check_names`]: whether an
//!   answer may replace the last valid one.

pub mod api;
mod arbitration;
mod bounties;
mod check;
mod clock;
mod cycle;
mod incursions;
mod invasions;
mod names;
mod news;
mod parse;
mod traders;
mod watch;
mod weekly;

pub use arbitration::Arbitrations;
pub use bounties::{current_bounties, Bounty, CycleNames};
pub use check::{check_names, check_news, check_worldstate, AnswerError, NamesKind};
pub use clock::{duviri_cycle, duviri_upcoming, next_daily_reset, next_weekly_reset, DuviriCycle};
pub use cycle::BountyCycle;
pub use incursions::Incursions;
pub use invasions::invasion_rewards;
pub use names::{Names, Node};
pub use news::{is_news, parse_news};
pub use parse::{
    active_nightwave_tag, circuit_week, gift_rewards, is_worldstate, parse, CircuitWeek,
};
pub use traders::{
    schedule, Trader, TraderMemory, TraderOffer, TraderPrice, TraderSchedule, TraderVisit, AYA,
    CREDITS, DUCATS, REGAL_AYA,
};
pub use watch::{
    active_fissures, alert_text, format_duration, matches_watch, watched_fissures, watches_from,
    ActiveFissure, FissureAlerts, FissureWatch,
};
pub use weekly::{archon_of_week, calendar_rewards};
