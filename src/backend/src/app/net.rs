//! The shared HTTP client used by application adapters.

use std::sync::OnceLock;

/// The app's one client, so rate limits and in-flight requests are shared.
/// It reaches only the sources whose crates describe a policy for them.
pub(crate) fn client() -> &'static hexdesk_net::Client {
    static CLIENT: OnceLock<hexdesk_net::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        let client = hexdesk_net::Client::new(hexdesk_net::Config::default());
        for limit in hexdesk_market::api::rate_limits() {
            client.limit(limit);
        }
        let policies = hexdesk_market::api::source_policies()
            .into_iter()
            .chain(hexdesk_catalogue::sources::source_policies())
            .chain(hexdesk_worldstate::api::source_policies())
            .chain(hexdesk_export::api::source_policies())
            .chain([
                hexdesk_rivens::api::source_policy(),
                hexdesk_image::source_policy(),
            ]);
        for policy in policies {
            client.allow(policy);
        }
        client
    })
}
