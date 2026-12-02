//! The shared HTTP client used by application adapters.

use std::sync::OnceLock;

/// The app's one client, so rate limits and in-flight requests are shared.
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
