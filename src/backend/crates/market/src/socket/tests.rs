//! Messages as the warframe.market WebSocket documentation shows them, and
//! malformed ones.

use super::*;

fn body(text: &str) -> Incoming {
    read(text).unwrap().body
}

fn rejected(text: &str) -> Rejected {
    read(text).unwrap_err()
}

/// 2017-01-16T23:00:00Z.
const SET_AT: i64 = 1_484_607_600_000;
/// 2017-01-17T00:00:00Z.
const UNTIL: i64 = 1_484_611_200_000;

// ── Outgoing ────────────────────────────────────────────────────────────────

#[test]
fn the_sign_in_carries_the_token_and_an_id() {
    let sent: Value = serde_json::from_str(&sign_in("1", "jwt")).unwrap();
    assert_eq!(
        sent,
        json!({ "route": "@wfm|cmd/auth/signIn", "id": "1", "payload": { "token": "jwt" } })
    );
}

#[test]
fn a_status_is_kept_while_connected_by_removing_the_duration() {
    let sent: Value =
        serde_json::from_str(&set_status("2", ChosenStatus::InGame, Keep::WhileConnected)).unwrap();
    assert_eq!(sent["route"], "@wfm|cmd/status/set");
    assert_eq!(
        sent["payload"],
        json!({ "status": "ingame", "duration": null })
    );
}

#[test]
fn an_unchanged_duration_is_left_out() {
    let sent: Value =
        serde_json::from_str(&set_status("3", ChosenStatus::Online, Keep::Unchanged)).unwrap();
    assert_eq!(sent["payload"], json!({ "status": "online" }));
}

#[test]
fn a_duration_stays_within_what_warframe_market_accepts() {
    let payload = |seconds| {
        let sent: Value = serde_json::from_str(&set_status(
            "4",
            ChosenStatus::Invisible,
            Keep::Seconds(seconds),
        ))
        .unwrap();
        sent["payload"]["duration"].as_u64().unwrap()
    };
    assert_eq!(payload(1_800), 1_800);
    assert_eq!(payload(5), u64::from(MIN_DURATION_S));
    assert_eq!(payload(100_000), u64::from(MAX_DURATION_S));
}

// ── Incoming ────────────────────────────────────────────────────────────────

