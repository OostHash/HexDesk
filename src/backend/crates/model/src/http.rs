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
