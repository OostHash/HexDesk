//! Conditional downloads and the availability and freshness of each data
//! source, which the UI shows per source and the activity console logs.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// How a refresh of a source went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Whether a source has data and how current it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Availability {
    /// Loaded from disk; not refreshed yet in this run.
    Cached,
    /// The last refresh got new data or confirmed the stored copy.
    Fresh,
    /// The last refresh failed; earlier data is shown.
    Stale,
    /// The last refresh failed and there is no data.
    Unavailable,
    /// A refresh is running.
    Refreshing,
}

pub enum Fetched<T> {
    New(T, Option<String>),
    NotModified,
}

/// The availability and freshness of one source. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CacheStatus {
    pub state: Availability,
    /// When the data shown was fetched or confirmed current.
    pub last_success: Option<u64>,
    /// When a refresh last finished, successful or not.
    pub last_attempt: Option<u64>,
    /// When the next refresh is due.
    pub next_refresh: Option<u64>,
    /// Why the last refresh failed.
    pub warning: Option<String>,
}

impl CacheStatus {
    const fn new() -> CacheStatus {
        CacheStatus {
            state: Availability::Unavailable,
            last_success: None,
            last_attempt: None,
            next_refresh: None,
            warning: None,
        }
    }

    /// The status after a refresh that went as `source` at `now`.
    fn reported(&self, source: Source, warning: Option<String>, now: u64) -> CacheStatus {
        let (state, last_success) = match source {
            Source::Fresh | Source::Refreshed => (Availability::Fresh, Some(now)),
            Source::Stale => (Availability::Stale, self.last_success),
            Source::Fallback => (Availability::Unavailable, self.last_success),
        };
        CacheStatus {
            state,
            last_success,
            last_attempt: Some(now),
            next_refresh: self.next_refresh,
            warning,
        }
    }
}

static STATUSES: Mutex<Option<HashMap<String, CacheStatus>>> = Mutex::new(None);

fn update(name: &str, change: impl FnOnce(&CacheStatus) -> CacheStatus) {
    if let Ok(mut guard) = STATUSES.lock() {
        let statuses = guard.get_or_insert_with(HashMap::new);
        let current = statuses.get(name).cloned().unwrap_or(CacheStatus::new());
        statuses.insert(name.to_string(), change(&current));
    }
}

fn status(name: &str) -> Option<CacheStatus> {
    STATUSES
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|s| s.get(name).cloned()))
}

/// Records how a refresh of `name` went.
pub fn report(name: &str, source: Source, warning: Option<String>) {
    update(name, |s| s.reported(source, warning, now_unix()));
}

/// Records that data of `name` was loaded from disk, stored at `stored_at`.
pub fn mark_cached(name: &str, stored_at: u64) {
    update(name, |s| CacheStatus {
        state: Availability::Cached,
        last_success: Some(stored_at),
        ..s.clone()
    });
}

/// Records that a refresh of `name` started. Returns the status before it.
pub fn mark_refreshing(name: &str) -> Option<CacheStatus> {
    let before = status(name);
    update(name, |s| CacheStatus {
        state: Availability::Refreshing,
        ..s.clone()
    });
    before
}

/// Finishes a refresh of `name` that returned `result` and is next due at
/// `next_refresh`. A task that reported its own outcome keeps it; for one
/// that did not, the result decides. Returns the status after it.
pub fn finish(name: &str, result: &Result<(), String>, next_refresh: u64) -> CacheStatus {
    update(name, |s| {
        let mut done = if s.state == Availability::Refreshing {
            match result {
                Ok(()) => s.reported(Source::Fresh, None, now_unix()),
                Err(e) if s.last_success.is_some() => s.reported(
                    Source::Stale,
                    Some(format!("{name}: the refresh failed: {e}")),
                    now_unix(),
                ),
                Err(e) => s.reported(
                    Source::Fallback,
                    Some(format!("{name}: the refresh failed: {e}")),
                    now_unix(),
                ),
            }
        } else {
            s.clone()
        };
        done.next_refresh = Some(next_refresh);
        done
    });
    status(name).unwrap_or(CacheStatus::new())
}

/// The modification time of `path` as Unix seconds, for data stored there.
pub fn stored_at(path: &std::path::Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_refresh_keeps_the_last_success() {
        let fresh = CacheStatus::new().reported(Source::Refreshed, None, 100);
        assert_eq!(fresh.state, Availability::Fresh);
        assert_eq!(fresh.last_success, Some(100));

        let stale = fresh.reported(Source::Stale, Some("timed out".into()), 200);
        assert_eq!(stale.state, Availability::Stale);
        assert_eq!(stale.last_success, Some(100));
        assert_eq!(stale.last_attempt, Some(200));
        assert_eq!(stale.warning.as_deref(), Some("timed out"));

        let gone = CacheStatus::new().reported(Source::Fallback, None, 300);
        assert_eq!(gone.state, Availability::Unavailable);
        assert_eq!(gone.last_success, None);
    }

    #[test]
    fn a_task_without_its_own_report_is_judged_by_its_result() {
        mark_cached("test-quiet", 50);
        assert_eq!(
            mark_refreshing("test-quiet").map(|s| s.state),
            Some(Availability::Cached)
        );
        let done = finish("test-quiet", &Err("offline".into()), 999);
        assert_eq!(done.state, Availability::Stale);
        assert_eq!(done.last_success, Some(50));
        assert_eq!(done.next_refresh, Some(999));

        mark_refreshing("test-quiet");
        assert_eq!(
            finish("test-quiet", &Ok(()), 1_000).state,
            Availability::Fresh
        );
    }

    #[test]
    fn a_task_that_reports_keeps_its_own_outcome() {
        mark_refreshing("test-reporting");
        report(
            "test-reporting",
            Source::Fallback,
            Some("nothing stored".into()),
        );
        let done = finish("test-reporting", &Ok(()), 10);
        assert_eq!(done.state, Availability::Unavailable);
        assert_eq!(done.next_refresh, Some(10));
    }
}
