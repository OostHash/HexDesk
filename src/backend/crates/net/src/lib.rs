//! HexDesk net: every request to an external source.
//!
//! A [`Client`] sends a [`Request`] described by a domain crate and returns
//! the [`Response`]. On every request it sets a timeout and the HexDesk user
//! agent, caps the body size, keeps the rate limits of each source, retries GET
//! requests that failed for a temporary reason, and lets identical GET
//! requests in flight share one response.
//!
//! [`Client::open_socket`] opens a WebSocket connection with the same user
//! agent and a timeout on every read and write.
//!
//! An error status is a response, not an error: the caller knows what a 404
//! or a 304 means for its source. [`NetError`] is only for requests that got
//! no response at all.

mod error;
mod flight;
mod limit;
mod socket;

use std::sync::Arc;
use std::time::{Duration, Instant};

pub use error::NetError;
pub use hexdesk_model::{Method, RateLimit, Request, Response};
pub use socket::Socket;

use error::strip_query;
use flight::Flights;
use limit::Limits;

/// How a [`Client`] sends requests.
#[derive(Debug, Clone)]
pub struct Config {
    pub user_agent: String,
    /// The timeout of a request without its own, from connecting to the last
    /// byte of the body.
    pub timeout: Duration,
    /// Bodies larger than this are refused, so a runaway response cannot
    /// exhaust memory. The largest source, the WFCD `All.json`, is about
    /// 30 MB.
    pub max_body_bytes: u64,
    /// The waits before each retry of a GET request. Empty means no retries.
    pub retry_delays: Vec<Duration>,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            user_agent: concat!("HexDesk/", env!("CARGO_PKG_VERSION")).to_string(),
            timeout: Duration::from_secs(60),
            max_body_bytes: 256 * 1024 * 1024,
            retry_delays: vec![Duration::from_secs(1), Duration::from_secs(4)],
        }
    }
}

/// Settings for one request.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Replaces the client's timeout, for sources with very large bodies.
    pub timeout: Option<Duration>,
    /// The ETag of the stored copy. The request then asks the server to
    /// answer 304 when nothing changed.
    pub etag: Option<String>,
}

/// The longest a 429 answer's `Retry-After` is honoured. A longer wait is
/// left to the caller's own schedule.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(60);

/// Sends requests. Cheap to clone; clones share their rate limits and
/// requests in flight.
#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

struct Inner {
    agent: ureq::Agent,
    config: Config,
    limits: Limits,
    flights: Flights,
}

impl Client {
    pub fn new(config: Config) -> Client {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .user_agent(config.user_agent.as_str())
            .timeout_global(Some(config.timeout))
            .build()
            .into();
        Client {
            inner: Arc::new(Inner {
                agent,
                config,
                limits: Limits::default(),
                flights: Flights::default(),
            }),
        }
    }

    /// Keeps `limit` for every request this client and its clones send,
    /// across all threads. A rule for the same host and path prefix is
    /// replaced.
    pub fn limit(&self, limit: RateLimit) {
        self.inner.limits.set(limit);
    }

    /// Opens a WebSocket connection. `timeout` bounds the connect and every
    /// later read and write.
    pub fn open_socket(&self, url: &str, timeout: Duration) -> Result<Socket, NetError> {
        Socket::open(url, &self.inner.config.user_agent, timeout)
    }

    /// Sends `request` with the client's settings.
    pub fn send(&self, request: &Request) -> Result<Response, NetError> {
        self.send_with(request, &Options::default())
    }

    /// Sends `request` with its own settings.
    pub fn send_with(&self, request: &Request, options: &Options) -> Result<Response, NetError> {
        let mut request = request.clone();
        if let Some(etag) = &options.etag {
            request
                .headers
                .push(("If-None-Match".to_string(), etag.clone()));
        }
        let timeout = options.timeout.unwrap_or(self.inner.config.timeout);

        if request.method == Method::Get && request.body.is_none() {
            self.inner
                .flights
                .share(&request, || self.send_with_retries(&request, timeout))
        } else {
            self.send_once(&request, timeout)
        }
    }

