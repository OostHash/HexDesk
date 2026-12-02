//! The state the application shares between its commands, workers and windows.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use hexdesk_worldstate::Names;

use crate::runtime::catalogue::Catalogues;
use crate::runtime::game::Presence;
use crate::runtime::market::Market;
use crate::runtime::observation::Inventory;
use crate::runtime::overlays::Switches;

/// The worldstate, its names and the news as last fetched.
#[derive(Default)]
pub(crate) struct Published {
    raw: RwLock<Option<Arc<serde_json::Value>>>,
    names: RwLock<Arc<Names>>,
    news: RwLock<Option<Arc<serde_json::Value>>>,
}

impl Published {
    pub(crate) fn new(names: Names) -> Published {
        Published {
            names: RwLock::new(Arc::new(names)),
            ..Published::default()
        }
    }

    pub(crate) fn raw(&self) -> Option<Arc<serde_json::Value>> {
        self.raw.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn names(&self) -> Arc<Names> {
        Arc::clone(&self.names.read().unwrap_or_else(|e| e.into_inner()))
    }

    pub(crate) fn news(&self) -> Option<Arc<serde_json::Value>> {
        self.news.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn publish_raw(&self, raw: serde_json::Value) {
        *self.raw.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(raw));
    }

    pub(crate) fn publish_news(&self, news: serde_json::Value) {
        *self.news.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(news));
    }

    pub(crate) fn publish_names(&self, names: Names) {
        *self.names.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(names);
    }
}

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
    /// Published worldstate, names and news.
    pub worldstate: Published,
    pub game: Presence,
    pub overlays: Switches,
    pub images: Images,
}

/// The local item-image cache and the server that serves it to the UI.
pub struct Images {
    pub dir: PathBuf,
    /// Port of the local image server; zero until application setup.
    pub port: Mutex<u16>,
}
