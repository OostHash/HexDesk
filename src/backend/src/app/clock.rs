//! Wall-clock readings shared by the application shell.

use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// The current time as Unix seconds.
pub(crate) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// The current time as Unix milliseconds.
pub(crate) fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

static STARTED: OnceLock<u64> = OnceLock::new();

/// When HexDesk started, as Unix seconds: the first time this is called,
/// which app setup does.
pub(crate) fn app_started() -> u64 {
    *STARTED.get_or_init(now_unix)
}
