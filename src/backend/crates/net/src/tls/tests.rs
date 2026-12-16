//! Connections to a TLS server on the loopback interface with a certificate
//! nobody trusts.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};

use super::*;
use crate::{Client, Config, NetError, Request};

/// A self-signed certificate for `127.0.0.1` and its key, made for these
/// tests and used nowhere else.
const CERT: &[u8] = include_bytes!("testdata/self-signed.der");
const KEY: &[u8] = include_bytes!("testdata/self-signed-key.der");

/// Answers every connection with `200 OK` once its TLS handshake succeeds.
/// Returns the port.
fn serve() -> u16 {
    let config = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CERT.into()],
            PrivateKeyDer::from(PrivatePkcs8KeyDer::from(KEY)),
        )
        .unwrap();
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for tcp in listener.incoming().flatten() {
            let connection = ServerConnection::new(Arc::clone(&config)).unwrap();
            let mut stream = StreamOwned::new(connection, tcp);
            if stream.read(&mut [0u8; 4096]).is_ok() {
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
            }
        }
    });
    port
}

fn client() -> Client {
    Client::new(Config {
        timeout: Duration::from_secs(10),
        retry_delays: Vec::new(),
        require_policy: false,
        ..Config::default()
    })
}

fn assert_untrusted(error: NetError) {
    let message = match error {
        NetError::Transport { message, .. } => message,
        other => panic!("expected a transport error, got {other:?}"),
    };
    assert!(
        message.contains("invalid peer certificate"),
        "refused for another reason: {message}"
    );
}

#[test]
fn a_request_refuses_a_certificate_the_system_does_not_trust() {
    let url = format!("https://127.0.0.1:{}/", serve());
    assert_untrusted(client().send(&Request::get(url)).unwrap_err());
}

#[test]
fn a_socket_refuses_a_certificate_the_system_does_not_trust() {
    let url = format!("wss://127.0.0.1:{}/", serve());
    let Err(error) = client().open_socket(&url, Duration::from_secs(10)) else {
        panic!("the socket opened");
    };
    assert_untrusted(error);
}
