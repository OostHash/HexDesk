//! Wall-clock readings shared by the application shell.

use std::time::{SystemTime, UNIX_EPOCH};

/// The current time as Unix seconds.
pub(crate) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}
