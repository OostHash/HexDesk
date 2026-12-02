//! The source policies a client enforces: which URLs it may request, where a
//! redirect may lead and how much a source may send.

use std::sync::Mutex;

use hexdesk_model::SourcePolicy;

use crate::limit::split_url;

/// The policies a client knows, set once at startup and read on every
/// request.
#[derive(Default)]
pub(crate) struct Policies {
    policies: Mutex<Vec<SourcePolicy>>,
}

impl Policies {
    /// Adds a policy, replacing an earlier one for the same host and prefix.
    pub(crate) fn set(&self, policy: SourcePolicy) {
        let mut policies = self.policies.lock().unwrap_or_else(|e| e.into_inner());
        policies.retain(|p| {
            !(p.host.eq_ignore_ascii_case(&policy.host) && p.path_prefix == policy.path_prefix)
        });
        policies.push(policy);
    }

    /// The policy for `url`: the one with the longest path prefix that covers
    /// its host and path.
    pub(crate) fn find(&self, url: &str) -> Option<SourcePolicy> {
        let policies = self.policies.lock().unwrap_or_else(|e| e.into_inner());
        policies
            .iter()
            .filter(|p| p.covers(url))
            .max_by_key(|p| p.path_prefix.as_deref().map_or(0, str::len))
            .cloned()
    }
}

/// Whether `url` uses `scheme` ("https" or "wss").
pub(crate) fn has_scheme(url: &str, scheme: &str) -> bool {
    url.split_once("://")
        .is_some_and(|(s, _)| s.eq_ignore_ascii_case(scheme))
}

/// The absolute URL a `Location` header points to, seen from `base`: an
/// absolute URL, one without a scheme (`//host/path`) or an absolute path.
/// A path relative to the current one is not supported and gives `None`.
pub(crate) fn resolve(base: &str, location: &str) -> Option<String> {
    let location = location.trim();
    if location.contains("://") {
        return Some(location.to_string());
    }
    let (scheme, rest) = base.split_once("://")?;
    if let Some(authority_and_path) = location.strip_prefix("//") {
        return Some(format!("{scheme}://{authority_and_path}"));
    }
    if location.starts_with('/') {
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        return Some(format!("{scheme}://{}{location}", &rest[..end]));
    }
    None
}

/// Whether two URLs are on the same host, so credentials may follow.
pub(crate) fn same_host(a: &str, b: &str) -> bool {
    split_url(a).0.eq_ignore_ascii_case(split_url(b).0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allows(policy: &SourcePolicy, url: &str) -> bool {
        policy.allows_redirect(url)
    }

    fn policy(host: &str, prefix: Option<&str>) -> SourcePolicy {
        SourcePolicy::new("test", host, prefix, 1024)
    }

    #[test]
    fn the_longest_prefix_wins() {
        let policies = Policies::default();
        policies.set(policy("raw.example.org", Some("/a/")));
        policies.set(SourcePolicy::new(
            "deep",
            "raw.example.org",
            Some("/a/b/"),
            10,
        ));
        assert_eq!(
            policies
                .find("https://raw.example.org/a/b/c.json")
                .unwrap()
                .name,
            "deep"
        );
        assert_eq!(
            policies
                .find("https://raw.example.org/a/c.json")
                .unwrap()
                .name,
            "test"
        );
        assert!(policies
            .find("https://raw.example.org/other.json")
            .is_none());
        assert!(policies
            .find("https://evil.example.org/a/b/c.json")
            .is_none());
    }

    #[test]
    fn a_policy_for_the_same_host_and_prefix_is_replaced() {
        let policies = Policies::default();
        policies.set(policy("api.example.org", None));
        policies.set(SourcePolicy::new("new", "api.example.org", None, 5));
        assert_eq!(
            policies.find("https://api.example.org/x").unwrap().name,
            "new"
        );
    }

    #[test]
    fn a_redirect_target_can_be_limited_to_a_path() {
        let images = policy("cdn.example.org", Some("/img/"))
            .redirecting_to(&["raw.example.com/owner/repo/img/"]);
        assert!(allows(
            &images,
            "https://raw.example.com/owner/repo/img/a.png"
        ));
        assert!(!allows(
            &images,
            "https://raw.example.com/owner/other/a.png"
        ));
        assert!(!allows(&images, "https://raw.example.com/"));
    }

    #[test]
    fn redirects_stay_on_the_source_or_its_listed_hosts() {
        let sheet = policy("docs.example.com", Some("/sheets/"))
            .redirecting_to(&[".usercontent.example.com", "cdn.example.net"]);
        assert!(allows(&sheet, "https://docs.example.com/sheets/2"));
        assert!(allows(&sheet, "https://doc-1.usercontent.example.com/x"));
        assert!(allows(&sheet, "https://CDN.example.net/x"));
        assert!(!allows(&sheet, "https://docs.example.com/other"));
        assert!(!allows(
            &sheet,
            "https://usercontent.example.com.evil.org/x"
        ));
        assert!(!allows(&sheet, "https://evilusercontent.example.com/x"));
        assert!(!allows(
            &policy("a.example.org", None),
            "https://b.example.org/"
        ));
    }

    #[test]
    fn locations_resolve_against_the_current_url() {
        let base = "https://a.example.org/x/y?z=1";
        assert_eq!(
            resolve(base, "/p?q").as_deref(),
            Some("https://a.example.org/p?q")
        );
        assert_eq!(
            resolve(base, "//b.example.org/p").as_deref(),
            Some("https://b.example.org/p")
        );
        assert_eq!(
            resolve(base, "http://c.example.org/").as_deref(),
            Some("http://c.example.org/")
        );
        assert_eq!(resolve(base, "relative"), None);
    }

    #[test]
    fn schemes_and_hosts_are_compared_without_case() {
        assert!(has_scheme("HTTPS://a.example.org", "https"));
        assert!(!has_scheme("http://a.example.org", "https"));
        assert!(same_host(
            "https://A.example.org/x",
            "https://a.example.org:443/y"
        ));
        assert!(!same_host(
            "https://a.example.org/",
            "https://b.example.org/"
        ));
    }
}
