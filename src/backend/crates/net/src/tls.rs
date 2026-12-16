//! TLS for requests and WebSocket connections: rustls, trusting the
//! certificates the operating system trusts.

use std::sync::Arc;

use rustls::crypto::CryptoProvider;
use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;
use tungstenite::Connector;
use ureq::tls::{RootCerts, TlsConfig};

/// The cryptography of every connection.
///
/// rustls deprecates `ring` because it has no post-quantum key exchange. The
/// Tauri updater depends on it, so another provider would be a second
/// cryptography library in the app.
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// The TLS settings of HTTPS requests.
pub(crate) fn for_requests() -> TlsConfig {
    TlsConfig::builder()
        .unversioned_rustls_crypto_provider(provider())
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}

/// The TLS settings of a WebSocket connection.
pub(crate) fn for_sockets() -> Result<Connector, rustls::Error> {
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()?
        .with_platform_verifier()?
        .with_no_client_auth();
    Ok(Connector::Rustls(Arc::new(config)))
}

#[cfg(test)]
mod tests;
