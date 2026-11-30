//! HexDesk catalogue: what exists in the game, built from the catalogue
//! sources without any I/O.
//!
//! The app fetches the bodies [`sources`] lists and hands them to [`build`],
//! which returns the items, recipes, relic drops and rewards, blueprint names
//! and syndicate offerings in one [`FetchResult`].
//!
//! - [`sources`]: the upstream files, and one module per source that parses
//!   it: WFCD items and relics, Public Export Plus, syndicates, the wiki
//!   reward names and the ducat exceptions.
//! - [`build`]: the rules that join the sources into one catalogue.

mod build;
mod names;
mod recipes;
pub mod sources;
mod types;

pub use build::{build, Bodies};
pub use sources::wfcd_items::fallback_items;
pub use types::{FetchResult, RecipeComponent, RelicReward, SyndicateOffer, WfcdItem};
