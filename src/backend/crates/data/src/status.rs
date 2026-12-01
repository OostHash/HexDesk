//! Availability and freshness of each data source, time passed in.
//!
//! The shell reports what each refresh did; the UI reads the result per source
//! and the activity console logs the changes.

use std::collections::HashMap;
use std::sync::Mutex;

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

/// The status of every source in this run.
#[derive(Default)]
pub struct CacheStatuses {
    statuses: Mutex<HashMap<String, CacheStatus>>,
}

impl CacheStatuses {
    pub fn new() -> CacheStatuses {
        CacheStatuses::default()
    }

    fn update(&self, name: &str, change: impl FnOnce(&CacheStatus) -> CacheStatus) {
        if let Ok(mut guard) = self.statuses.lock() {
            let current = guard.get(name).cloned().unwrap_or(CacheStatus::new());
            guard.insert(name.to_string(), change(&current));
        }
    }

    fn status(&self, name: &str) -> Option<CacheStatus> {
        self.statuses
            .lock()
            .ok()
            .and_then(|statuses| statuses.get(name).cloned())
    }

    /// Records how a refresh of `name` went at `now`.
    pub fn report(&self, name: &str, source: Source, warning: Option<String>, now: u64) {
        self.update(name, |s| s.reported(source, warning, now));
    }

    /// Records that data of `name` was loaded from disk, stored at `stored_at`.
    pub fn mark_cached(&self, name: &str, stored_at: u64) {
        self.update(name, |s| CacheStatus {
            state: Availability::Cached,
            last_success: Some(stored_at),
            ..s.clone()
        });
    }

    /// Records that a refresh of `name` started. Returns the status before it.
    pub fn mark_refreshing(&self, name: &str) -> Option<CacheStatus> {
        let before = self.status(name);
        self.update(name, |s| CacheStatus {
            state: Availability::Refreshing,
            ..s.clone()
        });
        before
    }

    /// Finishes a refresh of `name` that returned `result` at `now` and is next
    /// due at `next_refresh`. A task that reported its own outcome keeps it;
    /// for one that did not, the result decides. Returns the status after it.
    pub fn finish(
        &self,
        name: &str,
        result: &Result<(), String>,
        next_refresh: u64,
        now: u64,
    ) -> CacheStatus {
        self.update(name, |s| {
            let mut done = if s.state == Availability::Refreshing {
                match result {
                    Ok(()) => s.reported(Source::Fresh, None, now),
                    Err(e) if s.last_success.is_some() => s.reported(
                        Source::Stale,
                        Some(format!("{name}: the refresh failed: {e}")),
                        now,
                    ),
                    Err(e) => s.reported(
                        Source::Fallback,
                        Some(format!("{name}: the refresh failed: {e}")),
                        now,
                    ),
                }
            } else {
                s.clone()
            };
            done.next_refresh = Some(next_refresh);
            done
        });
        self.status(name).unwrap_or(CacheStatus::new())
    }

    /// The status of every source, for the frontend.
    pub fn statuses(&self) -> HashMap<String, CacheStatus> {
        self.statuses
            .lock()
            .ok()
            .map(|statuses| statuses.clone())
            .unwrap_or_default()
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
        let statuses = CacheStatuses::new();
        statuses.mark_cached("test-quiet", 50);
        assert_eq!(
            statuses.mark_refreshing("test-quiet").map(|s| s.state),
            Some(Availability::Cached)
        );
        let done = statuses.finish("test-quiet", &Err("offline".into()), 999, 200);
        assert_eq!(done.state, Availability::Stale);
        assert_eq!(done.last_success, Some(50));
        assert_eq!(done.next_refresh, Some(999));

        statuses.mark_refreshing("test-quiet");
        assert_eq!(
            statuses.finish("test-quiet", &Ok(()), 1_000, 300).state,
            Availability::Fresh
        );
    }

    #[test]
    fn a_task_that_reports_keeps_its_own_outcome() {
        let statuses = CacheStatuses::new();
        statuses.mark_refreshing("test-reporting");
        statuses.report(
            "test-reporting",
            Source::Fallback,
            Some("nothing stored".into()),
            100,
        );
        let done = statuses.finish("test-reporting", &Ok(()), 10, 200);
        assert_eq!(done.state, Availability::Unavailable);
        assert_eq!(done.next_refresh, Some(10));
    }
}
