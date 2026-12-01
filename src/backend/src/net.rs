//! The client every request to an external source goes through.

use std::sync::OnceLock;
use std::time::Duration;

use serde::de::DeserializeOwned;

/// The app's one HTTP client, so rate limits and shared requests cover every
/// caller.
pub(crate) fn client() -> &'static hexdesk_net::Client {
    static CLIENT: OnceLock<hexdesk_net::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        let client = hexdesk_net::Client::new(hexdesk_net::Config::default());
        for limit in hexdesk_market::api::rate_limits() {
            client.limit(limit);
        }
        client
    })
}

/// GET `url` and return the body of a 2xx answer. Any other status is an
/// error. `timeout` replaces the client's default.
pub(crate) fn get(url: &str, timeout: Option<Duration>) -> Result<Vec<u8>, String> {
    let options = hexdesk_net::Options {
        timeout,
        ..hexdesk_net::Options::default()
    };
    let response = client()
        .send_with(&hexdesk_net::Request::get(url), &options)
        .map_err(|e| e.to_string())?;
    if !response.is_success() {
        return Err(format!(
            "{}: HTTP {}",
            url.split_once('?').map_or(url, |(base, _)| base),
            response.status
        ));
    }
    Ok(response.body)
}

/// [`get`] for a text body, with the client's timeout.
pub(crate) fn get_text(url: &str) -> Result<String, String> {
    String::from_utf8(get(url, None)?).map_err(|e| e.to_string())
}

/// [`get`] for a JSON body.
pub(crate) fn get_json<T: DeserializeOwned>(
    url: &str,
    timeout: Option<Duration>,
) -> Result<T, String> {
    serde_json::from_slice(&get(url, timeout)?).map_err(|e| e.to_string())
}

/// The catalogue sources and the other conditional downloads are large, so
/// they get far longer than the client's default timeout.
const CONDITIONAL_TIMEOUT: Duration = Duration::from_secs(300);

/// GET `url`, asking the server to skip the body when `etag` still matches.
pub(crate) fn get_conditional(
    url: &str,
    etag: Option<&str>,
) -> Result<hexdesk_data::Fetched<String>, String> {
    let response = client()
        .get_conditional(url, etag, Some(CONDITIONAL_TIMEOUT))
        .map_err(|e| e.to_string())?;
    let Some(response) = response else {
        return Ok(hexdesk_data::Fetched::NotModified);
    };
    if !response.is_success() {
        return Err(format!("{url}: HTTP {}", response.status));
    }
    let etag = response.header("etag").map(str::to_string);
    let body = String::from_utf8(response.body).map_err(|e| format!("{url}: {e}"))?;
    Ok(hexdesk_data::Fetched::New(body, etag))
}
