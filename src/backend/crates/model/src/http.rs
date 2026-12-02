//! HTTP requests and responses as plain values.

/// The HTTP method of a [`Request`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

/// A request to an external source, described by a domain crate and sent by
/// `hexdesk-net`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Request {
    pub method: Method,
    pub url: String,
    /// Header names and values in the order they are sent.
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl Request {
    /// A GET request without headers.
    pub fn get(url: impl Into<String>) -> Request {
        Request {
            method: Method::Get,
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }

    /// A request with a JSON body.
    pub fn json(method: Method, url: impl Into<String>, body: Vec<u8>) -> Request {
        Request {
            method,
            url: url.into(),
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: Some(body),
        }
    }

    /// The request with one more header.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Request {
        self.headers.push((name.into(), value.into()));
        self
    }
}

/// A rate rule a source sets: at most `count` requests per `window` to
/// `host`, or only to the paths under `path_prefix` there. A domain crate
/// describes its source's rules; `hexdesk-net` keeps them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RateLimit {
    pub host: String,
    pub path_prefix: Option<String>,
    pub count: usize,
    pub window: std::time::Duration,
}

/// Where a source may be fetched from and how much it may send. A domain
/// crate describes its sources; `hexdesk-net` refuses every request no policy
/// covers, so a request cannot reach a host nobody approved.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourcePolicy {
    /// The source's name in errors and logs, such as "warframe.market".
    pub name: String,
    /// The host requests go to, over HTTPS (or WSS for a WebSocket).
    pub host: String,
    /// Only paths under this prefix; `None` covers the whole host.
    pub path_prefix: Option<String>,
    /// The largest body, counted after decompression, or WebSocket message
    /// the source may send.
    pub max_body_bytes: u64,
    /// Where a redirect may lead beyond the policy's own host and path
    /// prefix, which is always allowed: a host (`cdn.example.com`), any host
    /// under a domain (`.example.com`), or the paths under a prefix on a host
    /// (`cdn.example.com/img/`). Empty means no redirect elsewhere.
    pub redirect_targets: Vec<String>,
}

impl SourcePolicy {
    /// A policy for `host` and the paths under `path_prefix`, without
    /// redirects to other hosts.
    pub fn new(
        name: impl Into<String>,
        host: impl Into<String>,
        path_prefix: Option<&str>,
        max_body_bytes: u64,
    ) -> SourcePolicy {
        SourcePolicy {
            name: name.into(),
            host: host.into(),
            path_prefix: path_prefix.map(str::to_string),
            max_body_bytes,
            redirect_targets: Vec::new(),
        }
    }

    /// The policy, also allowing redirects to `targets` (see
    /// [`SourcePolicy::redirect_targets`]).
    pub fn redirecting_to(mut self, targets: &[&str]) -> SourcePolicy {
        self.redirect_targets = targets.iter().map(|target| target.to_string()).collect();
        self
    }

    /// Whether `url` is on this policy's host and under its path prefix. The
    /// scheme is checked by `hexdesk-net`, not here.
    pub fn covers(&self, url: &str) -> bool {
        let (host, path) = host_and_path(url);
        self.host.eq_ignore_ascii_case(host)
            && self
                .path_prefix
                .as_deref()
                .is_none_or(|prefix| path.starts_with(prefix))
    }
}

impl SourcePolicy {
    /// Whether a redirect of this source may lead to `url`: its own host and
    /// path prefix, or one of its redirect targets. The scheme is checked by
    /// `hexdesk-net`, not here.
    pub fn allows_redirect(&self, url: &str) -> bool {
        let (host, path) = host_and_path(url);
        self.covers(url)
            || self
                .redirect_targets
                .iter()
                .any(|target| target_matches(target, host, path))
    }
}

/// Whether `host` and `path` fall under a redirect target: `host`,
/// `.domain` or `host/path-prefix`.
fn target_matches(target: &str, host: &str, path: &str) -> bool {
    let (target_host, target_path) = match target.find('/') {
        Some(slash) => (&target[..slash], Some(&target[slash..])),
        None => (target, None),
    };
    let host_matches = match target_host.strip_prefix('.') {
        Some(domain) => host
            .len()
            .checked_sub(domain.len() + 1)
            .is_some_and(|start| {
                host.as_bytes()[start] == b'.' && host[start + 1..].eq_ignore_ascii_case(domain)
            }),
        None => host.eq_ignore_ascii_case(target_host),
    };
    host_matches && target_path.is_none_or(|prefix| path.starts_with(prefix))
}

/// The host (without port or credentials) and the path of an absolute URL.
pub fn host_and_path(url: &str) -> (&str, &str) {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let path = tail.split(['?', '#']).next().unwrap_or("");
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    (host.split(':').next().unwrap_or(host), path)
}

/// One mebibyte, for body limits.
pub const MIB: u64 = 1024 * 1024;

/// What a source answered to a [`Request`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// Header names and values as the server sent them.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// The first value of a header. Header names are case-insensitive.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// A 2xx status.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_has_no_headers_and_no_body() {
        let request = Request::get("https://example.org/a");
        assert_eq!(request.method, Method::Get);
        assert_eq!(request.url, "https://example.org/a");
        assert!(request.headers.is_empty());
        assert!(request.body.is_none());
    }

    #[test]
    fn json_sets_the_content_type_and_keeps_added_headers_in_order() {
        let request = Request::json(Method::Post, "https://example.org", b"{}".to_vec())
            .header("Authorization", "token");
        assert_eq!(
            request.headers,
            vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Authorization".to_string(), "token".to_string()),
            ]
        );
        assert_eq!(request.body.as_deref(), Some(&b"{}"[..]));
    }

    #[test]
    fn response_headers_are_found_regardless_of_case() {
        let response = Response {
            status: 200,
            headers: vec![("ETag".to_string(), "\"abc\"".to_string())],
            body: Vec::new(),
        };
        assert_eq!(response.header("etag"), Some("\"abc\""));
        assert_eq!(response.header("last-modified"), None);
    }

    #[test]
    fn only_2xx_is_success() {
        let status = |status| Response {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        };
        assert!(status(200).is_success());
        assert!(status(204).is_success());
        assert!(!status(304).is_success());
        assert!(!status(404).is_success());
    }
}
