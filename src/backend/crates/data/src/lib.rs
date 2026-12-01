//! HexDesk data: what the screens show of an item, composed in one place
//! from the catalogue and what the player owns, without any I/O.
//!
//! The app hands in a catalogue snapshot and the player's [`Holdings`]; the
//! crate joins them, so every screen that shows an item shows the same
//! facts.
//!
//! - [`ItemView`]: one item with its details, copies, relics and parts.
//! - [`ItemSummary`]: every listed item with what the player owns, for the
//!   lists.
//! - [`RecipeNode`] and [`SetSummary`]: recipes and prime sets with what is
//!   owned of every part and the relics that drop it.

mod crafting;
mod holdings;
mod summary;
mod view;

pub use crafting::{recipe, set_summaries, RecipeNode, Relics, SetPart, SetSummary};

pub use holdings::{Copies, Holdings};
pub use summary::{item_summaries, ItemSummary};
pub use view::{item_view, relic_sources_of, ComponentView, ItemView, RelicOwned, RelicSource};
