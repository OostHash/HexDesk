//! Why a request got no response.

use std::fmt;

/// A request that got no response. A response with an error status is not a
/// `NetError`: the caller gets it as a [`hexdesk_model::Response`] and decides
/// what the status means.
///
/// URLs are kept without their query string, because a query can carry a
/// token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    /// The request did not finish within its timeout.
    Timeout { url: String },
    /// No connection: DNS, connect, TLS or a dropped connection.
    Transport { url: String, message: String },
    /// The body was larger than the client accepts.
    BodyTooLarge { url: String, limit: u64 },
    /// The request could not be built, for example a malformed URL.
    Invalid { url: String, message: String },
    /// The source policy does not allow the request or one of its redirects:
    /// not HTTPS, a host no policy covers, or too many redirects.
    Refused { url: String, reason: String },
}

impl NetError {
    pub(crate) fn from_ureq(url: &str, error: ureq::Error) -> NetError {
        let url = strip_query(url).to_string();
        match error {
            ureq::Error::Timeout(_) => NetError::Timeout { url },
            ureq::Error::BodyExceedsLimit(limit) => NetError::BodyTooLarge { url, limit },
            ureq::Error::BadUri(message) => NetError::Invalid { url, message },
            ureq::Error::Http(e) => NetError::Invalid {
                url,
                message: e.to_string(),
            },
            other => NetError::Transport {
                url,
                message: other.to_string(),
            },
        }
    }

    /// The URL of the request, without its query string.
    pub fn url(&self) -> &str {
        match self {
            NetError::Timeout { url }
            | NetError::Transport { url, .. }
            | NetError::BodyTooLarge { url, .. }
            | NetError::Invalid { url, .. }
            | NetError::Refused { url, .. } => url,
        }
    }

    /// Whether trying the same request again may succeed.
    pub fn is_temporary(&self) -> bool {
        matches!(self, NetError::Timeout { .. } | NetError::Transport { .. })
    }
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::Timeout { url } => write!(f, "{url}: timed out"),
            NetError::Transport { url, message } => write!(f, "{url}: {message}"),
            NetError::BodyTooLarge { url, limit } => {
                write!(f, "{url}: body larger than {limit} bytes")
            }
            NetError::Invalid { url, message } => write!(f, "{url}: invalid request: {message}"),
            NetError::Refused { url, reason } => write!(f, "{url}: refused: {reason}"),
        }
    }
}

impl std::error::Error for NetError {}

/// The URL without its query string.
pub(crate) fn strip_query(url: &str) -> &str {
    url.split_once('?').map_or(url, |(base, _)| base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_is_left_out() {
        assert_eq!(strip_query("https://a.b/c?token=x"), "https://a.b/c");
        assert_eq!(strip_query("https://a.b/c"), "https://a.b/c");
    }

    #[test]
    fn only_timeouts_and_transport_failures_are_temporary() {
        let url = "u".to_string();
        assert!(NetError::Timeout { url: url.clone() }.is_temporary());
        assert!(NetError::Transport {
            url: url.clone(),
            message: String::new()
        }
        .is_temporary());
        assert!(!NetError::BodyTooLarge {
            url: url.clone(),
            limit: 1
        }
        .is_temporary());
        assert!(!NetError::Invalid {
            url,
            message: String::new()
        }
        .is_temporary());
    }
}
