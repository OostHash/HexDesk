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

mod holdings;
mod summary;
mod view;

pub use holdings::{Copies, Holdings};
pub use summary::{item_summaries, ItemSummary};
pub use view::{item_view, ComponentView, ItemView, RelicOwned, RelicSource};