#[test]
fn the_sign_in_answers_are_read() {
    assert_eq!(
        body(r#"{ "route": "@wfm|cmd/auth/signIn:ok" }"#),
        Incoming::SignedIn
    );
    assert_eq!(
        body(r#"{ "route": "@wfm|cmd/auth/signIn:error", "payload": "app.error.whatever" }"#),
        Incoming::SignInFailed(Some("app.error.whatever".into()))
    );
    assert_eq!(
        body(r#"{ "route": "@wfm|cmd/auth/signIn:error", "payload": { "code": 1 } }"#),
        Incoming::SignInFailed(None)
    );
}

#[test]
fn a_status_event_is_read_with_its_times() {
    let text = r#"{
        "route": "@wfm|event/status/set",
        "payload": {
            "status": "ingame",
            "statusSetAt": "2017-01-16T23:00:00Z",
            "statusUntil": "2017-01-17T00:00:00Z",
            "activity": { "type": "ON_MISSION", "details": "Plains of Eidolon - Bounty Tier 3", "startedAt": "2017-01-16T23:00:00Z" }
        }
    }"#;
    assert_eq!(
        body(text),
        Incoming::Status(StatusReport {
            status: Status::InGame,
            set_at_ms: Some(SET_AT),
            until_ms: Some(UNTIL),
        })
    );
}

#[test]
fn a_status_without_an_end_lasts_while_connected() {
    let text = r#"{ "route": "@wfm|event/status/set", "payload": { "status": "online", "statusUntil": null } }"#;
    assert_eq!(
        body(text),
        Incoming::Status(StatusReport {
            status: Status::Online,
            set_at_ms: None,
            until_ms: None,
        })
    );
}

#[test]
fn the_answer_to_a_status_command_keeps_its_ref_id() {
    let text = r#"{
        "route": "@wfm|cmd/status/set:ok",
        "refId": "7",
        "payload": { "status": "invisible", "statusSetAt": "2017-01-16T23:00:00.250Z" }
    }"#;
    let message = read(text).unwrap();
    assert_eq!(message.ref_id.as_deref(), Some("7"));
    assert_eq!(
        message.body,
        Incoming::StatusSet(StatusReport {
            status: Status::Invisible,
            set_at_ms: Some(SET_AT + 250),
            until_ms: None,
        })
    );
    assert_eq!(
        body(r#"{ "route": "@wfm|cmd/status/set:error", "payload": "app.error.scope" }"#),
        Incoming::StatusSetFailed(Some("app.error.scope".into()))
    );
}

#[test]
fn account_events_are_read() {
    assert_eq!(
        body(r#"{ "route": "@wfm|event/auth/revoked", "payload": { "reason": "whatever" } }"#),
        Incoming::Revoked(Some("whatever".into()))
    );
    assert_eq!(
        body(
            r#"{ "route": "@wfm|event/account/banned", "payload": { "banMessage": "You're a bad person", "banUntil": "2074-01-17T00:00:00Z" } }"#
        ),
        Incoming::Banned {
            message: Some("You're a bad person".into()),
            until_ms: Some(3_283_372_800_000),
        }
    );
    assert_eq!(
        body(r#"{ "route": "@wfm|event/account/banLifted" }"#),
        Incoming::BanLifted
    );
    assert_eq!(
        body(
            r#"{ "route": "@wfm|event/account/warned", "payload": { "warnMessage": "Do not do this again" } }"#
        ),
        Incoming::Warned(Some("Do not do this again".into()))
    );
    assert_eq!(
        body(r#"{ "route": "@wfm|event/account/warningLifted" }"#),
        Incoming::WarningLifted
    );
}

#[test]
fn the_online_report_is_read() {
    assert_eq!(
        body(
            r#"{ "route": "@wfm|event/reports/online", "payload": { "connections": 1, "authorizedUsers": 1 } }"#
        ),
        Incoming::OnlineReport {
            connections: 1,
            users: 1,
        }
    );
}

#[test]
fn a_route_hexdesk_does_not_act_on_is_passed_on_to_log() {
    assert_eq!(
        body(
            r#"{ "route": "@wfm|event/account/verification", "payload": { "ingameName": "name" } }"#
        ),
        Incoming::Other("@wfm|event/account/verification".into())
    );
}

#[test]
fn text_from_the_server_is_cut_and_cannot_break_a_log_line() {
    let long = "x".repeat(MAX_TEXT_CHARS + 50);
    let text = json!({
        "route": "@wfm|event/account/warned",
        "payload": { "warnMessage": format!("line one\nline two{long}") }
    })
    .to_string();
    let Incoming::Warned(Some(message)) = body(&text) else {
        panic!("not read as a warning");
    };
    assert_eq!(message.chars().count(), MAX_TEXT_CHARS);
    assert!(message.starts_with("line one line two"));
    assert!(!message.chars().any(char::is_control));
}

#[test]
fn malformed_messages_are_rejected_with_a_reason() {
    for (text, reason) in [
        ("not json", "not JSON"),
        ("[1, 2]", "not a JSON object"),
        (r#"{ "payload": {} }"#, "no route"),
        (r#"{ "route": 5 }"#, "no route"),
        (
            r#"{ "route": "@wfm|event/status/set" }"#,
            "payload is not an object",
        ),
        (
            r#"{ "route": "@wfm|event/status/set", "payload": {} }"#,
            "no status",
        ),
        (
            r#"{ "route": "@wfm|event/status/set", "payload": { "status": 1 } }"#,
            "status is not text",
        ),
        (
            r#"{ "route": "@wfm|event/status/set", "payload": { "status": "away" } }"#,
            "unknown status `away`",
        ),
        (
            r#"{ "route": "@wfm|event/status/set", "payload": { "status": "online", "statusUntil": "tomorrow" } }"#,
            "statusUntil is not a UTC time",
        ),
        (
            r#"{ "route": "@wfm|event/status/set", "payload": { "status": "online", "statusUntil": 1700000000 } }"#,
            "statusUntil is not text",
        ),
        (
            r#"{ "route": "@wfm|event/account/banned", "payload": { "banMessage": ["no"] } }"#,
            "banMessage is not text",
        ),
        (
            r#"{ "route": "@wfm|event/reports/online", "payload": { "connections": -1, "authorizedUsers": 1 } }"#,
            "connections is not a count",
        ),
    ] {
        let error = rejected(text);
        assert!(error.reason.starts_with(reason), "{text}: {error}");
    }
}

#[test]
fn the_route_of_a_rejected_message_is_kept_for_the_log() {
    let error =
        rejected(r#"{ "route": "@wfm|event/status/set", "payload": { "status": "away" } }"#);
    assert_eq!(error.route.as_deref(), Some("@wfm|event/status/set"));
    assert_eq!(
        error.to_string(),
        "@wfm|event/status/set: unknown status `away`"
    );
}

#[test]
fn an_oversized_message_is_rejected_before_it_is_parsed() {
    let text = json!({
        "route": "@wfm|event/account/warned",
        "payload": { "warnMessage": "x".repeat(MAX_MESSAGE_BYTES as usize) }
    })
    .to_string();
    let error = rejected(&text);
    assert!(error.reason.contains("more than"), "{error}");
    assert_eq!(error.route, None);
}

#[test]
fn only_valid_utc_times_are_read() {
    assert_eq!(utc_ms("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(utc_ms("2017-01-17T00:00:00+00:00"), Some(UNTIL));
    assert_eq!(utc_ms("2024-02-29T12:00:00.5Z"), Some(1_709_208_000_500));
    for bad in [
        "2017-01-17T00:00:00",
        "2017-01-17T00:00:00+01:00",
        "2017-1-17T00:00:00Z",
        "2017-13-01T00:00:00Z",
        "2023-02-29T00:00:00Z",
        "2017-01-17T24:00:00Z",
        "2017-01-17T00:00:00.Z",
        "2017-01-17 00:00:00Z",
        "+2017-01-17T00:00:00Z",
    ] {
        assert_eq!(utc_ms(bad), None, "{bad}");
    }
}
