//! The warframe.market WebSocket that stays open while the player is logged
//! in: the messages HexDesk sends and what it accepts from the server.
//!
//! Every incoming message is untrusted. [`read`] accepts a message only when
//! it is JSON with a known shape: a route, and for the routes HexDesk acts on
//! a payload with the required fields and types. Text the server sends, such
//! as a ban message, is cut to [`MAX_TEXT_CHARS`] and has its control
//! characters replaced, because it reaches the log and the UI. A route
//! HexDesk does not act on is returned as [`Incoming::Other`] so the caller
//! can log and ignore it. The routes and payloads follow the warframe.market
//! WebSocket documentation
//! (<https://42bytes.notion.site/Websockets-1d8515beb0be806a87e9e0fc71aad9aa>).

use std::fmt;

use serde_json::{json, Map, Value};

use crate::presence::{MAX_DURATION_S, MIN_DURATION_S};

/// The sub-protocol warframe.market requires; it drops a connection without
/// it.
pub const PROTOCOL: &str = "wfm";

/// The largest message HexDesk reads. Status and account messages are a few
/// hundred bytes; HexDesk subscribes to nothing larger.
pub const MAX_MESSAGE_BYTES: u64 = 64 * 1024;

/// The most characters kept of a text the server sends.
pub const MAX_TEXT_CHARS: usize = 200;

/// How long a connection may stay quiet before it counts as lost, in
/// milliseconds. The server reports the online count every 30 seconds.
pub const IDLE_TIMEOUT_MS: u64 = 90_000;

const SIGN_IN: &str = "@wfm|cmd/auth/signIn";
const SET_STATUS: &str = "@wfm|cmd/status/set";
const SIGN_IN_OK: &str = "@wfm|cmd/auth/signIn:ok";
const SIGN_IN_ERROR: &str = "@wfm|cmd/auth/signIn:error";
const STATUS_SET_OK: &str = "@wfm|cmd/status/set:ok";
const STATUS_SET_ERROR: &str = "@wfm|cmd/status/set:error";
const STATUS_EVENT: &str = "@wfm|event/status/set";
const REVOKED: &str = "@wfm|event/auth/revoked";
const BANNED: &str = "@wfm|event/account/banned";
const BAN_LIFTED: &str = "@wfm|event/account/banLifted";
const WARNED: &str = "@wfm|event/account/warned";
const WARNING_LIFTED: &str = "@wfm|event/account/warningLifted";
const ONLINE_REPORT: &str = "@wfm|event/reports/online";

// ── Outgoing ────────────────────────────────────────────────────────────────

/// The sign-in with the access token, sent first on every connection. `id`
/// comes back as the answer's `refId`.
pub fn sign_in(id: &str, token: &str) -> String {
    message(SIGN_IN, id, json!({ "token": token }))
}

/// A status the player can choose; warframe.market sets offline itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChosenStatus {
    Online,
    InGame,
    Invisible,
}

impl ChosenStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ChosenStatus::Online => "online",
            ChosenStatus::InGame => "ingame",
            ChosenStatus::Invisible => "invisible",
        }
    }
}

/// How long a status lasts. warframe.market treats the status command as a
/// patch: a missing `duration` keeps the current one and `null` removes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// Keep the duration the status already has.
    Unchanged,
    /// No duration: the status lasts while a client of the player is
    /// connected.
    WhileConnected,
    /// This many seconds, within what warframe.market accepts.
    Seconds(u32),
}

/// The command that sets `status` for as long as `keep` says. `id` comes
/// back as the answer's `refId`.
pub fn set_status(id: &str, status: ChosenStatus, keep: Keep) -> String {
    let mut payload = Map::new();
    payload.insert("status".to_string(), json!(status.as_str()));
    match keep {
        Keep::Unchanged => {}
        Keep::WhileConnected => {
            payload.insert("duration".to_string(), Value::Null);
        }
        Keep::Seconds(seconds) => {
            let seconds = seconds.clamp(MIN_DURATION_S, MAX_DURATION_S);
            payload.insert("duration".to_string(), json!(seconds));
        }
    }
    message(SET_STATUS, id, Value::Object(payload))
}

