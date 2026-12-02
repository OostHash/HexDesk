//! HexDesk persistence: crash-safe file writes, the SQLite database and the
//! settings.json store.
//!
//! Nothing here depends on Tauri, so the rules for how settings are read,
//! defaulted and written can be tested on their own.

mod atomic;
mod db;
mod player_state;
mod repository;
pub mod settings;

pub use atomic::atomic_write;
pub use db::{open_database, Migration};
pub use player_state::{load_player_state, migrate_player_state, save_player_state};
pub use repository::{Database, QuantityChange, SavedRiven, SnapshotPoint, TrackedItem, Trade};
pub use settings::{Changes, FeedbackFrequency, Map, Settings, Snapshot};
