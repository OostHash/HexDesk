//! Sending warframe.market requests, logging them and turning failures into
//! the errors the UI shows.

use std::time::{Duration, Instant};

use hexdesk_diag::{debug, info, DiagError, Kind, Source};
use hexdesk_market::api;
use hexdesk_net::{Method, Request};

/// An answered warframe.market request.
pub(super) type Response = hexdesk_net::Response;

/// A warframe.market request that failed.
#[derive(Debug)]
pub(super) enum HttpError {
    /// The site answered with an error status.
    Status {
        code: u16,
        url: String,
        body: String,
    },
    /// No answer came: DNS, connection, TLS or a timeout.
    Transport {
        url: String,
        error: hexdesk_net::NetError,
    },
}

/// Sends a warframe.market request through the app's client.
pub(super) fn send(request: &Request) -> Result<Response, HttpError> {
    finish(&request.url, crate::app::net::client().send(request))
}

/// [`send`] with its own timeout.
pub(super) fn send_timeout(request: &Request, timeout: Duration) -> Result<Response, HttpError> {
    let options = hexdesk_net::Options {
        timeout: Some(timeout),
        ..hexdesk_net::Options::default()
    };
    finish(
        &request.url,
        crate::app::net::client().send_with(request, &options),
    )
}

/// Turns an error status into [`HttpError::Status`] with the body the site
/// sent, and a missing answer into [`HttpError::Transport`].
pub(super) fn finish(
    url: &str,
    result: Result<Response, hexdesk_net::NetError>,
) -> Result<Response, HttpError> {
    match result {
        Ok(resp) if resp.status >= 400 => Err(HttpError::Status {
            code: resp.status,
            url: strip_query(url).to_string(),
            body: String::from_utf8_lossy(&resp.body).into_owned(),
        }),
        Ok(resp) => Ok(resp),
        Err(error) => Err(HttpError::Transport {
            url: strip_query(url).to_string(),
            error,
        }),
    }
}

/// Reads a response body as JSON.
pub(super) trait ReadBody {
    fn into_json<T: serde::de::DeserializeOwned>(self) -> Result<T, serde_json::Error>;
}

impl ReadBody for Response {
    fn into_json<T: serde::de::DeserializeOwned>(self) -> Result<T, serde_json::Error> {
        serde_json::from_slice(&self.body)
    }
}

/// The path of a warframe.market URL, for the log.
pub(super) fn path_of(url: &str) -> &str {
    url.strip_prefix(api::API_BASE).unwrap_or(url)
}

/// The method as the log names it.
pub(super) fn method_name(method: Method) -> &'static str {
    match method {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Put => "PUT",
        Method::Patch => "PATCH",
        Method::Delete => "DELETE",
    }
}

// ==============================================================================
// Failure reporting
// ==============================================================================

/// Longest response body kept as the cause of a failed request.
pub(super) const MAX_BODY_IN_LOG: usize = 300;

/// Logs a request made through `call` / `send_json`. Reads are debug entries;
/// requests that change something on warframe.market (an order, an auction)
/// are info, so they show in the console by default.
pub(super) fn log_request(
    method: &str,
    path: &str,
    started: Instant,
    result: &Result<Response, HttpError>,
) {
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let path = strip_query(path);
    let status = match result {
        Ok(resp) => Some(resp.status),
        Err(HttpError::Status { code, .. }) => Some(*code),
        Err(HttpError::Transport { .. }) => None,
    };
    let changes_something = method != "GET";
    match (status, changes_something) {
        (Some(status), true) => info!(market, method, path, status, elapsed_ms, "Request done"),
        (Some(status), false) => debug!(market, method, path, status, elapsed_ms, "Request done"),
        (None, true) => info!(market, method, path, elapsed_ms, "Request got no answer"),
        (None, false) => debug!(market, method, path, elapsed_ms, "Request got no answer"),
    }
}

/// The URL or path without its query string, which can carry tokens.
pub(super) fn strip_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// The error for a failed warframe.market request: the HTTP status and the
/// start of the response body when the site answered, the transport error
/// when it did not.
pub(super) fn market_error(what: &str, e: HttpError) -> DiagError {
    match e {
        HttpError::Status { code, url, body } => {
            let kind = match code {
                401 | 403 => Kind::Denied,
                404 => Kind::NotFound,
                429 => Kind::Blocked,
                500..=599 => Kind::Unavailable,
                _ => Kind::Invalid,
            };
            let body = body.trim();
            // The UI text keeps "answered 401": the frontend refreshes the
            // session when it sees that status.
            let err = DiagError::new(
                Source::Market,
                kind,
                format!("{what}: warframe.market answered {code}"),
            )
            .with("status", code)
            .with("url", url);
            if body.is_empty() {
                err
            } else {
                err.caused_by_text(format!("response: {}", describe_body(body)))
            }
        }
        HttpError::Transport { url, error } => {
            let text = error.to_string();
            let (kind, reason) = match error {
                hexdesk_net::NetError::Timeout { .. } => {
                    (Kind::Timeout, "no answer from warframe.market")
                }
                hexdesk_net::NetError::Refused { .. } => {
                    (Kind::Blocked, "refused by its source policy")
                }
                _ => (Kind::Network, "no answer from warframe.market"),
            };
            DiagError::new(Source::Market, kind, format!("{what}: {reason}"))
                .with("transport", transport_kind(&error))
                .with("url", url)
                .caused_by_text(text)
        }
    }
}

