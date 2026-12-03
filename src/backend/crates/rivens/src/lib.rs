//! HexDesk rivens: the community Riven database and what it says about a
//! roll, without any I/O.
//!
//! The database is a Google Sheet with one tab per weapon class. The crate
//! describes the tab requests and reads the CSV answers; the app fetches
//! them, stores them and publishes the [`Database`].
//!
//! - [`api`]: the tab requests.
//! - [`Database`]: the recommended stats per weapon, built only from every tab.
//! - [`check_tabs`]: whether a fetch may replace the last valid database.
//! - [`analyze`]: how a roll compares with the recommendations.
//! - [`owned_rivens`]: the rivens the player owns, with their stats and how
//!   warframe.market lists them.

mod analysis;
pub mod api;
mod database;
mod owned;
mod parse;

pub use analysis::{analyze, AlternativeResult, RivenAnalysis, VerdictLevel};
pub use database::{check_tabs, Database, TabsError};
pub use owned::{
    challenge_text, owned_rivens, riven_category, riven_weapon_slug, OwnedRiven, OwnedRivens,
    RawStat, RivenCounts, RivenStage, RivenView, StatView, WfmAttribute,
};
pub use parse::{parse_tab, RivenEntry};
