//! Code that differs per operating system.
//!
//! Every module offers one interface with a Windows implementation and a
//! fallback for other platforms, so the backend does not need `cfg` blocks of
//! its own. `game_presence` holds no platform code: it decides from what the
//! process lookup finds whether the game runs.

pub mod autostart;
pub mod dir_watch;
pub mod game_paths;
pub mod game_presence;
pub mod keyboard_hook;
mod os;
pub mod process_regions;
pub mod shell;
pub mod single_instance;
pub mod window_placement;

pub use os::*;
