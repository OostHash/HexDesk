//! Conditional downloads and the freshness of what each refresh task holds,
//! which the UI shows per source.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// Where the data a source shows came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The server confirmed the stored copy is current.
    Fresh,
    /// A new copy was just downloaded.
    Refreshed,
    /// The refresh failed; the stored copy is shown.
    Stale,
    /// The refresh failed and nothing was stored; built-in defaults are shown.
    Fallback,
}

pub enum Fetched<T> {
    New(T, Option<String>),
    NotModified,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheStatus {
    pub source: Source,
    pub last_updated: Option<u64>,
    pub warning: Option<String>,
}

static STATUSES: Mutex<Option<HashMap<String, CacheStatus>>> = Mutex::new(None);

pub fn set_status(name: &str, status: CacheStatus) {
    if let Ok(mut guard) = STATUSES.lock() {
        guard
            .get_or_insert_with(HashMap::new)
            .insert(name.to_string(), status);
    }
}

pub fn statuses() -> HashMap<String, CacheStatus> {
    STATUSES
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_default()
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The catalogue sources are the largest bodies HexDesk pulls (several MB
/// each), so they get far longer than the client's default timeout.
const CATALOGUE_TIMEOUT: Duration = Duration::from_secs(300);

/// GET `url`, asking the server to skip the body when `etag` still matches.
pub fn get_conditional(url: &str, etag: Option<&str>) -> Result<Fetched<String>, String> {
    let options = hexdesk_net::Options {
        timeout: Some(CATALOGUE_TIMEOUT),
        etag: etag.map(str::to_string),
    };
    let response = crate::net::client()
        .send_with(&hexdesk_net::Request::get(url), &options)
        .map_err(|e| e.to_string())?;
    match response.status {
        304 => Ok(Fetched::NotModified),
        _ if response.is_success() => {
            let etag = response.header("etag").map(str::to_string);
            let body = String::from_utf8(response.body).map_err(|e| format!("{url}: {e}"))?;
            Ok(Fetched::New(body, etag))
        }
        status => Err(format!("{url}: HTTP {status}")),
    }
}
