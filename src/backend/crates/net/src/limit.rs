//! Per-host rate limits.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The minimum time between two requests to the same host, for the hosts
/// that have one.
#[derive(Default)]
pub(crate) struct Limits {
    hosts: Mutex<HashMap<String, Slot>>,
}

struct Slot {
    interval: Duration,
    /// When the next request to this host may start.
    next: Option<Instant>,
}

impl Limits {
    pub(crate) fn set(&self, host: &str, interval: Duration) {
        let mut hosts = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        hosts.insert(
            host.to_ascii_lowercase(),
            Slot {
                interval,
                next: None,
            },
        );
    }

    /// Takes the next slot for `host` and returns how long to wait for it.
    /// Taking the slot before waiting keeps the order of concurrent callers
    /// and never lets two of them share a slot.
    pub(crate) fn reserve(&self, host: &str, now: Instant) -> Duration {
        let mut hosts = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        let Some(slot) = hosts.get_mut(&host.to_ascii_lowercase()) else {
            return Duration::ZERO;
        };
        let start = slot.next.map_or(now, |next| next.max(now));
        slot.next = Some(start + slot.interval);
        start - now
    }
}

/// The host of an absolute URL, without port or credentials.
pub(crate) fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    host.split(':').next().unwrap_or(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_without_a_limit_never_wait() {
        let limits = Limits::default();
        let now = Instant::now();
        assert_eq!(limits.reserve("example.org", now), Duration::ZERO);
        assert_eq!(limits.reserve("example.org", now), Duration::ZERO);
    }

    #[test]
    fn requests_to_a_limited_host_are_spaced_by_its_interval() {
        let limits = Limits::default();
        limits.set("API.example.org", Duration::from_millis(400));
        let now = Instant::now();
        assert_eq!(limits.reserve("api.example.org", now), Duration::ZERO);
        assert_eq!(
            limits.reserve("api.example.org", now),
            Duration::from_millis(400)
        );
        assert_eq!(
            limits.reserve("api.example.org", now),
            Duration::from_millis(800)
        );
        let later = now + Duration::from_secs(5);
        assert_eq!(limits.reserve("api.example.org", later), Duration::ZERO);
    }

    #[test]
    fn the_host_is_taken_from_the_url() {
        assert_eq!(
            host_of("https://api.warframe.market/v2/items"),
            "api.warframe.market"
        );
        assert_eq!(
            host_of("https://user:pw@example.org:8443/a?b"),
            "example.org"
        );
        assert_eq!(host_of("http://127.0.0.1:5000"), "127.0.0.1");
    }
}
