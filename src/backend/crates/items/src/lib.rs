//! HexDesk item details: what a mod, arcane, weapon, warframe, companion or
//! other item is and does, from the WFCD item data (<https://github.com/WFCD/warframe-items>).
//!
//! The crate has no I/O. The app hands it the category files it stores
//! (`Mods.json`, `Arcanes.json`, `Primary.json`, `Warframes.json`, ...);
//! [`Index`] answers the details of one item by its unique name and the few
//! facts an item card shows.

pub mod details;
pub mod gear;
pub mod parse;
pub mod plain;
pub mod text;

pub use details::{drain_at, ArcaneDetails, CardMeta, Drop, ItemDetails, ModDetails, RankStats};
pub use gear::{
    Ability, CompanionDetails, Component, Crafting, DamageShare, FrameDetails, WeaponDetails,
};
pub use parse::Index;
pub use plain::PlainDetails;
