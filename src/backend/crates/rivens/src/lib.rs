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
//! - [`rolled_stat_class`], [`compare_rolls`]: what the riven overlay says
//!   about each stat of a read card and about a reroll.
//! - [`owned_rivens`]: the rivens the player owns, with their stats and how
//!   warframe.market lists them.

mod analysis;
pub mod api;
mod database;
mod judge;
mod owned;
mod parse;

pub use analysis::{analyze, AlternativeResult, RivenAnalysis, RollStat, VerdictLevel, ROLL_STATS};
pub use database::{check_tabs, Database, TabsError};
pub use judge::{
    compare_rolls, original_stat_class, rank_alternatives, rolled_stat_class, RollComparison,
    RollVerdict, StatClass,
};
pub use owned::{
    challenge_text, owned_rivens, riven_category, riven_weapon_slug, OwnedRiven, OwnedRivens,
    RawStat, RivenCounts, RivenStage, RivenView, StatView, VeiledRivens, WfmAttribute, DISPOSITION,
};
pub use parse::{parse_tab, RivenEntry, Wanted};
