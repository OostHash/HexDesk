//! The state the application shares between its commands, workers and windows.

use std::path::PathBuf;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use crate::runtime::catalogue::Catalogues;
use crate::runtime::game::Presence;
use crate::runtime::market::Market;
use crate::runtime::overlays::Switches;
use crate::runtime::scan::Inventory;
use crate::runtime::worldstate::Worldstate;

/// What the application shares between its commands, workers and windows:
/// configuration, repositories and one handle per capability.
pub struct AppState {
    pub settings: Arc<hexdesk_persist::Settings>,
    /// Durable user records behind repository methods.
    pub database: Mutex<hexdesk_persist::Database>,
    pub db_path: PathBuf,
    /// Availability and freshness of each data source.
    pub cache: hexdesk_data::CacheStatuses,
    pub catalogue: Catalogues,
    pub inventory: Inventory,
    pub market: Market,
    pub worldstate: Worldstate,
    pub game: Presence,
    pub overlays: Switches,
    pub images: Images,
}

/// The local item-image cache and the server that serves it to the UI.
pub struct Images {
    pub dir: PathBuf,
    /// Port of the local image server; zero until application setup.
    pub port: Mutex<u16>,
    /// How often the cache was cleared in this run.
    pub version: AtomicU32,
}
