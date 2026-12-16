//! HexDesk net: every request to an external source.
//!
//! A [`Client`] sends a [`Request`] described by a domain crate and returns
//! the [`Response`]. On every request it sets a timeout and the HexDesk user
//! agent, keeps the rate limits of each source, retries GET requests that
//! failed for a temporary reason, and lets identical GET requests in flight
//! share one response.
//!
//! Every request must be covered by a [`SourcePolicy`] the client was given:
//! it goes over HTTPS to the policy's host and path, reads no more than the
//! policy's body limit, and follows a redirect only when the policy allows
//! its target. Credentials are not sent to another host. The server's
//! certificate must be one the operating system trusts.
//!
//! [`Client::open_socket`] opens a WebSocket connection under the same
//! policies, with the same user agent and a timeout on every read and write.
//! [`Client::open_live`] keeps one open on its own thread and reconnects it
//! when it drops.
//!
//! An error status is a response, not an error: the caller knows what a 404
//! or a 304 means for its source. [`NetError`] is only for requests that got
//! no response at all.

mod error;
mod flight;
mod limit;
mod live;
mod policy;
mod socket;
mod tls;

use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use error::NetError;
pub use hexdesk_model::{Method, RateLimit, Request, Response, SourcePolicy, MIB};
pub use live::{Backoff, Flow, Live, LiveHandler, LiveOptions, LiveState};
pub use socket::Socket;

use error::strip_query;
use flight::Flights;
use limit::Limits;
use policy::Policies;

/// How a [`Client`] sends requests.
#[derive(Debug, Clone)]
pub struct Config {
    pub user_agent: String,
    /// The timeout of a request without its own, from connecting to the last
    /// byte of the body.
    pub timeout: Duration,
    /// The ceiling over every source's own body limit, so a runaway
    /// response cannot exhaust memory.
    pub max_body_bytes: u64,
    /// The waits before each retry of a GET request. Empty means no retries.
    pub retry_delays: Vec<Duration>,
    /// Only HTTPS and WSS URLs, redirects included. Off only for tests
    /// against a local server.
    pub https_only: bool,
    /// Refuses every URL no [`SourcePolicy`] covers. Off only for tests.
    pub require_policy: bool,
    /// The most redirects one GET request follows.
    pub max_redirects: u32,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            user_agent: concat!("HexDesk/", env!("CARGO_PKG_VERSION")).to_string(),
            timeout: Duration::from_secs(60),
            max_body_bytes: 256 * 1024 * 1024,
            retry_delays: vec![Duration::from_secs(1), Duration::from_secs(4)],
            https_only: true,
            require_policy: true,
            max_redirects: 5,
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
    /// Hears how much of a successful body has arrived.
    pub progress: Option<Progress>,
}

/// Called with the bytes of the body read so far, starting over on a retry.
#[derive(Clone)]
pub struct Progress(Arc<dyn Fn(u64) + Send + Sync>);

impl Progress {
    pub fn new(report: impl Fn(u64) + Send + Sync + 'static) -> Progress {
        Progress(Arc::new(report))
    }
}

impl std::fmt::Debug for Progress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Progress")
    }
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
    policies: Policies,
    flights: Flights,
}

