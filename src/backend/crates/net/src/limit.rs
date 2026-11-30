//! Rate limits per host, or per path prefix on a host.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hexdesk_model::RateLimit;

/// The rate rules of the sources that have one, with the requests each has
/// let start in its window.
#[derive(Default)]
pub(crate) struct Limits {
    rules: Mutex<Vec<Rule>>,
}

struct Rule {
    limit: RateLimit,
    /// Start times of the requests in the current window, oldest first.
    /// Reserved starts can lie in the future.
    starts: VecDeque<Instant>,
}

impl Rule {
    fn covers(&self, host: &str, path: &str) -> bool {
        self.limit.host.eq_ignore_ascii_case(host)
            && self
                .limit
                .path_prefix
                .as_deref()
                .is_none_or(|prefix| path.starts_with(prefix))
    }

    /// The earliest start at or after `at` this rule allows.
    fn earliest(&self, at: Instant) -> Instant {
        let count = self.limit.count.max(1);
        if self.starts.len() < count {
            return at;
        }
        let blocking = self.starts[self.starts.len() - count];
        at.max(blocking + self.limit.window)
    }

    fn record(&mut self, start: Instant, now: Instant) {
        while let Some(&oldest) = self.starts.front() {
            if oldest + self.limit.window <= now {
                self.starts.pop_front();
            } else {
                break;
            }
        }
        self.starts.push_back(start);
    }
}

impl Limits {
    /// Adds a rule, replacing an earlier one for the same host and prefix.
    pub(crate) fn set(&self, limit: RateLimit) {
        let mut rules = self.rules.lock().unwrap_or_else(|e| e.into_inner());
        rules.retain(|r| {
            !(r.limit.host.eq_ignore_ascii_case(&limit.host)
                && r.limit.path_prefix == limit.path_prefix)
        });
        rules.push(Rule {
            limit,
            starts: VecDeque::new(),
        });
    }

    /// Takes the next start every rule for `url` allows and returns how long
    /// to wait for it. Taking the start before waiting keeps the order of
    /// concurrent callers and never lets two of them share a slot.
    pub(crate) fn reserve(&self, url: &str, now: Instant) -> Duration {
        let (host, path) = split_url(url);
        let mut rules = self.rules.lock().unwrap_or_else(|e| e.into_inner());
        let mut start = now;
        // A later rule can push the start past an earlier one's slot, so look
        // until no rule moves it.
        loop {
            let next = rules
                .iter()
                .filter(|r| r.covers(host, path))
                .fold(start, |at, r| r.earliest(at));
            if next == start {
                break;
            }
            start = next;
        }
        for rule in rules.iter_mut().filter(|r| r.covers(host, path)) {
            rule.record(start, now);
        }
        start - now
    }
}

/// The host (without port or credentials) and the path of an absolute URL.
pub(crate) fn split_url(url: &str) -> (&str, &str) {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let path = tail.split(['?', '#']).next().unwrap_or("");
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    (host.split(':').next().unwrap_or(host), path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(host: &str, prefix: Option<&str>, count: usize, window_ms: u64) -> RateLimit {
        RateLimit {
            host: host.into(),
            path_prefix: prefix.map(str::to_string),
            count,
            window: Duration::from_millis(window_ms),
        }
    }

    #[test]
    fn hosts_without_a_limit_never_wait() {
        let limits = Limits::default();
        let now = Instant::now();
        assert_eq!(limits.reserve("https://example.org/a", now), Duration::ZERO);
        assert_eq!(limits.reserve("https://example.org/a", now), Duration::ZERO);
    }

    #[test]
    fn a_host_admits_its_count_per_window_then_waits() {
        let limits = Limits::default();
        limits.set(limit("API.example.org", None, 3, 1000));
        let now = Instant::now();
        let url = "https://api.example.org/v2/items";
        for _ in 0..3 {
            assert_eq!(limits.reserve(url, now), Duration::ZERO);
        }
        assert_eq!(limits.reserve(url, now), Duration::from_millis(1000));
        let later = now + Duration::from_secs(5);
        assert_eq!(limits.reserve(url, later), Duration::ZERO);
    }

    #[test]
    fn a_path_rule_applies_on_top_of_the_host_rule() {
        let limits = Limits::default();
        limits.set(limit("api.example.org", None, 3, 1000));
        limits.set(limit("api.example.org", Some("/v1/auctions"), 2, 60_000));
        let now = Instant::now();
        let auction = "https://api.example.org/v1/auctions/create";
        assert_eq!(limits.reserve(auction, now), Duration::ZERO);
        assert_eq!(limits.reserve(auction, now), Duration::ZERO);
        // The third auction waits for the auction window; other paths only
        // for the host window, which the two auctions count towards.
        assert_eq!(limits.reserve(auction, now), Duration::from_secs(60));
        assert_eq!(
            limits.reserve("https://api.example.org/v2/items", now),
            Duration::from_millis(1000)
        );
    }

    #[test]
    fn a_spacing_is_one_request_per_interval() {
        let limits = Limits::default();
        limits.set(limit("api.example.org", None, 1, 400));
        let now = Instant::now();
        let url = "https://api.example.org/";
        assert_eq!(limits.reserve(url, now), Duration::ZERO);
        assert_eq!(limits.reserve(url, now), Duration::from_millis(400));
        assert_eq!(limits.reserve(url, now), Duration::from_millis(800));
    }

    #[test]
    fn host_and_path_are_taken_from_the_url() {
        assert_eq!(
            split_url("https://api.warframe.market/v2/items?x=1"),
            ("api.warframe.market", "/v2/items")
        );
        assert_eq!(
            split_url("https://user:pw@example.org:8443/a?b"),
            ("example.org", "/a")
        );
        assert_eq!(split_url("http://127.0.0.1:5000"), ("127.0.0.1", ""));
    }
}