/// The kind of transport failure, for the log.
pub(super) fn transport_kind(error: &hexdesk_net::NetError) -> &'static str {
    match error {
        hexdesk_net::NetError::Timeout { .. } => "Timeout",
        hexdesk_net::NetError::Transport { .. } => "Connection",
        hexdesk_net::NetError::BodyTooLarge { .. } => "BodyTooLarge",
        hexdesk_net::NetError::Invalid { .. } => "Invalid",
        hexdesk_net::NetError::Refused { .. } => "Refused",
    }
}

/// A response body as one log-friendly line: an HTML page (a Cloudflare
/// challenge, an error page) by its title and size, anything else with its
/// whitespace collapsed and cut to [`MAX_BODY_IN_LOG`] characters.
pub(super) fn describe_body(body: &str) -> String {
    if body.starts_with('<') {
        let lower = body.to_ascii_lowercase();
        let title = lower
            .find("<title>")
            .and_then(|start| {
                let from = start + "<title>".len();
                lower[from..]
                    .find("</title>")
                    .map(|end| body[from..from + end].trim())
            })
            .filter(|t| !t.is_empty());
        return match title {
            Some(title) => format!("HTML page \"{title}\" ({} bytes)", body.len()),
            None => format!("HTML page ({} bytes)", body.len()),
        };
    }
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(MAX_BODY_IN_LOG).collect()
}

/// `map_err` adapter: logs the failed request and returns the message the UI
/// shows.
pub(super) fn fail(what: &'static str) -> impl FnOnce(HttpError) -> DiagError {
    move |e| market_error(what, e).log()
}

/// Like [`fail`] for steps that are not plain HTTP requests (DNS, TCP,
/// WebSocket).
pub(super) fn fail_other<E: std::fmt::Display>(what: &'static str) -> impl FnOnce(E) -> DiagError {
    move |e| {
        DiagError::new(Source::Market, Kind::Network, what)
            .caused_by_text(e)
            .log()
    }
}

/// `map_err` adapter for a response body that could not be read or parsed.
pub(super) fn unreadable<E: std::fmt::Display>(e: E) -> DiagError {
    DiagError::new(
        Source::Market,
        Kind::Parse,
        "warframe.market response could not be read",
    )
    .caused_by_text(e)
    .log()
}

/// No session: a normal state, so it is returned without being logged.
pub(super) fn not_logged_in() -> DiagError {
    DiagError::new(
        Source::Market,
        Kind::Denied,
        "Not logged in to warframe.market",
    )
}

/// An answer or input that does not have what the request needs. Logged.
pub(super) fn invalid(message: &'static str) -> DiagError {
    DiagError::new(Source::Market, Kind::Invalid, message).log()
}

// ==============================================================================
// Tests — the pure core, no network
// ==============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn status_error(code: u16, body: &str) -> HttpError {
        HttpError::Status {
            code,
            url: "https://api.warframe.market/v2/order".to_string(),
            body: body.to_string(),
        }
    }

    #[test]
    fn a_rejected_request_keeps_the_status_for_the_session_refresh() {
        // The frontend refreshes the session when the text contains "401".
        let err = market_error(
            "Order could not be created",
            status_error(401, r#"{"error":"unauthorized"}"#),
        );
        assert_eq!(err.code(), "market.denied");
        assert_eq!(
            err.to_string(),
            "Order could not be created: warframe.market answered 401"
        );
        assert!(err
            .fields()
            .iter()
            .any(|(k, v)| k == "status" && v == "401"));
        assert_eq!(err.causes(), [r#"response: {"error":"unauthorized"}"#]);
    }

    #[test]
    fn statuses_map_to_kinds() {
        let kind = |code| market_error("x", status_error(code, "")).kind();
        assert_eq!(kind(404), hexdesk_diag::Kind::NotFound);
        assert_eq!(kind(429), hexdesk_diag::Kind::Blocked);
        assert_eq!(kind(503), hexdesk_diag::Kind::Unavailable);
        assert_eq!(kind(400), hexdesk_diag::Kind::Invalid);
        assert!(market_error("x", status_error(500, "")).causes().is_empty());
    }

    #[test]
    fn html_pages_are_named_by_their_title() {
        let page = "<!DOCTYPE html><html><head><title>Just a moment...</title></head>
<body>x</body></html>";
        let err = market_error("x", status_error(403, page));
        assert_eq!(
            err.causes(),
            [format!(
                "response: HTML page \"Just a moment...\" ({} bytes)",
                page.len()
            )]
        );
        let err = market_error(
            "x",
            status_error(
                400,
                "{
  \"error\": \"bad\"
}",
            ),
        );
        assert_eq!(err.causes(), [r#"response: { "error": "bad" }"#]);
    }

    #[test]
    fn long_response_bodies_are_cut() {
        let body = "e".repeat(1000);
        let err = market_error("x", status_error(400, &body));
        assert_eq!(err.causes()[0].len(), "response: ".len() + MAX_BODY_IN_LOG);
    }

    #[test]
    fn query_strings_are_left_out_of_logged_urls() {
        assert_eq!(
            strip_query("/v2/orders/item/ash?token=abc"),
            "/v2/orders/item/ash"
        );
        assert_eq!(strip_query("/v2/me"), "/v2/me");
    }
}
