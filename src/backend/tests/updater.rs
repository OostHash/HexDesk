//! The updater stays signed: `src/backend/tauri.conf.json` keeps the public
//! key and only downloads over HTTPS from the HexDesk repository.

use serde_json::Value;

/// The key every update is signed with. Changing it stops installed versions
/// from updating, so it is never changed by accident.
const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDhGNUYyMEVGQjM5QzkyREIKUldUYmtweXo3eUJmai9rdk9YQmtvS3BMUmh2a0hDU0lWVWFTOGIxNmlUU0VVNjVTR2RkTndENnQK";

fn config() -> Value {
    serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json is JSON")
}

#[test]
fn updates_are_verified_with_the_public_key() {
    let config = config();
    assert_eq!(config["plugins"]["updater"]["pubkey"], PUBLIC_KEY);
    assert_eq!(config["bundle"]["createUpdaterArtifacts"], true);
}

#[test]
fn updates_come_only_from_the_hexdesk_repository_over_https() {
    let config = config();
    let updater = &config["plugins"]["updater"];
    let endpoints = updater["endpoints"].as_array().expect("endpoints");
    assert!(!endpoints.is_empty());
    for endpoint in endpoints {
        let url = endpoint.as_str().expect("an endpoint is text");
        assert!(
            url.starts_with("https://github.com/OostHash/HexDesk/releases/"),
            "{url}"
        );
    }
    assert!(updater.get("dangerousInsecureTransportProtocol").is_none());
}