impl Client {
    pub fn new(config: Config) -> Client {
        // Redirects are followed here, not by ureq, so every hop is checked
        // against the source policy.
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .https_only(config.https_only)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .user_agent(config.user_agent.as_str())
            .timeout_global(Some(config.timeout))
            .tls_config(tls::for_requests())
            .build()
            .into();
        Client {
            inner: Arc::new(Inner {
                agent,
                config,
                limits: Limits::default(),
                policies: Policies::default(),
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

    /// Allows the requests `policy` covers, for this client and its clones.
    /// A policy for the same host and path prefix is replaced.
    pub fn allow(&self, policy: SourcePolicy) {
        self.inner.policies.set(policy);
    }

    /// Opens a WebSocket connection. `timeout` bounds the connect and every
    /// later read and write; the policy's body limit bounds each message.
    pub fn open_socket(&self, url: &str, timeout: Duration) -> Result<Socket, NetError> {
        let policy = self.policy_for(url, "wss")?;
        let limit = self.body_limit(policy.as_ref());
        Socket::open(url, &self.inner.config.user_agent, timeout, limit, None)
    }

    /// Opens a WebSocket connection that stays open, under the same policy
    /// checks as [`Client::open_socket`]. The policy's body limit bounds each
    /// message.
    pub fn open_live(
        &self,
        url: &str,
        options: LiveOptions,
        handler: impl LiveHandler,
    ) -> Result<Live, NetError> {
        let policy = self.policy_for(url, "wss")?;
        let limit = self.body_limit(policy.as_ref());
        Live::start(
            url.to_string(),
            self.inner.config.user_agent.clone(),
            limit,
            options,
            handler,
        )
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
        let policy = self.policy_for(&request.url, "https")?;
        let progress = options.progress.as_ref();

        if request.method == Method::Get && request.body.is_none() {
            self.inner.flights.share(&request, || {
                self.send_with_retries(&request, timeout, policy.as_ref(), progress)
            })
        } else {
            self.send_once(&request, timeout, policy.as_ref(), progress)
        }
    }

    /// The policy covering `url`, after checking its scheme. Without
    /// `require_policy` an uncovered URL is sent with only the client's
    /// limits.
    fn policy_for(&self, url: &str, scheme: &str) -> Result<Option<SourcePolicy>, NetError> {
        let config = &self.inner.config;
        if config.https_only && !policy::has_scheme(url, scheme) {
            return Err(refused(url, format!("only {scheme} is allowed")));
        }
        match self.inner.policies.find(url) {
            Some(policy) => Ok(Some(policy)),
            None if config.require_policy => Err(refused(url, "no source policy covers it".into())),
            None => Ok(None),
        }
    }

    /// The body limit for a source: its own, within the client's ceiling.
    fn body_limit(&self, policy: Option<&SourcePolicy>) -> u64 {
        let ceiling = self.inner.config.max_body_bytes;
        policy.map_or(ceiling, |p| p.max_body_bytes.min(ceiling))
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
            ..Options::default()
        };
        let response = self.send_with(&Request::get(url), &options)?;
        Ok((response.status != 304).then_some(response))
    }

    fn send_with_retries(
        &self,
        request: &Request,
        timeout: Duration,
        policy: Option<&SourcePolicy>,
        progress: Option<&Progress>,
    ) -> Result<Response, NetError> {
        let mut delays = self.inner.config.retry_delays.iter();
        loop {
            let outcome = self.send_once(request, timeout, policy, progress);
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

    fn send_once(
        &self,
        request: &Request,
        timeout: Duration,
        policy: Option<&SourcePolicy>,
        progress: Option<&Progress>,
    ) -> Result<Response, NetError> {
        let wait = self.inner.limits.reserve(&request.url, Instant::now());
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }

        let started = Instant::now();
        let outcome = self.follow(request, timeout, policy, progress);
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
            Err(error @ NetError::Refused { .. }) => tracing::warn!(
                target: "hexdesk::net",
                url,
                error = %error,
                "request refused by its source policy"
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

    /// Sends `request` and, for a GET, follows its redirects while the source
    /// policy allows their targets. Credentials are dropped when a redirect
    /// leaves the host.
    fn follow(
        &self,
        request: &Request,
        timeout: Duration,
        policy: Option<&SourcePolicy>,
        progress: Option<&Progress>,
    ) -> Result<Response, NetError> {
        let config = &self.inner.config;
        let limit = self.body_limit(policy);
        let mut current = request.clone();
        let mut redirects = 0;
        loop {
            let response = self.call(&current, timeout, limit, progress)?;
            let is_redirect = matches!(response.status, 301 | 302 | 303 | 307 | 308);
            if current.method != Method::Get || !is_redirect {
                return Ok(response);
            }
            let Some(location) = response.header("location") else {
                return Ok(response);
            };
            let next = policy::resolve(&current.url, location).ok_or_else(|| {
                refused(
                    &current.url,
                    "the redirect points to an unreadable location".into(),
                )
            })?;
            if config.https_only && !policy::has_scheme(&next, "https") {
                return Err(refused(&next, "a redirect may only lead to https".into()));
            }
            if let Some(policy) = policy {
                if !policy.allows_redirect(&next) {
                    return Err(refused(
                        &next,
                        format!("{} may not redirect to this host", policy.name),
                    ));
                }
            } else if config.require_policy {
                return Err(refused(&next, "no source policy covers it".into()));
            }
            redirects += 1;
            if redirects > config.max_redirects {
                return Err(refused(&request.url, "too many redirects".into()));
            }
            current = redirected(current, next);
        }
    }

    fn call(
        &self,
        request: &Request,
        timeout: Duration,
        limit: u64,
        progress: Option<&Progress>,
    ) -> Result<Response, NetError> {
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
        // ureq counts the limit after decompression, so a small compressed
        // body cannot expand past it.
        let body = response.body_mut().with_config().limit(limit);
        let progress = progress.filter(|_| (200..300).contains(&status));
        let body = match progress {
            None => body.read_to_vec().map_err(fail)?,
            Some(progress) => read_reporting(body.reader(), progress)
                .map_err(|error| fail(ureq::Error::from(error)))?,
        };
        Ok(Response {
            status,
            headers,
            body,
        })
    }
}

/// Reads all of `reader`, telling `progress` after each part.
fn read_reporting(mut reader: impl Read, progress: &Progress) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut part = [0u8; 16 * 1024];
    loop {
        match reader.read(&mut part)? {
            0 => return Ok(body),
            count => {
                body.extend_from_slice(&part[..count]);
                (progress.0)(body.len() as u64);
            }
        }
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

/// A refusal of `url` for `reason`.
fn refused(url: &str, reason: String) -> NetError {
    NetError::Refused {
        url: strip_query(url).to_string(),
        reason,
    }
}

/// `request` sent on to `url` after a redirect, without its credentials when
/// `url` is on another host.
fn redirected(mut request: Request, url: String) -> Request {
    if !policy::same_host(&request.url, &url) {
        request.headers.retain(|(name, _)| !is_credential(name));
    }
    request.url = url;
    request
}

/// Headers that carry a credential and must not follow a redirect to
/// another host.
fn is_credential(name: &str) -> bool {
    ["authorization", "cookie", "proxy-authorization"]
        .iter()
        .any(|credential| name.eq_ignore_ascii_case(credential))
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