fn message(route: &str, id: &str, payload: Value) -> String {
    json!({ "route": route, "id": id, "payload": payload }).to_string()
}

// ── Incoming ────────────────────────────────────────────────────────────────

/// The player's status as warframe.market reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Offline,
    Online,
    InGame,
    Invisible,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Offline => "offline",
            Status::Online => "online",
            Status::InGame => "ingame",
            Status::Invisible => "invisible",
        }
    }

    /// The status `text` names, as warframe.market writes it.
    pub fn parse(text: &str) -> Option<Status> {
        match text {
            "offline" => Some(Status::Offline),
            "online" => Some(Status::Online),
            "ingame" => Some(Status::InGame),
            "invisible" => Some(Status::Invisible),
            _ => None,
        }
    }
}

/// A status warframe.market reported, with when it was set and when it ends,
/// in Unix milliseconds. Without `until` it lasts while the player is
/// connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusReport {
    pub status: Status,
    pub set_at_ms: Option<i64>,
    pub until_ms: Option<i64>,
}

/// What an incoming message says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
    SignedIn,
    /// With the error code warframe.market gave, if any.
    SignInFailed(Option<String>),
    /// The player's status: right after sign-in, and whenever another client
    /// or the end of a duration changes it.
    Status(StatusReport),
    /// The answer to a status command HexDesk sent.
    StatusSet(StatusReport),
    StatusSetFailed(Option<String>),
    /// The session ended on the server: signed out everywhere, a new
    /// password or an expired token.
    Revoked(Option<String>),
    Banned {
        message: Option<String>,
        until_ms: Option<i64>,
    },
    BanLifted,
    Warned(Option<String>),
    WarningLifted,
    /// The server's periodic count of connections and signed-in users.
    OnlineReport {
        connections: u64,
        users: u64,
    },
    /// A route HexDesk does not act on.
    Other(String),
}

/// An incoming message with the id of the message it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub ref_id: Option<String>,
    pub body: Incoming,
}

/// An incoming message that was not accepted, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    /// The route, when the message had one.
    pub route: Option<String>,
    pub reason: String,
}

impl fmt::Display for Rejected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.route {
            Some(route) => write!(f, "{route}: {}", self.reason),
            None => f.write_str(&self.reason),
        }
    }
}

impl std::error::Error for Rejected {}

/// Reads one incoming message under the rules in the module documentation.
pub fn read(text: &str) -> Result<Message, Rejected> {
    let reject = |route: Option<&str>, reason: String| Rejected {
        route: route.map(clean),
        reason,
    };
    if text.len() as u64 > MAX_MESSAGE_BYTES {
        return Err(reject(
            None,
            format!("{} bytes, more than {MAX_MESSAGE_BYTES}", text.len()),
        ));
    }
    let value: Value =
        serde_json::from_str(text).map_err(|e| reject(None, format!("not JSON: {e}")))?;
    let Some(envelope) = value.as_object() else {
        return Err(reject(None, "not a JSON object".to_string()));
    };
    let Some(route) = envelope.get("route").and_then(Value::as_str) else {
        return Err(reject(None, "no route".to_string()));
    };
    let ref_id = envelope.get("refId").and_then(Value::as_str).map(clean);
    let payload = envelope.get("payload").unwrap_or(&Value::Null);
    let body = incoming(route, payload).map_err(|reason| reject(Some(route), reason))?;
    Ok(Message { ref_id, body })
}