    /// Sends a GET that asks the server to skip the body when `etag` still
    /// matches. `None` means the stored copy is current; otherwise the caller
    /// gets the response, including any error status.
    pub fn get_conditional(
        &self,
        url: &str,
        etag: Option<&str>,
        timeout: Option<Duration>,
    ) -> Result<Option<Response>, NetError> {
        let options = Options {
            timeout,
            etag: etag.map(str::to_string),
        };
        let response = self.send_with(&Request::get(url), &options)?;
        Ok((response.status != 304).then_some(response))
    }

    fn send_with_retries(
        &self,
        request: &Request,
        timeout: Duration,
    ) -> Result<Response, NetError> {
        let mut delays = self.inner.config.retry_delays.iter();
        loop {
            let outcome = self.send_once(request, timeout);
            let Some(&delay) = delays.next() else {
                return outcome;
            };
            let wait = match &outcome {
                Err(e) if e.is_temporary() => delay,
                Ok(response) if response.status == 429 => {
                    retry_after(response).map_or(delay, |after| after.max(delay))
                }
                Ok(response) if matches!(response.status, 502..=504) => delay,
                _ => return outcome,
            };
            if wait > MAX_RETRY_AFTER {
                return outcome;
            }
            tracing::debug!(
                target: "hexdesk::net",
                url = strip_query(&request.url),
                wait_ms = wait.as_millis() as u64,
                "retrying"
            );
            std::thread::sleep(wait);
        }
    }

    fn send_once(&self, request: &Request, timeout: Duration) -> Result<Response, NetError> {
        let wait = self.inner.limits.reserve(&request.url, Instant::now());
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }

        let started = Instant::now();
        let outcome = self.call(request, timeout);
        let url = strip_query(&request.url);
        let elapsed_ms = started.elapsed().as_millis() as u64;
        match &outcome {
            Ok(response) => tracing::debug!(
                target: "hexdesk::net",
                url,
                status = response.status,
                bytes = response.body.len(),
                elapsed_ms,
                "response"
            ),
            Err(error) => tracing::debug!(
                target: "hexdesk::net",
                url,
                error = %error,
                elapsed_ms,
                "no response"
            ),
        }
        outcome
    }

    fn call(&self, request: &Request, timeout: Duration) -> Result<Response, NetError> {
        let agent = &self.inner.agent;
        let url = request.url.as_str();
        let fail = |e| NetError::from_ureq(url, e);
        let result = match request.method {
            Method::Get | Method::Delete => {
                if request.body.is_some() {
                    return Err(NetError::Invalid {
                        url: strip_query(url).to_string(),
                        message: "GET and DELETE requests have no body".to_string(),
                    });
                }
                let builder = if request.method == Method::Get {
                    agent.get(url)
                } else {
                    agent.delete(url)
                };
                with_headers(builder, request)
                    .config()
                    .timeout_global(Some(timeout))
                    .build()
                    .call()
            }
            Method::Post | Method::Put | Method::Patch => {
                let builder = match request.method {
                    Method::Post => agent.post(url),
                    Method::Put => agent.put(url),
                    _ => agent.patch(url),
                };
                let body: &[u8] = request.body.as_deref().unwrap_or_default();
                with_headers(builder, request)
                    .config()
                    .timeout_global(Some(timeout))
                    .build()
                    .send(body)
            }
        };
        let mut response = result.map_err(fail)?;

        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some((name.as_str().to_string(), value.to_str().ok()?.to_string()))
            })
            .collect();
        let body = response
            .body_mut()
            .with_config()
            .limit(self.inner.config.max_body_bytes)
            .read_to_vec()
            .map_err(fail)?;
        Ok(Response {
            status,
            headers,
            body,
        })
    }
}

fn with_headers<B>(
    mut builder: ureq::RequestBuilder<B>,
    request: &Request,
) -> ureq::RequestBuilder<B> {
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    builder
}

/// The wait a 429 answer asks for, when it gives one in seconds.
fn retry_after(response: &Response) -> Option<Duration> {
    response
        .header("retry-after")?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

#[cfg(test)]
mod tests;
