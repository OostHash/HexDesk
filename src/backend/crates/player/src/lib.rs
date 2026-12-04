//! HexDesk player state: what the player owns, where each count comes from,
//! and what that means for item sets.
//!
//! The crate has no I/O. The app hands it the catalogue (items and recipes)
//! and an [`Inventory`]: the last inventory scan, rewards seen in EE.log since
//! then and Foundry jobs, each with its time. Every count it returns carries
//! the [`Evidence`] it was made from, so an overlay can log why it says an
//! item is owned or missing.
//!
//! [`ScanState`] keeps what each section of the account blob last said, so a
//! blob that lacks a section updates every other section and keeps that one.
//! [`PlayerState`] is what the player owns, kept between runs.
//! [`ItemUpgrades`] is the Archon Shards and Forma it holds, as the screens
//! show them.

pub mod catalogue;
mod changes;
pub mod ee_log;
pub mod inventory;
mod observed;
pub mod reward_pick;
pub mod scan;
pub mod sets;
pub mod state;
mod upgrades;

pub use catalogue::{Catalogue, Item, RecipeLine};
pub use changes::{
    mod_rank_changes, quantity_changes, recent_changes, InventoryChange, LoggedChange,
    RecentChange, RecentWindow,
};
pub use inventory::{Count, Evidence, Inventory, Source};
pub use observed::{apply_blob_inventory, crafting_jobs, CraftingJob, ObservedState};
pub use scan::{SavedScan, SavedSection, ScanOutcome, ScanState, SectionOutcome, EMPTY_AFTER};
pub use sets::{RewardCard, SetPart};
pub use state::{is_unique_path, modular_component_path, ModularPart, OwnedItem, PlayerState};
pub use upgrades::{shard_view, ItemUpgrades, ShardView};

/// Milliseconds since the Unix epoch.
pub type Millis = i64;