fn incoming(route: &str, payload: &Value) -> Result<Incoming, String> {
    Ok(match route {
        SIGN_IN_OK => Incoming::SignedIn,
        SIGN_IN_ERROR => Incoming::SignInFailed(error_code(payload)),
        STATUS_EVENT => Incoming::Status(status_report(payload)?),
        STATUS_SET_OK => Incoming::StatusSet(status_report(payload)?),
        STATUS_SET_ERROR => Incoming::StatusSetFailed(error_code(payload)),
        REVOKED => Incoming::Revoked(optional_text(payload, "reason")?),
        BANNED => Incoming::Banned {
            message: optional_text(payload, "banMessage")?,
            until_ms: optional_time(payload, "banUntil")?,
        },
        BAN_LIFTED => Incoming::BanLifted,
        WARNED => Incoming::Warned(optional_text(payload, "warnMessage")?),
        WARNING_LIFTED => Incoming::WarningLifted,
        ONLINE_REPORT => Incoming::OnlineReport {
            connections: count(payload, "connections")?,
            users: count(payload, "authorizedUsers")?,
        },
        other => Incoming::Other(clean(other)),
    })
}

fn status_report(payload: &Value) -> Result<StatusReport, String> {
    let Some(fields) = payload.as_object() else {
        return Err("payload is not an object".to_string());
    };
    let status = match fields.get("status") {
        Some(Value::String(text)) => {
            Status::parse(text).ok_or_else(|| format!("unknown status `{}`", clean(text)))?
        }
        Some(_) => return Err("status is not text".to_string()),
        None => return Err("no status".to_string()),
    };
    Ok(StatusReport {
        status,
        set_at_ms: optional_time(payload, "statusSetAt")?,
        until_ms: optional_time(payload, "statusUntil")?,
    })
}

/// The error code of an error answer. The documentation gives it as text; any
/// other payload still means the command failed, without a code.
fn error_code(payload: &Value) -> Option<String> {
    payload.as_str().map(clean)
}

fn optional_text(payload: &Value, field: &str) -> Result<Option<String>, String> {
    match payload.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(clean(text))),
        Some(_) => Err(format!("{field} is not text")),
    }
}

fn optional_time(payload: &Value, field: &str) -> Result<Option<i64>, String> {
    match payload.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => utc_ms(text)
            .map(Some)
            .ok_or_else(|| format!("{field} is not a UTC time: `{}`", clean(text))),
        Some(_) => Err(format!("{field} is not text")),
    }
}

fn count(payload: &Value, field: &str) -> Result<u64, String> {
    payload
        .get(field)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{field} is not a count"))
}

/// `text` cut to [`MAX_TEXT_CHARS`], with control characters as spaces so it
/// cannot break a log line.
fn clean(text: &str) -> String {
    text.chars()
        .take(MAX_TEXT_CHARS)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// Unix milliseconds of a UTC time such as `2017-01-16T23:00:00Z` or
/// `2017-01-16T23:00:00.123+00:00`. Other offsets are not accepted: the
/// server writes UTC.
fn utc_ms(text: &str) -> Option<i64> {
    let clock = text
        .strip_suffix('Z')
        .or_else(|| text.strip_suffix("+00:00"))?;
    let (date, time) = clock.split_once('T')?;
    let mut date = date.split('-');
    let year: i64 = digits(date.next()?, 4)?;
    let month: i64 = digits(date.next()?, 2)?;
    let day: i64 = digits(date.next()?, 2)?;
    if date.next().is_some() {
        return None;
    }
    let (time, fraction) = match time.split_once('.') {
        Some((time, fraction)) => (time, Some(fraction)),
        None => (time, None),
    };
    let mut time = time.split(':');
    let hour: i64 = digits(time.next()?, 2)?;
    let minute: i64 = digits(time.next()?, 2)?;
    let second: i64 = digits(time.next()?, 2)?;
    if time.next().is_some() {
        return None;
    }
    let millis: i64 = match fraction {
        None => 0,
        Some(f) if (1..=9).contains(&f.len()) && f.bytes().all(|b| b.is_ascii_digit()) => {
            format!("{f:0<3}")[..3].parse().ok()?
        }
        Some(_) => return None,
    };
    let in_range = (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60;
    if !in_range {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1_000 + millis)
}

/// The number in `text`, which must be exactly `len` ASCII digits.
fn digits(text: &str, len: usize) -> Option<i64> {
    (text.len() == len && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 for a date in the proleptic Gregorian calendar
/// (Howard Hinnant's `days_from_civil`,
/// <https://howardhinnant.github.io/date_algorithms.html>).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests;
